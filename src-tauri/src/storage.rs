use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::jwt::inspect_jwt;
use crate::models::{
    mask_phone, AccountSummary, AppSettings, FilterOptions, LocalDownloadEntry, ProductDetail,
    ProductListResponse, StoredAccount,
};

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("文件系统读写失败: {0}")]
    Io(#[from] std::io::Error),
    #[error("数据序列化失败: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct AccountBook {
    active_key: Option<String>,
    accounts: Vec<StoredAccount>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedCatalogEntry {
    saved_at: i64,
    response: ProductListResponse,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedDetailEntry {
    saved_at: i64,
    detail: ProductDetail,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct OfflineCacheBook {
    filters: Option<(i64, FilterOptions)>,
    catalogs: HashMap<String, CachedCatalogEntry>,
    details: HashMap<i64, CachedDetailEntry>,
}

const MAX_CACHED_CATALOGS: usize = 48;
const MAX_CACHED_DETAILS: usize = 120;

#[derive(Debug, Clone)]
pub struct LocalStore {
    root_dir: PathBuf,
    default_download_dir: PathBuf,
}

impl LocalStore {
    pub fn new(root_dir: PathBuf, default_download_dir: PathBuf) -> Result<Self, StorageError> {
        fs::create_dir_all(&root_dir)?;
        let _ = fs::create_dir_all(&default_download_dir);
        Ok(Self {
            root_dir,
            default_download_dir,
        })
    }

    pub fn root_dir(&self) -> &Path {
        &self.root_dir
    }

    fn accounts_path(&self) -> PathBuf {
        self.root_dir.join("accounts.json")
    }

    fn settings_path(&self) -> PathBuf {
        self.root_dir.join("settings.json")
    }

    fn downloads_path(&self) -> PathBuf {
        self.root_dir.join("downloads.json")
    }

    fn cache_path(&self) -> PathBuf {
        self.root_dir.join("offline_cache.json")
    }

    fn read_json_or_default<T: for<'de> Deserialize<'de> + Default>(&self, path: &Path) -> T {
        match fs::read_to_string(path) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            Err(_) => T::default(),
        }
    }

    fn write_json_atomic<T: Serialize>(&self, path: &Path, data: &T) -> Result<(), StorageError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        let serialized = serde_json::to_string_pretty(data)?;
        fs::write(&tmp, serialized)?;
        // Windows fs::rename fails if target exists in some environments; remove/replace safely.
        if path.exists() {
            let _ = fs::remove_file(path);
        }
        fs::rename(&tmp, path)?;
        Ok(())
    }

    // ==================== Accounts ====================

    fn load_account_book(&self) -> AccountBook {
        self.read_json_or_default(&self.accounts_path())
    }

    pub fn list_account_summaries(&self) -> Vec<AccountSummary> {
        let book = self.load_account_book();
        let active_key = book.active_key.as_deref();
        book.accounts
            .into_iter()
            .map(|a| to_summary(&a, active_key == Some(a.key.as_str())))
            .collect()
    }

    pub fn active_account(&self) -> Option<StoredAccount> {
        let book = self.load_account_book();
        let key = book.active_key.as_deref()?;
        book.accounts.into_iter().find(|a| a.key == key)
    }

    pub fn active_token(&self) -> Option<String> {
        self.active_account()
            .map(|a| a.token)
            .filter(|t| !t.trim().is_empty())
    }

    pub fn update_active_token(&self, new_token: String) -> Result<Option<AccountSummary>, StorageError> {
        let mut book = self.load_account_book();
        let Some(active_key) = book.active_key.clone() else {
            return Ok(None);
        };
        if let Some(found) = book.accounts.iter_mut().find(|a| a.key == active_key) {
            found.token = new_token;
            found.last_login_at = Utc::now().timestamp();
            let updated = found.clone();
            self.write_json_atomic(&self.accounts_path(), &book)?;
            Ok(Some(to_summary(&updated, true)))
        } else {
            Ok(None)
        }
    }

    pub fn upsert_account(&self, mut account: StoredAccount) -> Result<AccountSummary, StorageError> {
        let mut book = self.load_account_book();
        if let Some(existing) = book.accounts.iter_mut().find(|a| a.key == account.key) {
            // Preserve previously saved auto-renew credentials unless explicitly overwritten.
            if account.saved_account.is_none() && account.saved_password.is_none() {
                account.saved_account = existing.saved_account.clone();
                account.saved_password = existing.saved_password.clone();
            }
            *existing = account.clone();
        } else {
            book.accounts.insert(0, account.clone());
        }
        book.active_key = Some(account.key.clone());
        self.write_json_atomic(&self.accounts_path(), &book)?;
        Ok(to_summary(&account, true))
    }

    pub fn switch_account(&self, key: &str) -> Result<Option<AccountSummary>, StorageError> {
        let mut book = self.load_account_book();
        if let Some(found) = book.accounts.iter().find(|a| a.key == key).cloned() {
            book.active_key = Some(found.key.clone());
            self.write_json_atomic(&self.accounts_path(), &book)?;
            Ok(Some(to_summary(&found, true)))
        } else {
            Ok(None)
        }
    }

    pub fn remove_account(&self, key: &str) -> Result<Vec<AccountSummary>, StorageError> {
        let mut book = self.load_account_book();
        book.accounts.retain(|a| a.key != key);
        if book.active_key.as_deref() == Some(key) {
            book.active_key = book.accounts.first().map(|a| a.key.clone());
        }
        self.write_json_atomic(&self.accounts_path(), &book)?;
        Ok(self.list_account_summaries())
    }

    pub fn clear_active_session(&self) -> Result<(), StorageError> {
        let mut book = self.load_account_book();
        if let Some(active) = book.active_key.clone() {
            book.accounts.retain(|a| a.key != active);
        }
        book.active_key = book.accounts.first().map(|a| a.key.clone());
        self.write_json_atomic(&self.accounts_path(), &book)
    }

    // ==================== Settings ====================

    pub fn load_settings(&self) -> AppSettings {
        let mut s: AppSettings = self.read_json_or_default(&self.settings_path());
        if s.download_dir.trim().is_empty() {
            s.download_dir = self.default_download_dir.to_string_lossy().to_string();
        }
        if !matches!(s.theme.as_str(), "system" | "light" | "dark") {
            s.theme = "system".to_string();
        }
        s
    }

    pub fn save_settings(&self, mut settings: AppSettings) -> Result<AppSettings, StorageError> {
        if settings.download_dir.trim().is_empty() {
            settings.download_dir = self.default_download_dir.to_string_lossy().to_string();
        }
        if !matches!(settings.theme.as_str(), "system" | "light" | "dark") {
            settings.theme = "system".to_string();
        }
        fs::create_dir_all(&settings.download_dir)?;
        self.write_json_atomic(&self.settings_path(), &settings)?;
        Ok(settings)
    }

    pub fn resolved_download_dir(&self) -> PathBuf {
        let s = self.load_settings();
        let p = PathBuf::from(s.download_dir);
        let _ = fs::create_dir_all(&p);
        p
    }

    // ==================== Local Download Library ====================

    pub fn list_downloads(&self) -> Vec<LocalDownloadEntry> {
        let mut items: Vec<LocalDownloadEntry> = self.read_json_or_default(&self.downloads_path());
        for item in &mut items {
            item.exists = Path::new(&item.local_path).exists();
        }
        items.sort_by(|a, b| b.downloaded_at.cmp(&a.downloaded_at));
        items
    }

    pub fn record_download(&self, mut entry: LocalDownloadEntry) -> Result<LocalDownloadEntry, StorageError> {
        let mut items: Vec<LocalDownloadEntry> = self.read_json_or_default(&self.downloads_path());
        items.retain(|i| !(i.product_id == entry.product_id && i.format_key == entry.format_key));
        entry.exists = Path::new(&entry.local_path).exists();
        items.insert(0, entry.clone());
        self.write_json_atomic(&self.downloads_path(), &items)?;
        Ok(entry)
    }

    pub fn delete_download(&self, id: &str, delete_file: bool) -> Result<Vec<LocalDownloadEntry>, StorageError> {
        let mut items: Vec<LocalDownloadEntry> = self.read_json_or_default(&self.downloads_path());
        if delete_file {
            if let Some(found) = items.iter().find(|i| i.id == id) {
                let path = Path::new(&found.local_path);
                if path.exists() {
                    let _ = fs::remove_file(path);
                }
            }
        }
        items.retain(|i| i.id != id);
        self.write_json_atomic(&self.downloads_path(), &items)?;
        Ok(self.list_downloads())
    }

    // ==================== Offline Cache ====================

    fn load_cache_book(&self) -> OfflineCacheBook {
        self.read_json_or_default(&self.cache_path())
    }

    pub fn save_filters_cache(&self, filters: &FilterOptions) {
        let mut book = self.load_cache_book();
        book.filters = Some((Utc::now().timestamp(), filters.clone()));
        let _ = self.write_json_atomic(&self.cache_path(), &book);
    }

    pub fn load_filters_cache(&self) -> Option<FilterOptions> {
        self.load_cache_book().filters.map(|(_, f)| f)
    }

    pub fn save_catalog_cache(&self, key: String, response: &ProductListResponse) {
        let mut book = self.load_cache_book();
        book.catalogs.insert(
            key,
            CachedCatalogEntry {
                saved_at: Utc::now().timestamp(),
                response: response.clone(),
            },
        );
        if book.catalogs.len() > MAX_CACHED_CATALOGS {
            let mut entries: Vec<(String, i64)> = book
                .catalogs
                .iter()
                .map(|(k, v)| (k.clone(), v.saved_at))
                .collect();
            entries.sort_by_key(|(_, ts)| *ts);
            for (k, _) in entries.into_iter().take(book.catalogs.len() - MAX_CACHED_CATALOGS) {
                book.catalogs.remove(&k);
            }
        }
        let _ = self.write_json_atomic(&self.cache_path(), &book);
    }

    pub fn load_catalog_cache(&self, key: &str) -> Option<ProductListResponse> {
        let book = self.load_cache_book();
        book.catalogs.get(key).map(|entry| {
            let mut resp = entry.response.clone();
            resp.from_cache = true;
            resp.cached_at = Some(entry.saved_at);
            resp
        })
    }

    pub fn save_detail_cache(&self, detail: &ProductDetail) {
        let mut book = self.load_cache_book();
        book.details.insert(
            detail.id,
            CachedDetailEntry {
                saved_at: Utc::now().timestamp(),
                detail: detail.clone(),
            },
        );
        if book.details.len() > MAX_CACHED_DETAILS {
            let mut entries: Vec<(i64, i64)> = book
                .details
                .iter()
                .map(|(k, v)| (*k, v.saved_at))
                .collect();
            entries.sort_by_key(|(_, ts)| *ts);
            for (k, _) in entries.into_iter().take(book.details.len() - MAX_CACHED_DETAILS) {
                book.details.remove(&k);
            }
        }
        let _ = self.write_json_atomic(&self.cache_path(), &book);
    }

    pub fn load_detail_cache(&self, id: i64) -> Option<ProductDetail> {
        let book = self.load_cache_book();
        book.details.get(&id).map(|entry| {
            let mut d = entry.detail.clone();
            d.from_cache = true;
            d.cached_at = Some(entry.saved_at);
            d
        })
    }

    pub fn clear_cache(&self) -> Result<(), StorageError> {
        let book = OfflineCacheBook::default();
        self.write_json_atomic(&self.cache_path(), &book)
    }

    pub fn cache_counts(&self) -> (usize, usize) {
        let book = self.load_cache_book();
        (book.catalogs.len(), book.details.len())
    }
}

fn to_summary(a: &StoredAccount, active: bool) -> AccountSummary {
    let jwt = inspect_jwt(&a.token);
    let auto_renew_enabled = a
        .saved_account
        .as_deref()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false)
        && a.saved_password
            .as_deref()
            .map(|s| !s.is_empty())
            .unwrap_or(false);
    AccountSummary {
        key: a.key.clone(),
        uid: a.uid,
        nickname: if a.nickname.trim().is_empty() {
            format!("用户 #{}", a.uid)
        } else {
            a.nickname.clone()
        },
        phone_masked: mask_phone(&a.phone),
        avatar: a.avatar.clone(),
        is_vip: a.is_vip,
        vip_name: a.vip_name.clone(),
        source: a.source.clone(),
        last_login_at: a.last_login_at,
        active,
        token_expired: jwt.is_expired,
        token_remaining: jwt.remaining_label,
        auto_renew_enabled,
    }
}

