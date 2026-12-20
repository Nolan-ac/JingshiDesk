use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use thiserror::Error;
use tokio::io::AsyncWriteExt;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Optional private R2/Worker manifest URL injected at compile time (never committed to public git).
const EMBEDDED_MANIFEST_URL: Option<&str> = option_env!("JINGSHI_UPDATE_MANIFEST_URL");
/// Optional client header key injected at compile time for the private Worker gateway.
const EMBEDDED_CLIENT_KEY: Option<&str> = option_env!("JINGSHI_UPDATE_CLIENT_KEY");
/// Public fallback when building from source without a custom R2 endpoint.
const GITHUB_LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/Nolan-ac/JingshiDesk/releases/latest";

#[derive(Debug, Error)]
pub enum UpdateError {
    #[error("检查更新网络请求失败: {0}")]
    Network(#[from] reqwest::Error),
    #[error("更新清单解析失败: {0}")]
    Parse(String),
    #[error("安装包校验失败: {0}")]
    Integrity(String),
    #[error("本地文件读写失败: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub source: String, // "r2" | "github"
    pub platform: String,
    pub released_at: String,
    pub release_url: String,
    pub release_notes: String,
    pub download_url: String,
    pub file_name: String,
    pub size_bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDownloadResult {
    pub local_path: String,
    pub file_name: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub verified: bool,
}

#[derive(Debug, Deserialize)]
struct ManifestDocument {
    version: String,
    #[serde(default)]
    released_at: String,
    #[serde(default)]
    release_url: String,
    #[serde(default)]
    release_notes: String,
    #[serde(default)]
    platforms: HashMap<String, ManifestPlatform>,
}

#[derive(Debug, Deserialize)]
struct ManifestPlatform {
    #[serde(default)]
    version: String,
    url: String,
    #[serde(default)]
    file_name: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    sha256: String,
    #[serde(default)]
    abis: HashMap<String, ManifestAbiEntry>,
}

#[derive(Debug, Deserialize)]
struct ManifestAbiEntry {
    url: String,
    #[serde(default)]
    file_name: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    sha256: String,
}

pub fn current_platform_key() -> &'static str {
    if cfg!(target_os = "android") {
        "android"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

pub fn current_android_abi() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "arm64-v8a"
    } else if cfg!(target_arch = "arm") {
        "armeabi-v7a"
    } else {
        "x86_64"
    }
}

pub fn has_custom_manifest() -> bool {
    EMBEDDED_MANIFEST_URL
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false)
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

fn same_origin(url_a: &str, url_b: &str) -> bool {
    let Ok(a) = reqwest::Url::parse(url_a) else {
        return false;
    };
    let Ok(b) = reqwest::Url::parse(url_b) else {
        return false;
    };
    a.scheme() == b.scheme() && a.host_str() == b.host_str() && a.port_or_known_default() == b.port_or_known_default()
}

fn build_client() -> Result<Client, UpdateError> {
    Ok(Client::builder()
        .user_agent(format!(
            "JingshiDesk/{CURRENT_VERSION} ({}; Tauri-Rust)",
            current_platform_key()
        ))
        .timeout(Duration::from_secs(20))
        .connect_timeout(Duration::from_secs(10))
        .build()?)
}

fn apply_private_headers(
    req: reqwest::RequestBuilder,
    target_url: &str,
) -> reqwest::RequestBuilder {
    if let (Some(manifest_url), Some(client_key)) = (EMBEDDED_MANIFEST_URL, EMBEDDED_CLIENT_KEY) {
        if !client_key.trim().is_empty() && same_origin(manifest_url, target_url) {
            return req.header("X-Jingshi-Client", client_key.trim());
        }
    }
    req
}

pub async fn check_for_updates() -> Result<UpdateCheckResult, UpdateError> {
    let client = build_client()?;
    let platform = current_platform_key();

    // 1. Prefer private R2/Worker manifest when injected at build time.
    if let Some(manifest_url) = EMBEDDED_MANIFEST_URL.filter(|s| !s.trim().is_empty()) {
        if let Ok(result) = fetch_manifest_update(&client, manifest_url.trim(), platform).await {
            return Ok(result);
        }
    }

    // 2. Graceful fallback to GitHub Releases API for open-source builds or transient edge issues.
    fetch_github_release_update(&client, platform).await
}

async fn fetch_manifest_update(
    client: &Client,
    manifest_url: &str,
    platform: &str,
) -> Result<UpdateCheckResult, UpdateError> {
    let resp = apply_private_headers(client.get(manifest_url), manifest_url)
        .header("Accept", "application/json")
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(UpdateError::Parse(format!(
            "清单源返回 HTTP {}",
            resp.status().as_u16()
        )));
    }
    let doc: ManifestDocument = resp
        .json()
        .await
        .map_err(|e| UpdateError::Parse(e.to_string()))?;

