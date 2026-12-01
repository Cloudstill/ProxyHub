pub mod adapters;
pub mod clash;
pub mod commands;
pub mod config;
pub mod diagnostics;
pub mod discovery;
pub mod launcher;

use std::sync::Mutex;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager, WindowEvent,
};

use crate::commands::AppState;
use crate::config::ConfigSession;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let config = ConfigSession::start();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState {
            config: Mutex::new(config),
        })
        .setup(|app| {
            let show_item = MenuItem::with_id(app, "show", "打开 ProxyHub", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "退出 ProxyHub", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("ProxyHub — AI Application Proxy Manager")
                .on_menu_event(|app_handle, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(window) = app_handle.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.unminimize();
                            let _ = window.set_focus();
                        }
                    }
                    "quit" => {
                        app_handle.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app_handle = tray.app_handle();
                        if let Some(window) = app_handle.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.unminimize();
                            let _ = window.set_focus();
                        }
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }

            let _ = tray_builder.build(app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let minimize = window
                    .state::<AppState>()
                    .config
                    .lock()
                    .ok()
                    .and_then(|c| c.ready().ok().map(|cfg| cfg.preferences.minimize_to_tray))
                    .unwrap_or(false);
                if minimize {
                    let _ = window.hide();
                    api.prevent_close();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_config,
            commands::get_config_path,
            commands::update_global_proxy,
            commands::update_clash_config,
            commands::update_preferences,
            commands::upsert_app,
            commands::delete_app,
            commands::scan_installed_apps,
            commands::get_runtime_statuses,
            commands::launch_configured_app,
            commands::stop_running_app,
            commands::generate_app_shortcut,
            commands::generate_cli_shim,
            commands::get_system_proxy,
            commands::detect_local_proxies,
            commands::check_clash_status,
            commands::run_diagnostics,
            commands::analyze_log_text,
            commands::export_config_string,
            commands::import_config_string,
            commands::save_text_file,
            commands::read_text_file,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ProxyHub application");
}
