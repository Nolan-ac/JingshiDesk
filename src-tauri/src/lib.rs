pub mod api;
pub mod commands;
pub mod jwt;
pub mod models;
pub mod storage;
pub mod updater;

use std::path::PathBuf;

use tauri::Manager;

use crate::api::JingshiApi;
use crate::commands::AppState;
use crate::storage::LocalStore;

fn resolve_directories(app: &tauri::App) -> (PathBuf, PathBuf) {
    let app_data = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from(".jingshidesk"));

    let downloads = app
        .path()
        .download_dir()
        .map(|d| d.join("JingshiDesk"))
        .or_else(|_| {
            dirs::download_dir()
                .map(|d| d.join("JingshiDesk"))
                .ok_or(())
        })
        .unwrap_or_else(|_| app_data.join("downloads"));

    (app_data, downloads)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let (app_data_dir, download_dir) = resolve_directories(app);
            let store = LocalStore::new(app_data_dir, download_dir)
                .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;
            let api = JingshiApi::new()
                .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;
            app.manage(AppState { api, store });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_filter_options,
            commands::search_products,
            commands::get_product_detail,
            commands::list_accounts,
            commands::get_current_profile,
            commands::start_wechat_login,
            commands::poll_wechat_login,
            commands::send_sms_code,
            commands::login_with_sms,
            commands::login_with_password,
            commands::renew_active_session,
            commands::login_with_token,
            commands::switch_account,
            commands::remove_account,
            commands::logout_current,
            commands::toggle_favorite,
            commands::toggle_cart,
            commands::fetch_cloud_library,
            commands::download_paper,
            commands::list_local_downloads,
            commands::delete_local_download,
            commands::open_local_file,
            commands::reveal_local_file,
            commands::open_external_url,
            commands::check_for_updates,
            commands::download_update_package,
            commands::install_update_package,
            commands::get_settings,
            commands::save_settings,
            commands::clear_offline_cache,
            commands::get_diagnostics,
        ])
        .run(tauri::generate_context!())
        .expect("error while running JingshiDesk Tauri application");
}
