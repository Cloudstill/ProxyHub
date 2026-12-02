use std::fs;
use std::sync::Mutex;
use tauri::State;
use uuid::Uuid;

use crate::clash::{fetch_clash_status, ClashStatus};
use crate::config::{
    config_file_path, export_config_json, import_config_json, AppProfile, ClashConfig, ConfigSession,
    GlobalProxyConfig, ProxyHubConfig, UiPreferences,
};
use crate::diagnostics::{
    analyze_error_log, probe_local_proxy_ports, run_full_diagnostics, DetectedProxyPort,
    DiagnosticReport, LogAnalysisResult,
};
use crate::discovery::{discover_apps, read_system_proxy, DiscoveredAppResult, SystemProxyInfo};
use crate::launcher::{
    create_cli_shim, create_desktop_shortcut, get_all_runtime_statuses, launch_app,
    terminate_app_processes, AppRuntimeStatus, ArtifactCreatedResult, ExistingProcessAction,
    LaunchResult,
};

pub struct AppState {
    pub(crate) config: Mutex<ConfigSession>,
}

#[tauri::command]
pub fn get_config(
    state: State<'_, AppState>,
    reload_conflict: Option<bool>,
) -> Result<ProxyHubConfig, String> {
    let mut session = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
    if reload_conflict == Some(true) {
        session.reload_after_conflict()
    } else {
        session.read_or_retry()
    }
}

#[tauri::command]
pub fn get_config_path() -> Result<String, String> {
    Ok(config_file_path()?.to_string_lossy().to_string())
}

#[tauri::command]
pub fn update_global_proxy(
    state: State<'_, AppState>,
    global_proxy: GlobalProxyConfig,
) -> Result<ProxyHubConfig, String> {
    let mut guard = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
    let current = guard.ready()?;
    if global_proxy.host.trim().is_empty() {
        return Err("代理主机地址不能为空".to_string());
    }
    if global_proxy.port == 0 {
        return Err("代理端口必须大于 0".to_string());
    }
    let mut next = current.clone();
    next.global_proxy = global_proxy;
    guard.commit(next)
}

#[tauri::command]
pub fn update_clash_config(
    state: State<'_, AppState>,
    clash: ClashConfig,
) -> Result<ProxyHubConfig, String> {
    let mut guard = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
    let mut next = guard.ready()?.clone();
    next.clash = clash;
    guard.commit(next)
}

#[tauri::command]
pub fn update_preferences(
    state: State<'_, AppState>,
    preferences: UiPreferences,
) -> Result<ProxyHubConfig, String> {
    let mut guard = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
    let mut next = guard.ready()?.clone();
    next.preferences = preferences;
    guard.commit(next)
}

#[tauri::command]
pub fn upsert_app(
    state: State<'_, AppState>,
    mut app: AppProfile,
) -> Result<ProxyHubConfig, String> {
    let mut guard = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
    let current = guard.ready()?;
    if app.name.trim().is_empty() {
        return Err("应用名称不能为空".to_string());
    }
    if app.id.trim().is_empty() {
        app.id = format!("custom-{}", &Uuid::new_v4().to_string()[..8]);
    }
    if app.icon_text.trim().is_empty() {
        app.icon_text = app
            .name
            .chars()
            .next()
            .unwrap_or('A')
            .to_uppercase()
            .to_string();
    }

    let mut next = current.clone();
    if let Some(existing) = next.apps.iter_mut().find(|a| a.id == app.id) {
        *existing = app;
    } else {
        next.apps.push(app);
    }
    guard.commit(next)
}

#[tauri::command]
pub fn delete_app(
    state: State<'_, AppState>,
    app_id: String,
) -> Result<ProxyHubConfig, String> {
    let mut guard = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
    let mut next = guard.ready()?.clone();
    next.apps.retain(|a| a.id != app_id);
    guard.commit(next)
}

#[tauri::command]
pub fn scan_installed_apps(
    state: State<'_, AppState>,
    apply_detected_paths: bool,
) -> Result<Vec<DiscoveredAppResult>, String> {
    let mut guard = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
    let results = discover_apps(&guard.ready()?.apps);
    if apply_detected_paths {
        let mut next = guard.ready()?.clone();
        let mut changed = false;
        for res in &results {
            if let Some(detected) = &res.detected_path {
                if let Some(app) = next.apps.iter_mut().find(|a| a.id == res.app_id) {
                    if app.executable_path.trim().is_empty() {
                        app.executable_path = detected.clone();
                        changed = true;
                    }
                }
            }
        }
        if changed {
            guard.commit(next)?;
        }
    }
    Ok(results)
}