/// Sanitizes a user/API filename safely for both Windows and Android filesystems.
pub fn sanitize_filename(name: &str, ext: &str) -> String {
    let mut cleaned = String::with_capacity(name.len());
    for ch in name.chars() {
        let forbidden = matches!(
            ch,
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0'..='\x1f'
        );
        if forbidden {
            cleaned.push('_');
        } else {
            cleaned.push(ch);
        }
    }
    let collapsed: String = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim_matches(|c| c == '.' || c == ' ' || c == '_');
    let mut stem: String = trimmed.chars().take(85).collect();
    if stem.is_empty() {
        stem = "jingshibang_paper".to_string();
    }
    let upper = stem.to_ascii_uppercase();
    if matches!(
        upper.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "COM1" | "COM2" | "COM3" | "COM4" | "LPT1" | "LPT2" | "LPT3"
    ) {
        stem = format!("paper_{stem}");
    }
    let clean_ext = ext
        .trim_start_matches('.')
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>();
    let final_ext = if clean_ext.is_empty() {
        "pdf".to_string()
    } else {
        clean_ext.to_ascii_lowercase()
    };
    format!("{stem}.{final_ext}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn sanitizes_dangerous_windows_and_android_filenames() {
        assert_eq!(
            sanitize_filename(r#"../../2026:海淀*高一/期末?"#, "pdf"),
            "2026_海淀_高一_期末.pdf"
        );
        assert_eq!(sanitize_filename("CON", ".DOCX"), "paper_CON.docx");
        assert_eq!(sanitize_filename("   ...  ", ""), "jingshibang_paper.pdf");
    }

    #[test]
    fn manages_multiple_accounts_and_switching() {
        let dir = tempdir().unwrap();
        let store = LocalStore::new(dir.path().join("data"), dir.path().join("dl")).unwrap();
        let a1 = StoredAccount {
            key: "uid:101".into(),
            uid: 101,
            nickname: "张老师".into(),
            phone: "13800138000".into(),
            avatar: String::new(),
            is_vip: true,
            vip_name: "VIP".into(),
            token: "a.b.c".into(),
            source: "wechat".into(),
            last_login_at: 100,
            saved_account: Some("13800138000".into()),
            saved_password: Some("Secret123".into()),
        };
        let a2 = StoredAccount {
            key: "uid:202".into(),
            uid: 202,
            nickname: "李同学".into(),
            phone: "13900139000".into(),
            avatar: String::new(),
            is_vip: false,
            vip_name: String::new(),
            token: "d.e.f".into(),
            source: "sms".into(),
            last_login_at: 200,
            saved_account: None,
            saved_password: None,
        };
        store.upsert_account(a1).unwrap();
        store.upsert_account(a2).unwrap();
        assert_eq!(store.active_token().as_deref(), Some("d.e.f"));

        let switched = store.switch_account("uid:101").unwrap().unwrap();
        assert!(switched.active);
        assert!(switched.auto_renew_enabled);
        let serialized_summary = serde_json::to_string(&switched).unwrap();
        assert!(!serialized_summary.contains("Secret123"));
        assert_eq!(switched.uid, 101);
        assert_eq!(store.active_token().as_deref(), Some("a.b.c"));

        let renewed = store.update_active_token("new.jwt.tok".into()).unwrap().unwrap();
        assert!(renewed.auto_renew_enabled);
        assert_eq!(store.active_token().as_deref(), Some("new.jwt.tok"));

        let remaining = store.remove_account("uid:101").unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].uid, 202);
        assert!(remaining[0].active);
    }

    #[test]
    fn persists_download_entries_and_offline_cache() {
        let dir = tempdir().unwrap();
        let dl_dir = dir.path().join("dl");
        let store = LocalStore::new(dir.path().join("data"), dl_dir.clone()).unwrap();
        let sample_file = dl_dir.join("test.pdf");
        fs::write(&sample_file, b"%PDF-1.4 sample").unwrap();

        store
            .record_download(LocalDownloadEntry {
                id: "1:pdf_answer".into(),
                product_id: 1,
                store_name: "测试试卷".into(),
                store_subject: "数学".into(),
                store_type: "(上)期末".into(),
                district: "海淀".into(),
                format_key: "pdf_answer".into(),
                format_label: "PDF 答案版".into(),
                file_name: "test.pdf".into(),
                local_path: sample_file.to_string_lossy().to_string(),
                size_bytes: 15,
                downloaded_at: 12345,
                exists: false,
            })
            .unwrap();

        let list = store.list_downloads();
        assert_eq!(list.len(), 1);
        assert!(list[0].exists);

        let after_del = store.delete_download("1:pdf_answer", true).unwrap();
        assert!(after_del.is_empty());
        assert!(!sample_file.exists());
    }
}
