use chrono::Utc;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;

use crate::api::{ApiError, JingshiApi};
use crate::jwt::{is_plausible_jwt, normalize_token};
use crate::models::{
    AccountSummary, AppSettings, CloudLibraryPage, DiagnosticsReport, DownloadOutcome,
    FilterOptions, LocalDownloadEntry, ProductDetail, ProductListResponse, ProductQuery,
    StoredAccount, UserProfile, WechatPollResult, WechatQrSession,
};
use crate::storage::LocalStore;

pub struct AppState {
    pub api: JingshiApi,
    pub store: LocalStore,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgressPayload {
    pub product_id: i64,
    pub format_key: String,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub percent: Option<u8>,
}

fn err_str<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

// ==================== Catalog & Filters ====================

#[tauri::command]
pub async fn get_filter_options(state: State<'_, AppState>) -> Result<FilterOptions, String> {
    let token = state.store.active_token();
    match state.api.fetch_filter_options(token.as_deref()).await {
        Ok(opts) => {
            state.store.save_filters_cache(&opts);
            Ok(opts)
        }
        Err(_) => Ok(state.store.load_filters_cache().unwrap_or_default()),
    }
}

#[tauri::command]
pub async fn search_products(
    query: ProductQuery,
    state: State<'_, AppState>,
) -> Result<ProductListResponse, String> {
    let token = state.store.active_token();
    let cache_key = query.cache_key();
    match state.api.list_products(&query, token.as_deref()).await {
        Ok(resp) => {
            state.store.save_catalog_cache(cache_key, &resp);
            Ok(resp)
        }
        Err(e) => {
            if let Some(cached) = state.store.load_catalog_cache(&cache_key) {
                Ok(cached)
            } else {
                Err(err_str(e))
            }
        }
    }
}

#[tauri::command]
pub async fn get_product_detail(
    product_id: i64,
    state: State<'_, AppState>,
) -> Result<ProductDetail, String> {
    let token = state.store.active_token();
    match state
        .api
        .get_product_detail(product_id, token.as_deref())
        .await
    {
        Ok(detail) => {
            state.store.save_detail_cache(&detail);
            Ok(detail)
        }
        Err(e) => {
            if let Some(cached) = state.store.load_detail_cache(product_id) {
                Ok(cached)
            } else {
                Err(err_str(e))
            }
        }
    }
}

// ==================== Accounts & Authentication ====================

#[tauri::command]
pub fn list_accounts(state: State<'_, AppState>) -> Vec<AccountSummary> {
    state.store.list_account_summaries()
}

#[tauri::command]
pub async fn get_current_profile(state: State<'_, AppState>) -> Result<Option<UserProfile>, String> {
    let Some(token) = state.store.active_token() else {
        return Ok(None);
    };
    let profile = state.api.fetch_user_profile(&token).await.map_err(err_str)?;
    // Keep stored account metadata fresh.
    if let Some(mut active) = state.store.active_account() {
        active.nickname = profile.nickname.clone();
        active.phone = profile.phone.clone();
        active.avatar = profile.avatar.clone();
        active.is_vip = profile.is_vip;
        active.vip_name = profile.vip_name.clone();
        let _ = state.store.upsert_account(active);
    }
    Ok(Some(profile))
}

#[tauri::command]
pub async fn start_wechat_login(state: State<'_, AppState>) -> Result<WechatQrSession, String> {
    state.api.get_wechat_qr().await.map_err(err_str)
}

#[tauri::command]
pub async fn poll_wechat_login(
    wechat_flag: String,
    state: State<'_, AppState>,
) -> Result<WechatPollResult, String> {
    let Some(token) = state
        .api
        .poll_wechat_login(&wechat_flag)
        .await
        .map_err(err_str)?
    else {
        return Ok(WechatPollResult {
            logged_in: false,
            account: None,
            profile: None,
        });
    };

    let (summary, profile) = finalize_login(&state, token, "wechat").await?;
    Ok(WechatPollResult {
        logged_in: true,
        account: Some(summary),
        profile: Some(profile),
    })
}

#[tauri::command]
pub async fn send_sms_code(phone: String, state: State<'_, AppState>) -> Result<String, String> {
    state.api.send_sms_code(&phone).await.map_err(err_str)
}

#[tauri::command]
pub async fn login_with_sms(
    phone: String,
    captcha: String,
    state: State<'_, AppState>,
) -> Result<(AccountSummary, UserProfile), String> {
    let token = state
        .api
        .login_mobile(&phone, &captcha)
        .await
        .map_err(err_str)?;
    finalize_login(&state, token, "sms").await
}

#[tauri::command]
pub async fn login_with_token(
    raw_token: String,
    state: State<'_, AppState>,
) -> Result<(AccountSummary, UserProfile), String> {
    if !is_plausible_jwt(&raw_token) {
        return Err("令牌格式无效：请粘贴完整的 JWT Token（三段以小数点分隔）".to_string());
    }
    let clean = normalize_token(&raw_token);
    finalize_login(&state, clean, "token").await
}

async fn finalize_login(
    state: &State<'_, AppState>,
    token: String,
    source: &str,
) -> Result<(AccountSummary, UserProfile), String> {
    let profile = state.api.fetch_user_profile(&token).await.map_err(err_str)?;
    let key = if profile.uid > 0 {
        format!("uid:{}", profile.uid)
    } else if !profile.phone.is_empty() {
        format!("phone:{}", profile.phone)
    } else {
        format!("tok:{}", Utc::now().timestamp())
    };
    let stored = StoredAccount {
        key,
        uid: profile.uid,
        nickname: profile.nickname.clone(),
        phone: profile.phone.clone(),
        avatar: profile.avatar.clone(),
        is_vip: profile.is_vip,
        vip_name: profile.vip_name.clone(),
        token,
        source: source.to_string(),
        last_login_at: Utc::now().timestamp(),
    };
    let summary = state.store.upsert_account(stored).map_err(err_str)?;
    Ok((summary, profile))
}

#[tauri::command]
pub async fn switch_account(
    key: String,
    state: State<'_, AppState>,
) -> Result<Option<AccountSummary>, String> {
    state.store.switch_account(&key).map_err(err_str)
}

#[tauri::command]
pub async fn remove_account(
    key: String,
    state: State<'_, AppState>,
) -> Result<Vec<AccountSummary>, String> {
    state.store.remove_account(&key).map_err(err_str)
}

#[tauri::command]
pub async fn logout_current(state: State<'_, AppState>) -> Result<Vec<AccountSummary>, String> {
    if let Some(tok) = state.store.active_token() {
        let _ = state.api.logout(&tok).await;
    }
    state.store.clear_active_session().map_err(err_str)?;
    Ok(state.store.list_account_summaries())
}

// ==================== Cloud Library & Interactions ====================

#[tauri::command]
pub async fn toggle_favorite(
    product_id: i64,
    collect: bool,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let token = state
        .store
        .active_token()
        .ok_or_else(|| ApiError::AuthRequired.to_string())?;
    state
        .api
        .toggle_favorite(product_id, collect, &token)
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn toggle_cart(
    product_id: i64,
    cart_id: i64,
    add: bool,
    state: State<'_, AppState>,
) -> Result<(bool, i64), String> {
    let token = state
        .store
        .active_token()
        .ok_or_else(|| ApiError::AuthRequired.to_string())?;
    state
        .api
        .toggle_cart(product_id, cart_id, add, &token)
        .await
        .map_err(err_str)
}

#[tauri::command]
pub async fn fetch_cloud_library(
    tab: String,
    page: u32,
    limit: u32,
    state: State<'_, AppState>,
) -> Result<CloudLibraryPage, String> {
    let token = state
        .store
        .active_token()
        .ok_or_else(|| ApiError::AuthRequired.to_string())?;
    state
        .api
        .fetch_cloud_library(&tab, page, limit, &token)
        .await
        .map_err(err_str)
}

// ==================== Official Authorized Download & Local Library ====================

#[tauri::command]
pub async fn download_paper(
    product_id: i64,
    format_key: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<DownloadOutcome, String> {
    let token = state
        .store
        .active_token()
        .ok_or_else(|| ApiError::AuthRequired.to_string())?;
    let download_dir = state.store.resolved_download_dir();

    let fmt_for_event = format_key.clone();
    let app_for_event = app.clone();
    let (detail, outcome) = state
        .api
        .download_entitled_paper(product_id, &format_key, &download_dir, &token, |done, total| {
            let percent = total
                .filter(|&t| t > 0)
                .map(|t| ((done.saturating_mul(100)) / t).min(100) as u8);
            let _ = app_for_event.emit(
                "download-progress",
                DownloadProgressPayload {
                    product_id,
                    format_key: fmt_for_event.clone(),
                    downloaded: done,
                    total,
                    percent,
                },
            );
        })
        .await
        .map_err(err_str)?;

    if outcome.kind == "file" {
        if let (Some(local_path), Some(file_name)) =
            (outcome.local_path.clone(), outcome.file_name.clone())
        {
            let format_label = match format_key.as_str() {
                "pdf_answer" => "PDF 答案版",
                "pdf_paper" => "PDF 试卷版",
                "word_answer" => "Word 答案版",
                "word_paper" => "Word 试卷版",
                _ => "官方附件",
            };
            let entry = LocalDownloadEntry {
                id: format!("{}:{}", detail.id, format_key),
                product_id: detail.id,
                store_name: detail.store_name.clone(),
                store_subject: detail.store_subject.clone(),
                store_type: detail.store_type.clone(),
                district: detail.district.clone(),
                format_key: format_key.clone(),
                format_label: format_label.to_string(),
                file_name,
                local_path,
                size_bytes: outcome.size_bytes,
                downloaded_at: Utc::now().timestamp(),
                exists: true,
            };
            let _ = state.store.record_download(entry);
        }
    }

    Ok(outcome)
}

#[tauri::command]
pub fn list_local_downloads(state: State<'_, AppState>) -> Vec<LocalDownloadEntry> {
    state.store.list_downloads()
}

#[tauri::command]
pub fn delete_local_download(
    id: String,
    delete_file: bool,
    state: State<'_, AppState>,
) -> Result<Vec<LocalDownloadEntry>, String> {
    state
        .store
        .delete_download(&id, delete_file)
        .map_err(err_str)
}

#[tauri::command]
pub fn open_local_file(path: String, app: AppHandle) -> Result<(), String> {
    if !std::path::Path::new(&path).exists() {
        return Err("本地文件已被移动或删除".to_string());
    }
    app.opener().open_path(path, None::<&str>).map_err(err_str)
}

#[tauri::command]
pub fn reveal_local_file(path: String, app: AppHandle) -> Result<(), String> {
    let target = std::path::Path::new(&path);
    if !target.exists() {
        return Err("本地文件已被移动或删除".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        app.opener()
            .reveal_item_in_dir(target)
            .map_err(err_str)
    }
    #[cfg(not(target_os = "windows"))]
    {
        app.opener().open_path(path, None::<&str>).map_err(err_str)
    }
}

#[tauri::command]
pub fn open_external_url(url: String, app: AppHandle) -> Result<(), String> {
    if !(url.starts_with("https://www.jingshibang.com/")
        || url.starts_with("https://jingshibang.com/")
        || url.starts_with("https://pan.baidu.com/"))
    {
        return Err("仅允许打开官方认证域名链接".to_string());
    }
    app.opener().open_url(url, None::<&str>).map_err(err_str)
}

// ==================== Settings & Diagnostics ====================

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> AppSettings {
    state.store.load_settings()
}

#[tauri::command]
pub fn save_settings(
    settings: AppSettings,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    state.store.save_settings(settings).map_err(err_str)
}

#[tauri::command]
pub fn clear_offline_cache(state: State<'_, AppState>) -> Result<(), String> {
    state.store.clear_cache().map_err(err_str)
}

#[tauri::command]
pub async fn get_diagnostics(state: State<'_, AppState>) -> Result<DiagnosticsReport, String> {
    let (api_reachable, api_latency_ms) = state.api.ping_latency().await;
    let (cached_queries, cached_details) = state.store.cache_counts();
    let platform = if cfg!(target_os = "android") {
        "Android"
    } else if cfg!(target_os = "windows") {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else {
        "Linux"
    };

    Ok(DiagnosticsReport {
        platform: platform.to_string(),
        api_reachable,
        api_latency_ms,
        app_data_dir: state.store.root_dir().to_string_lossy().to_string(),
        download_dir: state
            .store
            .resolved_download_dir()
            .to_string_lossy()
            .to_string(),
        saved_accounts: state.store.list_account_summaries().len(),
        cached_queries,
        cached_details,
        local_downloads: state.store.list_downloads().len(),
    })
}