#[tauri::command]
pub fn get_runtime_statuses(
    state: State<'_, AppState>,
) -> Result<Vec<AppRuntimeStatus>, String> {
    let apps = state
        .config
        .lock()
        .map_err(|_| "配置锁异常".to_string())?
        .ready()?
        .apps
        .clone();
    Ok(get_all_runtime_statuses(&apps))
}

#[tauri::command]
pub fn launch_configured_app(
    state: State<'_, AppState>,
    app_id: String,
    force_restart: bool,
    // Optional so callers predating the one-shot choice retain their normal warning.
    allow_existing: Option<bool>,
) -> Result<LaunchResult, String> {
    let guard = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
    let cfg = guard.ready()?;
    let app = cfg
        .apps
        .iter()
        .find(|a| a.id == app_id)
        .ok_or_else(|| format!("未找到应用：{app_id}"))?;
    let existing = ExistingProcessAction::for_request(
        force_restart,
        allow_existing,
        cfg.preferences.warn_on_stale_process,
    )?;
    launch_app(app, &cfg.global_proxy, existing)
}

#[tauri::command]
pub fn stop_running_app(state: State<'_, AppState>, app_id: String) -> Result<usize, String> {
    let guard = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
    let cfg = guard.ready()?;
    let app = cfg
        .apps
        .iter()
        .find(|a| a.id == app_id)
        .ok_or_else(|| format!("未找到应用：{app_id}"))?;
    terminate_app_processes(app)
}

#[tauri::command]
pub fn generate_app_shortcut(
    state: State<'_, AppState>,
    app_id: String,
) -> Result<ArtifactCreatedResult, String> {
    let guard = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
    let cfg = guard.ready()?;
    let app = cfg
        .apps
        .iter()
        .find(|a| a.id == app_id)
        .ok_or_else(|| format!("未找到应用：{app_id}"))?;
    create_desktop_shortcut(app, &cfg.global_proxy)
}

#[tauri::command]
pub fn generate_cli_shim(
    state: State<'_, AppState>,
    app_id: String,
) -> Result<ArtifactCreatedResult, String> {
    let guard = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
    let cfg = guard.ready()?;
    let app = cfg
        .apps
        .iter()
        .find(|a| a.id == app_id)
        .ok_or_else(|| format!("未找到应用：{app_id}"))?;
    create_cli_shim(app, &cfg.global_proxy)
}

#[tauri::command]
pub fn get_system_proxy() -> SystemProxyInfo {
    read_system_proxy()
}

#[tauri::command]
pub async fn detect_local_proxies(
    state: State<'_, AppState>,
) -> Result<Vec<DetectedProxyPort>, String> {
    let current_port = {
        let guard = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
        guard.ready()?.global_proxy.port
    };
    Ok(probe_local_proxy_ports(Some(current_port)).await)
}

#[tauri::command]
pub async fn check_clash_status(state: State<'_, AppState>) -> Result<ClashStatus, String> {
    let clash_cfg = {
        let guard = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
        guard.ready()?.clash.clone()
    };
    Ok(fetch_clash_status(&clash_cfg).await)
}

#[tauri::command]
pub async fn run_diagnostics(
    state: State<'_, AppState>,
    app_id: Option<String>,
) -> Result<DiagnosticReport, String> {
    let cfg_snapshot = {
        let guard = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
        guard.ready()?.clone()
    };
    Ok(run_full_diagnostics(&cfg_snapshot, app_id).await)
}

#[tauri::command]
pub fn analyze_log_text(
    state: State<'_, AppState>,
    log_text: String,
) -> Result<LogAnalysisResult, String> {
    let guard = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
    Ok(analyze_error_log(&log_text, guard.ready()?))
}

#[tauri::command]
pub fn export_config_string(
    state: State<'_, AppState>,
    sanitize: bool,
) -> Result<String, String> {
    let guard = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
    export_config_json(guard.ready()?, sanitize)
}

#[tauri::command]
pub fn import_config_string(
    state: State<'_, AppState>,
    json_content: String,
) -> Result<ProxyHubConfig, String> {
    let mut guard = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
    guard.ready()?;
    let parsed = import_config_json(&json_content)?;
    guard.commit(parsed)
}

#[tauri::command]
pub fn save_text_file(
    state: State<'_, AppState>,
    path: String,
    content: String,
) -> Result<(), String> {
    // While blocked, even an export chosen via the old renderer can target the
    // damaged config path. Keep this generic write disabled until recovery.
    let guard = state.config.lock().map_err(|_| "配置锁异常".to_string())?;
    guard.ready()?;
    fs::write(&path, content).map_err(|e| format!("写入文件失败: {e}"))
}

#[tauri::command]
pub fn read_text_file(path: String) -> Result<String, String> {
    fs::read_to_string(&path).map_err(|e| format!("读取文件失败: {e}"))
}
