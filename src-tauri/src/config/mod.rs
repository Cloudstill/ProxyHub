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

struct LoadedConfig {
    path: PathBuf,
    config: ProxyHubConfig,
    // Bytes actually read (not reserialized, including migrated or hand-formatted JSON).
    revision: Option<Vec<u8>>,
}

const CONFIG_CONFLICT: &str = "CONFIG_REVISION_CONFLICT: 磁盘配置已更改，本次未保存。请重新读取配置，或重启 ProxyHub。";

pub(crate) struct ConfigSession {
    loaded: Result<LoadedConfig, String>,
}

impl ConfigSession {
    pub(crate) fn start() -> Self {
        Self {
            loaded: load_config(),
        }
    }

    pub(crate) fn ready(&self) -> Result<&ProxyHubConfig, String> {
        self.loaded
            .as_ref()
            .map(|loaded| &loaded.config)
            .map_err(Clone::clone)
    }

    // Only the explicit config read may retry recovery. Older renderers that
    // continue to send writes must not implicitly replace an unreadable file.
    pub(crate) fn read_or_retry(&mut self) -> Result<ProxyHubConfig, String> {
        self.read_or_retry_with(false, load_config)
    }

    pub(crate) fn reload_after_conflict(&mut self) -> Result<ProxyHubConfig, String> {
        self.read_or_retry_with(true, load_config)
    }

    fn read_or_retry_with(
        &mut self,
        allow_conflict_reload: bool,
        load: impl FnOnce() -> Result<LoadedConfig, String>,
    ) -> Result<ProxyHubConfig, String> {
        if let Err(err) = &self.loaded {
            if err == CONFIG_CONFLICT {
                if !allow_conflict_reload {
                    return Err(err.clone());
                }
                // Leave the explicit-reload gate in place if the new file cannot be read.
                self.loaded = Ok(load()?);
            } else {
                self.loaded = load();
            }
        }
        self.ready().cloned()
    }

    pub(crate) fn commit(&mut self, next: ProxyHubConfig) -> Result<ProxyHubConfig, String> {
        let loaded = self.loaded.as_mut().map_err(|err| err.clone())?;
        match save_config_at(&loaded.path, &next, loaded.revision.as_deref())? {
            PublishConfig::Written(bytes) => {
                loaded.revision = Some(bytes);
                loaded.config = next;
                Ok(loaded.config.clone())
            }
            PublishConfig::Conflict => {
                self.loaded = Err(CONFIG_CONFLICT.to_string());
                Err(CONFIG_CONFLICT.to_string())
            }
        }
    }
}

fn load_config() -> Result<LoadedConfig, String> {
    load_config_at(config_file_path()?)
}

fn load_config_at(path: PathBuf) -> Result<LoadedConfig, String> {
    // A dangling link still occupies the path. Do not mistake it (or access
    // denied, a directory, I/O errors, etc.) for a new installation.
    match fs::read_to_string(&path) {
        Ok(raw) => Ok(LoadedConfig {
            path,
            config: decode_config(&raw)?,
            revision: Some(raw.into_bytes()),
        }),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            match fs::symlink_metadata(&path) {
                Err(missing) if missing.kind() == std::io::ErrorKind::NotFound => Ok(LoadedConfig {
                    path,
                    config: ProxyHubConfig::default(),
                    revision: None,
                }),
                _ => Err(format!("配置文件无法读取，原文件未修改: {err}")),
            }
        }
        Err(err) => Err(format!("配置文件无法读取，原文件未修改: {err}")),
    }
}

#[derive(Debug, PartialEq, Eq)]
enum PublishConfig {
    Written(Vec<u8>),
    Conflict,
}

// Lock a stable sidecar, never the target inode (which is replaced during publication).
// The sidecar contains no settings and must not be removed as cleanup: two open inodes
// under the same name would let concurrent writers enter the critical section.
fn lock_writer(path: &Path) -> Result<fs::File, String> {
    let mut options = fs::OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let lock = options.open(path.with_extension("json.lock"))
        .map_err(|err| format!("无法打开配置写入锁: {err}"))?;
    lock.try_lock().map_err(|err| match err {
        fs::TryLockError::WouldBlock => "另一项配置保存正在进行，请稍后重试。".to_string(),
        fs::TryLockError::Error(err) => format!("无法锁定配置文件: {err}"),
    })?;
    Ok(lock)
}

