use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use uuid::Uuid;
use url::Url;

use crate::adapters::default_builtin_apps;

pub const CURRENT_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProxyProtocol {
    Http,
    Https,
    Socks5,
}

impl ProxyProtocol {
    pub fn scheme(&self) -> &'static str {
        match self {
            ProxyProtocol::Http => "http",
            ProxyProtocol::Https => "https",
            ProxyProtocol::Socks5 => "socks5",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProxyMode {
    LocalProxy,
    Custom,
    System,
    Direct,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AppKind {
    Gui,
    Cli,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalProxyConfig {
    pub protocol: ProxyProtocol,
    pub host: String,
    pub port: u16,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    pub no_proxy: Vec<String>,
}

impl Default for GlobalProxyConfig {
    fn default() -> Self {
        Self {
            protocol: ProxyProtocol::Http,
            host: "127.0.0.1".to_string(),
            port: 7897,
            username: String::new(),
            password: String::new(),
            no_proxy: vec![
                "localhost".to_string(),
                "127.0.0.1".to_string(),
                "::1".to_string(),
            ],
        }
    }
}

impl GlobalProxyConfig {
    pub fn to_proxy_url(&self) -> String {
        build_proxy_url(
            &self.protocol,
            &self.host,
            self.port,
            &self.username,
            &self.password,
        )
    }

    pub fn display_endpoint(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomProxyConfig {
    pub protocol: ProxyProtocol,
    pub host: String,
    pub port: u16,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub no_proxy: Vec<String>,
}

impl Default for CustomProxyConfig {
    fn default() -> Self {
        Self {
            protocol: ProxyProtocol::Http,
            host: "127.0.0.1".to_string(),
            port: 7897,
            username: String::new(),
            password: String::new(),
            no_proxy: vec![
                "localhost".to_string(),
                "127.0.0.1".to_string(),
                "::1".to_string(),
            ],
        }
    }
}

impl CustomProxyConfig {
    pub fn to_proxy_url(&self) -> String {
        build_proxy_url(
            &self.protocol,
            &self.host,
            self.port,
            &self.username,
            &self.password,
        )
    }

    pub fn display_endpoint(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClashConfig {
    pub enabled: bool,
    pub controller_url: String,
    #[serde(default)]
    pub secret: String,
}

impl Default for ClashConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            controller_url: "http://127.0.0.1:9090".to_string(),
            secret: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppProfile {
    pub id: String,
    pub name: String,
    pub kind: AppKind,
    pub icon_text: String,
    pub accent_color: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub executable_path: String,
    #[serde(default)]
    pub cli_command: String,
    pub proxy_mode: ProxyMode,
    #[serde(default)]
    pub custom_proxy: Option<CustomProxyConfig>,
    #[serde(default)]
    pub extra_args: Vec<String>,
    #[serde(default)]
    pub extra_env: BTreeMap<String, String>,
    #[serde(default)]
    pub process_names: Vec<String>,
    #[serde(default)]
    pub single_instance_warning: bool,
    #[serde(default)]
    pub pass_chromium_proxy_flag: bool,
    #[serde(default)]
    pub builtin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiPreferences {
    #[serde(default = "default_true")]
    pub minimize_to_tray: bool,
    #[serde(default = "default_true")]
    pub warn_on_stale_process: bool,
}

fn default_true() -> bool {
    true
}

impl Default for UiPreferences {
    fn default() -> Self {
        Self {
            minimize_to_tray: true,
            warn_on_stale_process: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyHubConfig {
    pub schema_version: u32,
    pub global_proxy: GlobalProxyConfig,
    pub clash: ClashConfig,
    #[serde(default)]
    pub preferences: UiPreferences,
    pub apps: Vec<AppProfile>,
}

impl Default for ProxyHubConfig {
    fn default() -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            global_proxy: GlobalProxyConfig::default(),
            clash: ClashConfig::default(),
            preferences: UiPreferences::default(),
            apps: default_builtin_apps(),
        }
    }
}

pub fn build_proxy_url(
    protocol: &ProxyProtocol,
    host: &str,
    port: u16,
    username: &str,
    password: &str,
) -> String {
    let trimmed_host = host.trim();
    if username.trim().is_empty() {
        format!("{}://{}:{}", protocol.scheme(), trimmed_host, port)
    } else {
        let mut base = Url::parse(&format!("{}://{}:{}", protocol.scheme(), trimmed_host, port))
            .unwrap_or_else(|_| Url::parse("http://127.0.0.1:7897").unwrap());
        let _ = base.set_username(username.trim());
        if !password.is_empty() {
            let _ = base.set_password(Some(password));
        }
        base.to_string().trim_end_matches('/').to_string()
    }
}

pub fn config_dir() -> Result<PathBuf, String> {
    if let Some(proj) = ProjectDirs::from("com", "ProxyHub", "ProxyHub") {
        let dir = proj.config_dir().to_path_buf();
        fs::create_dir_all(&dir).map_err(|e| format!("无法创建配置目录: {e}"))?;
        return Ok(dir);
    }
    let fallback = std::env::current_dir()
        .map_err(|e| format!("无法获取当前目录: {e}"))?
        .join(".proxyhub");
    fs::create_dir_all(&fallback).map_err(|e| format!("无法创建配置目录: {e}"))?;
    Ok(fallback)
}

pub fn config_file_path() -> Result<PathBuf, String> {
    Ok(config_dir()?.join("config.json"))
}

pub fn load_config() -> Result<ProxyHubConfig, String> {
    let path = config_file_path()?;
    if !path.exists() {
        let default_cfg = ProxyHubConfig::default();
        save_config(&default_cfg)?;
        return Ok(default_cfg);
    }
    let raw = fs::read_to_string(&path).map_err(|e| format!("读取配置失败: {e}"))?;
    let mut cfg: ProxyHubConfig =
        serde_json::from_str(&raw).map_err(|e| format!("解析配置文件失败: {e}"))?;
    if cfg.schema_version == 0 {
        cfg.schema_version = CURRENT_SCHEMA_VERSION;
    }
    Ok(cfg)
}

pub fn save_config(cfg: &ProxyHubConfig) -> Result<(), String> {
    save_config_at(&config_file_path()?, cfg)
}

fn save_config_at(path: &Path, cfg: &ProxyHubConfig) -> Result<(), String> {
    let content =
        serde_json::to_vec_pretty(cfg).map_err(|e| format!("序列化配置失败: {e}"))?;
    let temp_path = path.with_file_name(format!(".config-{}.tmp", Uuid::new_v4()));
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&temp_path)
        .map_err(|e| format!("保存配置失败: {e}"))?;
    let result = file.write_all(&content).and_then(|_| file.sync_all());
    // Close the staging file before replacing the old file on Windows.
    drop(file);
    let result = result.and_then(|_| fs::rename(&temp_path, path));
    if let Err(error) = result {
        let _ = fs::remove_file(&temp_path);
        return Err(format!("保存配置失败: {error}"));
    }
    Ok(())
}

pub(crate) fn commit_config(
    current: &mut ProxyHubConfig,
    next: ProxyHubConfig,
    persist: impl FnOnce(&ProxyHubConfig) -> Result<(), String>,
) -> Result<ProxyHubConfig, String> {
    persist(&next)?;
    *current = next;
    Ok(current.clone())
}

pub fn sanitize_config_for_export(cfg: &ProxyHubConfig) -> ProxyHubConfig {
    let mut cloned = cfg.clone();
    if !cloned.global_proxy.password.is_empty() {
        cloned.global_proxy.password = "***REDACTED***".to_string();
    }
    if !cloned.clash.secret.is_empty() {
        cloned.clash.secret = "***REDACTED***".to_string();
    }
    for app in &mut cloned.apps {
        if let Some(custom) = &mut app.custom_proxy {
            if !custom.password.is_empty() {
                custom.password = "***REDACTED***".to_string();
            }
        }
    }
    cloned
}

pub fn export_config_json(cfg: &ProxyHubConfig, sanitize: bool) -> Result<String, String> {
    let redacted;
    let target = if sanitize {
        redacted = sanitize_config_for_export(cfg);
        &redacted
    } else {
        cfg
    };
    serde_json::to_string_pretty(target).map_err(|e| format!("导出配置失败: {e}"))
}

pub fn import_config_json(raw: &str) -> Result<ProxyHubConfig, String> {
    let mut cfg: ProxyHubConfig =
        serde_json::from_str(raw).map_err(|e| format!("JSON 格式无效: {e}"))?;
    if cfg.schema_version > CURRENT_SCHEMA_VERSION {
        return Err(format!("不支持的配置版本: {}", cfg.schema_version));
    }
    let mut ids = std::collections::HashSet::with_capacity(cfg.apps.len());
    for app in &cfg.apps {
        if app.id.trim().is_empty() {
            return Err("导入配置中的应用 ID 不能为空".to_string());
        }
        if !ids.insert(app.id.as_str()) {
            return Err(format!("导入配置包含重复的应用 ID: {}", app.id));
        }
    }
    if cfg.global_proxy.host.trim().is_empty() {
        return Err("globalProxy.host 不能为空".to_string());
    }
    if cfg.global_proxy.port == 0 {
        return Err("globalProxy.port 必须大于 0".to_string());
    }
    if cfg.schema_version == 0 {
        cfg.schema_version = CURRENT_SCHEMA_VERSION;
    }
    Ok(cfg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_save_keeps_the_live_config() {
        let mut current = ProxyHubConfig::default();
        let original_port = current.global_proxy.port;
        let mut candidate = current.clone();
        candidate.global_proxy.port = 8888;
        let result = commit_config(&mut current, candidate.clone(), |_| Err("read only".into()));
        assert!(result.is_err());
        assert_eq!(current.global_proxy.port, original_port);
        let saved = commit_config(&mut current, candidate, |_| Ok(())).unwrap();
        assert_eq!(saved.global_proxy.port, 8888);
        assert_eq!(current.global_proxy.port, 8888);
    }

    #[test]
    fn config_file_replacement_and_staging_cleanup() {
        let dir = std::env::temp_dir().join(format!("proxyhub-{}", Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("config.json");
        let mut cfg = ProxyHubConfig::default();
        save_config_at(&path, &cfg).unwrap();
        cfg.global_proxy.port = 8888;
        save_config_at(&path, &cfg).unwrap();
        let saved = import_config_json(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved.global_proxy.port, 8888);
        let blocked = dir.join("blocked");
        fs::create_dir(&blocked).unwrap();
        assert!(save_config_at(&blocked, &cfg).is_err());
        assert!(blocked.is_dir());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn test_proxy_url_formatting() {
        assert_eq!(
            build_proxy_url(&ProxyProtocol::Http, "127.0.0.1", 7897, "", ""),
            "http://127.0.0.1:7897"
        );
        assert_eq!(
            build_proxy_url(&ProxyProtocol::Socks5, "127.0.0.1", 10808, "user", "pass"),
            "socks5://user:pass@127.0.0.1:10808"
        );
    }

    #[test]
    fn test_sanitize_export() {
        let mut cfg = ProxyHubConfig::default();
        cfg.global_proxy.password = "secret-pass".to_string();
        cfg.clash.secret = "clash-token".to_string();
        let sanitized = sanitize_config_for_export(&cfg);
        assert_eq!(sanitized.global_proxy.password, "***REDACTED***");
        assert_eq!(sanitized.clash.secret, "***REDACTED***");
    }

    #[test]
    fn import_rejects_future_schema_and_ambiguous_app_ids() {
        let mut cfg = ProxyHubConfig::default();
        cfg.schema_version = CURRENT_SCHEMA_VERSION + 1;
        let raw = export_config_json(&cfg, false).unwrap();
        assert!(import_config_json(&raw).unwrap_err().contains("配置版本"));

        cfg.schema_version = 0;
        let raw = export_config_json(&cfg, false).unwrap();
        assert_eq!(
            import_config_json(&raw).unwrap().schema_version,
            CURRENT_SCHEMA_VERSION
        );
        cfg.apps.push(cfg.apps[0].clone());
        let raw = export_config_json(&cfg, false).unwrap();
        assert!(import_config_json(&raw).unwrap_err().contains("重复"));
        cfg.apps[0].id = " ".into();
        let raw = export_config_json(&cfg, false).unwrap();
        assert!(import_config_json(&raw).unwrap_err().contains("不能为空"));
    }

    #[test]
    fn test_import_validation() {
        let cfg = ProxyHubConfig::default();
        let raw = export_config_json(&cfg, true).unwrap();
        let parsed = import_config_json(&raw).unwrap();
        assert_eq!(parsed.apps.len(), cfg.apps.len());
        assert_eq!(parsed.global_proxy.port, 7897);
    }
}
