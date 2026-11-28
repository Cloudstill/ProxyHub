use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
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
    let path = config_file_path()?;
    let content =
        serde_json::to_string_pretty(cfg).map_err(|e| format!("序列化配置失败: {e}"))?;
    fs::write(&path, content).map_err(|e| format!("保存配置失败: {e}"))?;
    Ok(())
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
    let target = if sanitize {
        sanitize_config_for_export(cfg)
    } else {
        cfg.clone()
    };
    serde_json::to_string_pretty(&target).map_err(|e| format!("导出配置失败: {e}"))
}

pub fn import_config_json(raw: &str) -> Result<ProxyHubConfig, String> {
    let mut cfg: ProxyHubConfig =
        serde_json::from_str(raw).map_err(|e| format!("JSON 格式无效: {e}"))?;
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
    fn test_import_validation() {
        let cfg = ProxyHubConfig::default();
        let raw = export_config_json(&cfg, true).unwrap();
        let parsed = import_config_json(&raw).unwrap();
        assert_eq!(parsed.apps.len(), cfg.apps.len());
        assert_eq!(parsed.global_proxy.port, 7897);
    }
}