fn save_config_at(path: &Path, cfg: &ProxyHubConfig, expected: Option<&[u8]>) -> Result<PublishConfig, String> {
    let content = serde_json::to_vec_pretty(cfg).map_err(|e| format!("序列化配置失败: {e}"))?;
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
    // Close the staging file before publishing on Windows.
    drop(file);
    let publication = result
        .map_err(|e| format!("保存配置失败: {e}"))
        .and_then(|_| {
            let _lock = lock_writer(path)?;
            if let Some(previous_bytes) = expected {
                // Check and publish under the same OS lock across all cooperating writers.
                // Non-cooperating editors can still race after this check.
                match fs::read(path) {
                    Ok(current) if current == previous_bytes => {}
                    Ok(_) => return Ok(PublishConfig::Conflict),
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                        return Ok(PublishConfig::Conflict);
                    }
                    Err(err) => return Err(format!("无法验证磁盘配置，本次未保存: {err}")),
                }
                fs::rename(&temp_path, path)
                    .map(|()| PublishConfig::Written(content))
                    .map_err(|e| format!("保存配置失败: {e}"))
            } else {
                // Publish a complete file without replacing an externally
                // restored config or a concurrent first save.
                match fs::hard_link(&temp_path, path) {
                    Ok(()) => Ok(PublishConfig::Written(content)),
                    Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                        Ok(PublishConfig::Conflict)
                    }
                    Err(err) => Err(format!(
                        "无法安全创建配置文件，请检查配置目录权限与文件系统的硬链接支持: {err}"
                    )),
                }
            }
        });
    let _ = fs::remove_file(&temp_path);
    publication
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
    decode_config(raw)
}