    let Some(plat) = doc.platforms.get(platform) else {
        return Ok(UpdateCheckResult {
            current_version: CURRENT_VERSION.to_string(),
            latest_version: doc.version.clone(),
            has_update: false,
            source: "r2".to_string(),
            platform: platform.to_string(),
            released_at: doc.released_at,
            release_url: doc.release_url,
            release_notes: doc.release_notes,
            download_url: String::new(),
            file_name: String::new(),
            size_bytes: 0,
            sha256: String::new(),
        });
    };

    let (download_url, file_name, size_bytes, sha256) = if platform == "android" {
        if let Some(abi_entry) = plat.abis.get(current_android_abi()) {
            (
                abi_entry.url.clone(),
                abi_entry.file_name.clone(),
                abi_entry.size,
                abi_entry.sha256.clone(),
            )
        } else {
            (
                plat.url.clone(),
                plat.file_name.clone(),
                plat.size,
                plat.sha256.clone(),
            )
        }
    } else {
        (
            plat.url.clone(),
            plat.file_name.clone(),
            plat.size,
            plat.sha256.clone(),
        )
    };

    let effective_version = if plat.version.trim().is_empty() {
        doc.version.clone()
    } else {
        plat.version.clone()
    };
    let derived_name = if file_name.trim().is_empty() {
        download_url
            .rsplit('/')
            .next()
            .unwrap_or("JingshiDesk-update")
            .to_string()
    } else {
        file_name
    };

    Ok(UpdateCheckResult {
        current_version: CURRENT_VERSION.to_string(),
        latest_version: effective_version.clone(),
        has_update: is_newer_version(CURRENT_VERSION, &effective_version),
        source: "r2".to_string(),
        platform: platform.to_string(),
        released_at: doc.released_at,
        release_url: doc.release_url,
        release_notes: doc.release_notes,
        download_url,
        file_name: derived_name,
        size_bytes,
        sha256: sha256.trim().to_ascii_lowercase(),
    })
}

async fn fetch_github_release_update(
    client: &Client,
    platform: &str,
) -> Result<UpdateCheckResult, UpdateError> {
    let resp = client
        .get(GITHUB_LATEST_RELEASE_URL)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(UpdateError::Parse(format!(
            "GitHub API 返回 HTTP {}",
            resp.status().as_u16()
        )));
    }
    let json: Value = resp
        .json()
        .await
        .map_err(|e| UpdateError::Parse(e.to_string()))?;

    let tag = json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim_start_matches(['v', 'V'])
        .to_string();
    let release_url = json
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let release_notes = json
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let released_at = json
        .get("published_at")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let assets = json
        .get("assets")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let want_ext = match platform {
        "android" => ".apk",
        "windows" => ".exe",
        _ => "",
    };
    let mut download_url = String::new();
    let mut file_name = String::new();
    let mut size_bytes = 0u64;
    let mut sums_url = String::new();

    for asset in &assets {
        let name = asset.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let url = asset
            .get("browser_download_url")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if name.starts_with("SHA256SUMS") && name.ends_with(".txt") {
            sums_url = url.to_string();
        }
        if !want_ext.is_empty() && name.to_ascii_lowercase().ends_with(want_ext) && download_url.is_empty() {
            download_url = url.to_string();
            file_name = name.to_string();
            size_bytes = asset.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
        }
    }

    let mut sha256 = String::new();
    if !sums_url.is_empty() && !file_name.is_empty() {
        if let Ok(sr) = client.get(&sums_url).send().await {
            if let Ok(text) = sr.text().await {
                sha256 = parse_sha256_for_file(&text, &file_name).unwrap_or_default();
            }
        }
    }

    Ok(UpdateCheckResult {
        current_version: CURRENT_VERSION.to_string(),
        latest_version: tag.clone(),
        has_update: is_newer_version(CURRENT_VERSION, &tag) && !download_url.is_empty(),
        source: "github".to_string(),
        platform: platform.to_string(),
        released_at,
        release_url,
        release_notes,
        download_url,
        file_name,
        size_bytes,
        sha256,
    })
}