fn decode_config(raw: &str) -> Result<ProxyHubConfig, String> {
    // Read the version independently so future schemas get an explicit version
    // error even if they move or redefine fields used by the current release.
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Version {
        schema_version: u32,
    }
    fn location(e: serde_json::Error) -> String {
        // Serde's detailed error can contain literal field values, including credentials.
        format!("JSON 格式或字段无效（第 {} 行，第 {} 列）", e.line(), e.column())
    }
    let version: Version = serde_json::from_str(raw).map_err(location)?;
    if version.schema_version > CURRENT_SCHEMA_VERSION {
        return Err(format!("不支持的配置版本: {}", version.schema_version));
    }

    let mut cfg: ProxyHubConfig = serde_json::from_str(raw).map_err(location)?;
    let mut ids = std::collections::HashSet::with_capacity(cfg.apps.len());
    for app in &cfg.apps {
        if app.id.trim().is_empty() {
            return Err("配置中的应用 ID 不能为空".to_string());
        }
        if !ids.insert(app.id.as_str()) {
            return Err("配置中存在重复的应用 ID".to_string());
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

    struct TestDir(PathBuf);

    impl TestDir {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!("proxyhub-{}", Uuid::new_v4()));
            fs::create_dir(&dir).unwrap();
            Self(dir)
        }

        fn config_path(&self) -> PathBuf {
            self.0.join("config.json")
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn session_at(path: &Path) -> ConfigSession {
        ConfigSession {
            loaded: load_config_at(path.to_path_buf()),
        }
    }

    #[test]
    fn failed_save_keeps_the_live_config() {
        let dir = TestDir::new();
        let path = dir.config_path();
        let mut session = session_at(&path);
        let original_port = session.ready().unwrap().global_proxy.port;
        let mut candidate = session.ready().unwrap().clone();
        candidate.global_proxy.port = 8888;
        assert!(!path.exists()); // missing first run didn't need to create the file
        fs::remove_dir(&dir.0).unwrap();
        assert!(session.commit(candidate.clone()).is_err());
        assert_eq!(session.ready().unwrap().global_proxy.port, original_port);

        fs::create_dir(&dir.0).unwrap();
        assert_eq!(session.commit(candidate).unwrap().global_proxy.port, 8888);
        assert_eq!(session.ready().unwrap().global_proxy.port, 8888);
        assert_eq!(session_at(&path).ready().unwrap().global_proxy.port, 8888);
    }

    #[test]
    fn config_file_replacement_and_staging_cleanup() {
        let dir = TestDir::new();
        let path = dir.config_path();
        let mut session = session_at(&path);
        let cfg = session.ready().unwrap().clone();
        session.commit(cfg).unwrap();

        let mut next = session.ready().unwrap().clone();
        next.global_proxy.port = 8888;
        session.commit(next.clone()).unwrap();
        assert_eq!(session_at(&path).ready().unwrap().global_proxy.port, 8888);

        let blocked = dir.0.join("blocked");
        fs::create_dir(&blocked).unwrap();
        assert!(save_config_at(&blocked, &next, Some(b"old")).is_err());
        assert!(blocked.is_dir());
        assert!(!fs::read_dir(&dir.0).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(".tmp")));
    }

    #[test]
    fn damaged_or_unsupported_config_is_blocked_without_touching_existing_bytes() {
        let dir = TestDir::new();
        let path = dir.config_path();
        let mut invalid_value = serde_json::to_value(ProxyHubConfig::default()).unwrap();
        invalid_value["globalProxy"]["protocol"] = serde_json::json!("DO_NOT_REPORT");
        let invalid_value = serde_json::to_vec(&invalid_value).unwrap();
        for (raw, reason) in [
            (b"{".as_slice(), "JSON"),
            (&[0xfb, 0xff], "无法读取"),
            (br#"{"schemaVersion": 50, "differentFields": true}"#, "配置版本"),
            (&invalid_value, "JSON"),
        ] {
            fs::write(&path, raw).unwrap();
            let mut session = session_at(&path);
            let err = session.ready().unwrap_err();
            assert!(err.contains(reason));
            assert!(!err.contains("DO_NOT_REPORT"));
            assert_eq!(session.commit(ProxyHubConfig::default()).unwrap_err(), err);

            assert_eq!(
                session
                    .read_or_retry_with(true, || load_config_at(path.clone()))
                    .unwrap_err(),
                err
            );
            assert_eq!(fs::read(&path).unwrap(), raw);
            assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
        }
    }

    #[test]
    fn recovery_after_file_is_restored_or_moved_aside() {
        let dir = TestDir::new();
        let path = dir.config_path();
        fs::write(&path, b"damaged").unwrap();
        let mut session = session_at(&path);
        assert!(session.ready().is_err());

        let mut restored = ProxyHubConfig::default();
        restored.schema_version = 0;
        restored.global_proxy.port = 8101;
        let original = serde_json::to_vec(&restored).unwrap();
        fs::write(&path, &original).unwrap();

        assert!(session.commit(ProxyHubConfig::default()).is_err());
        let live = session
            .read_or_retry_with(true, || load_config_at(path.clone()))
            .unwrap();
        assert_eq!(live.global_proxy.port, 8101);
        assert_eq!(live.schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(fs::read(&path).unwrap(), original); // migration only in memory

        fs::write(&path, b"damaged again").unwrap();
        let mut session = session_at(&path);
        let backup = dir.0.join("retained-manually.json");
        fs::rename(&path, &backup).unwrap();
        let live = session
            .read_or_retry_with(true, || load_config_at(path.clone()))
            .unwrap();
        assert_eq!(live.global_proxy.port, 7897);
        assert!(!path.exists());
        session.commit(live).unwrap();
        assert!(path.exists());
        assert_eq!(fs::read(backup).unwrap(), b"damaged again");
    }

    #[test]
    fn first_save_never_overwrites_a_config_that_appeared_after_startup() {
        let dir = TestDir::new();
        let path = dir.config_path();
        let mut session = session_at(&path);
        assert!(session.ready().is_ok());
        assert!(!path.exists());

        let mut restored = ProxyHubConfig::default();
        restored.global_proxy.port = 8101;
        let original = serde_json::to_vec(&restored).unwrap();
        fs::write(&path, &original).unwrap();
        assert!(session.commit(ProxyHubConfig::default()).is_err());
        assert!(session.ready().is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 2); // retained config + stable lock
        assert_eq!(
            session
                .read_or_retry_with(true, || load_config_at(path.clone()))
                .unwrap()
                .global_proxy.port,
            8101
        );
    }

    #[test]
    fn stale_settings_save_is_blocked_until_explicit_reload() {
        let dir = TestDir::new();
        let path = dir.config_path();
        let mut a = session_at(&path);
        a.commit(ProxyHubConfig::default()).unwrap();
        let mut b = session_at(&path);
        let mut first = a.ready().unwrap().clone();
        first.global_proxy.port = 8102;
        a.commit(first).unwrap();
        let first_bytes = fs::read(&path).unwrap();

        let mut other = b.ready().unwrap().clone();
        other.preferences.minimize_to_tray = false;
        assert_eq!(b.commit(other).unwrap_err(), CONFIG_CONFLICT);
        assert_eq!(fs::read(&path).unwrap(), first_bytes);
        assert!(b.ready().is_err());
        assert_eq!(b.read_or_retry_with(false, || panic!("implicit reload")).unwrap_err(), CONFIG_CONFLICT);
        let mut current = b.read_or_retry_with(true, || load_config_at(path.clone())).unwrap();
        assert_eq!(current.global_proxy.port, 8102);
        assert!(current.preferences.minimize_to_tray);
        current.preferences.minimize_to_tray = false;
        b.commit(current).unwrap();
        let fresh = session_at(&path);
        let live = fresh.ready().unwrap();
        assert_eq!(live.global_proxy.port, 8102);
        assert!(!live.preferences.minimize_to_tray);
    }

    #[test]
    fn formatting_edits_and_deleted_files_are_not_silently_replaced() {
        let dir = TestDir::new();
        let path = dir.config_path();
        let mut writer = session_at(&path);
        writer.commit(ProxyHubConfig::default()).unwrap();
        let mut changed = fs::read(&path).unwrap();
        changed.push(b'\n');
        fs::write(&path, &changed).unwrap();
        assert_eq!(writer.commit(ProxyHubConfig::default()).unwrap_err(), CONFIG_CONFLICT);
        assert_eq!(fs::read(&path).unwrap(), changed);
        let mut writer = session_at(&path);
        fs::remove_file(&path).unwrap();
        assert_eq!(writer.commit(ProxyHubConfig::default()).unwrap_err(), CONFIG_CONFLICT);
        assert!(!path.exists());
    }

    #[test]
    fn another_process_holding_the_lock_blocks_publication_without_stale_lock_cleanup() {
        const CHILD_PATH: &str = "PROXYHUB_TEST_CHILD_LOCK_PATH";
        if let Some(path) = std::env::var_os(CHILD_PATH) {
            let path = PathBuf::from(path);
            let mut session = session_at(&path);
            let mut other = session.ready().unwrap().clone();
            other.global_proxy.port = 8102;
            let err = session.commit(other).unwrap_err();
            assert!(err.contains("请稍后重试"), "{err}");
            assert!(session.ready().is_ok()); // a busy lock isn't a stale revision
            return;
        }
        let dir = TestDir::new();
        let path = dir.config_path();
        let mut a = session_at(&path);
        a.commit(ProxyHubConfig::default()).unwrap();
        let bytes = fs::read(&path).unwrap();
        let lock = lock_writer(&path).unwrap();
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", std::thread::current().name().unwrap(), "--nocapture"])
            .env(CHILD_PATH, &path)
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
        assert_eq!(fs::read(&path).unwrap(), bytes);
        drop(lock);
        let mut other = a.ready().unwrap().clone();
        other.global_proxy.port = 8102;
        assert_eq!(a.commit(other).unwrap().global_proxy.port, 8102);
    }

    #[test]
    fn existing_directory_is_not_treated_as_missing_config() {
        let dir = TestDir::new();
        let path = dir.config_path();
        fs::create_dir(&path).unwrap();
        let mut session = session_at(&path);
        assert!(session.ready().unwrap_err().contains("无法读取"));
        assert!(session.commit(ProxyHubConfig::default()).is_err());
        assert!(path.is_dir());
    }

    #[cfg(unix)]
    #[test]
    fn dangling_link_is_not_treated_as_missing_config() {
        let dir = TestDir::new();
        let path = dir.config_path();
        let missing_target = dir.0.join("missing.json");
        std::os::unix::fs::symlink(&missing_target, &path).unwrap();
        let mut session = session_at(&path);
        assert!(session.ready().unwrap_err().contains("无法读取"));
        assert!(session.commit(ProxyHubConfig::default()).is_err());
        assert_eq!(fs::read_link(&path).unwrap(), missing_target);
        assert!(!missing_target.exists());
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