pub fn parse_sha256_for_file(sums_text: &str, target_file: &str) -> Option<String> {
    for line in sums_text.lines() {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?;
        if name.eq_ignore_ascii_case(target_file) && hash.len() == 64 {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// Downloads the update package with streaming progress, verifies exact byte length & SHA-256,
/// and cleans stale packages from the updates directory.
pub async fn download_and_verify_update<F>(
    info: &UpdateCheckResult,
    updates_dir: &Path,
    mut on_progress: F,
) -> Result<UpdateDownloadResult, UpdateError>
where
    F: FnMut(u64, Option<u64>),
{
    if !info.download_url.starts_with("https://") {
        return Err(UpdateError::Integrity("更新包地址必须使用 HTTPS".into()));
    }

    tokio::fs::create_dir_all(updates_dir).await?;

    // Clean older downloaded update packages so cache does not grow across releases.
    if let Ok(mut rd) = tokio::fs::read_dir(updates_dir).await {
        while let Ok(Some(entry)) = rd.next_entry().await {
            let p = entry.path();
            if p.is_file() {
                let _ = tokio::fs::remove_file(p).await;
            }
        }
    }

    let safe_name: String = info
        .file_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    let final_name = if safe_name.is_empty() {
        if info.platform == "android" {
            format!("JingshiDesk-v{}.apk", info.latest_version)
        } else {
            format!("JingshiDesk-v{}.exe", info.latest_version)
        }
    } else {
        safe_name
    };

    let target_path: PathBuf = updates_dir.join(&final_name);
    let tmp_path: PathBuf = updates_dir.join(format!("{final_name}.part"));

    let client = Client::builder()
        .user_agent(format!(
            "JingshiDesk/{CURRENT_VERSION} ({}; Tauri-Rust)",
            current_platform_key()
        ))
        .timeout(Duration::from_secs(300))
        .connect_timeout(Duration::from_secs(15))
        .build()?;

    let resp = apply_private_headers(client.get(&info.download_url), &info.download_url)
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(UpdateError::Integrity(format!(
            "安装包下载失败：HTTP {}",
            resp.status().as_u16()
        )));
    }

    let total_len = resp.content_length().or(if info.size_bytes > 0 {
        Some(info.size_bytes)
    } else {
        None
    });

    let mut file = tokio::fs::File::create(&tmp_path).await?;
    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let bytes = chunk?;
        file.write_all(&bytes).await?;
        hasher.update(&bytes);
        downloaded += bytes.len() as u64;
        on_progress(downloaded, total_len);
    }
    file.flush().await?;
    drop(file);

    if info.size_bytes > 0 && downloaded != info.size_bytes {
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return Err(UpdateError::Integrity(format!(
            "文件大小不匹配（期望 {} B，实得 {} B）",
            info.size_bytes, downloaded
        )));
    }

    let actual_hex = format!("{:x}", hasher.finalize());
    let expected_hex = info.sha256.trim().to_ascii_lowercase();
    let verified = if !expected_hex.is_empty() {
        if actual_hex != expected_hex {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err(UpdateError::Integrity(
                "SHA-256 完整性校验未通过，已自动清理损坏文件".into(),
            ));
        }
        true
    } else {
        false
    };

    if target_path.exists() {
        let _ = tokio::fs::remove_file(&target_path).await;
    }
    tokio::fs::rename(&tmp_path, &target_path).await?;

    Ok(UpdateDownloadResult {
        local_path: target_path.to_string_lossy().to_string(),
        file_name: final_name,
        size_bytes: downloaded,
        sha256: actual_hex,
        verified,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_cleanly() {
        assert!(is_newer_version("0.2.0", "0.3.0"));
        assert!(is_newer_version("0.2.9", "v0.10.0"));
        assert!(!is_newer_version("0.3.0", "0.3.0"));
        assert!(!is_newer_version("0.3.0", "0.2.9"));
        assert!(!is_newer_version("0.3.0", "not-a-version"));
    }

    #[test]
    fn parses_sha256sums_lines() {
        let sums = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  JingshiDesk-v0.3.0-windows-x64.exe\n\
                    bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  JingshiDesk-v0.3.0-android-arm64.apk\n";
        assert_eq!(
            parse_sha256_for_file(sums, "JingshiDesk-v0.3.0-android-arm64.apk").as_deref(),
            Some("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb")
        );
        assert!(parse_sha256_for_file(sums, "missing.apk").is_none());
    }

    #[test]
    fn matches_origin_strictly_so_client_key_never_leaks() {
        assert!(same_origin(
            "https://dl.example.com/manifest.json",
            "https://dl.example.com/releases/v0.3.0/app.apk"
        ));
        assert!(!same_origin(
            "https://dl.example.com/manifest.json",
            "https://github.com/Nolan-ac/JingshiDesk/releases/download/v0.3.0/app.exe"
        ));
    }
}
