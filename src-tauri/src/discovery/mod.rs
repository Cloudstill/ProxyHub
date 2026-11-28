use serde::{Deserialize, Serialize};
use std::env;
use std::path::{Path, PathBuf};

use crate::adapters::{builtin_discovery_hints, DiscoveryHint};
use crate::config::{AppKind, AppProfile};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredAppResult {
    pub app_id: String,
    pub detected_path: Option<String>,
    pub source: String,
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemProxyInfo {
    pub enabled: bool,
    pub server: Option<String>,
    pub bypass: Option<String>,
}

pub fn discover_apps(apps: &[AppProfile]) -> Vec<DiscoveredAppResult> {
    let hints = builtin_discovery_hints();
    apps.iter()
        .map(|app| {
            // If user already configured an existing path, verify it first
            if !app.executable_path.trim().is_empty() && Path::new(&app.executable_path).exists() {
                return DiscoveredAppResult {
                    app_id: app.id.clone(),
                    detected_path: Some(app.executable_path.clone()),
                    source: "已配置路径".to_string(),
                    installed: true,
                };
            }

            if let Some(hint) = hints.iter().find(|h| h.app_id == app.id) {
                if let Some((path, src)) = probe_with_hint(app, hint) {
                    return DiscoveredAppResult {
                        app_id: app.id.clone(),
                        detected_path: Some(path),
                        source: src,
                        installed: true,
                    };
                }
            } else if app.kind == AppKind::Cli && !app.cli_command.trim().is_empty() {
                if let Ok(found) = which::which(app.cli_command.trim()) {
                    return DiscoveredAppResult {
                        app_id: app.id.clone(),
                        detected_path: Some(found.to_string_lossy().to_string()),
                        source: "PATH 环境变量".to_string(),
                        installed: true,
                    };
                }
            }

            DiscoveredAppResult {
                app_id: app.id.clone(),
                detected_path: None,
                source: "未检测到".to_string(),
                installed: false,
            }
        })
        .collect()
}

fn probe_with_hint(app: &AppProfile, hint: &DiscoveryHint) -> Option<(String, String)> {
    // 1. For CLI apps, check PATH first
    if app.kind == AppKind::Cli {
        for cmd in hint.cli_candidates {
            if let Ok(path) = which::which(cmd) {
                return Some((path.to_string_lossy().to_string(), "PATH 环境变量".to_string()));
            }
        }
    }

    // 2. Check common LocalAppData paths
    if let Ok(local_app_data) = env::var("LOCALAPPDATA") {
        for rel in hint.relative_paths_local_appdata {
            let candidate = PathBuf::from(&local_app_data).join(rel);
            if candidate.exists() {
                return Some((
                    candidate.to_string_lossy().to_string(),
                    "LocalAppData 目录".to_string(),
                ));
            }
        }
    }

    // 3. Check ProgramFiles paths
    for env_key in ["PROGRAMFILES", "PROGRAMFILES(X86)"] {
        if let Ok(pf) = env::var(env_key) {
            for rel in hint.relative_paths_program_files {
                let candidate = PathBuf::from(&pf).join(rel);
                if candidate.exists() {
                    return Some((
                        candidate.to_string_lossy().to_string(),
                        "Program Files 目录".to_string(),
                    ));
                }
            }
        }
    }

    // 4. Windows Registry uninstall scan
    #[cfg(windows)]
    if let Some(reg_path) = scan_windows_registry_for_app(hint) {
        return Some((reg_path, "Windows 注册表".to_string()));
    }

    // 5. Fallback PATH check for GUI apps that also ship CLI entrypoints
    for cmd in hint.cli_candidates {
        if let Ok(path) = which::which(cmd) {
            return Some((path.to_string_lossy().to_string(), "PATH 环境变量".to_string()));
        }
    }

    None
}

#[cfg(windows)]
fn scan_windows_registry_for_app(hint: &DiscoveryHint) -> Option<String> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
    use winreg::RegKey;

    let roots = [
        (
            HKEY_CURRENT_USER,
            "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
        (
            HKEY_LOCAL_MACHINE,
            "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
        (
            HKEY_LOCAL_MACHINE,
            "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
    ];

    for (hive, subkey) in roots {
        let root = RegKey::predef(hive);
        let Ok(uninstall) = root.open_subkey_with_flags(subkey, KEY_READ) else {
            continue;
        };
        for name_res in uninstall.enum_keys() {
            let Ok(name) = name_res else { continue };
            let Ok(item) = uninstall.open_subkey_with_flags(&name, KEY_READ) else {
                continue;
            };
            let display_name: String = item.get_value("DisplayName").unwrap_or_default();
            if display_name.is_empty() {
                continue;
            }
            let matched = hint.display_keywords.iter().any(|kw| {
                display_name
                    .to_ascii_lowercase()
                    .contains(&kw.to_ascii_lowercase())
            });
            if !matched {
                continue;
            }

            // Try DisplayIcon first (often points straight to the .exe)
            if let Ok(display_icon) = item.get_value::<String, _>("DisplayIcon") {
                let cleaned = clean_registry_exe_path(&display_icon);
                if cleaned.to_ascii_lowercase().ends_with(".exe") && Path::new(&cleaned).exists() {
                    return Some(cleaned);
                }
            }

            // Fallback to InstallLocation + keyword.exe
            if let Ok(install_loc) = item.get_value::<String, _>("InstallLocation") {
                let base = PathBuf::from(install_loc.trim().trim_matches('"'));
                for kw in hint.display_keywords {
                    let candidate = base.join(format!("{kw}.exe"));
                    if candidate.exists() {
                        return Some(candidate.to_string_lossy().to_string());
                    }
                }
            }
        }
    }
    None
}

#[cfg(windows)]
fn clean_registry_exe_path(raw: &str) -> String {
    let trimmed = raw.trim();
    let without_index = trimmed.split(',').next().unwrap_or(trimmed).trim();
    without_index.trim_matches('"').to_string()
}

pub fn read_system_proxy() -> SystemProxyInfo {
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
        use winreg::RegKey;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) = hkcu.open_subkey_with_flags(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings",
            KEY_READ,
        ) {
            let enabled: u32 = key.get_value("ProxyEnable").unwrap_or(0);
            let server: Option<String> = key
                .get_value::<String, _>("ProxyServer")
                .ok()
                .filter(|s| !s.trim().is_empty());
            let bypass: Option<String> = key
                .get_value::<String, _>("ProxyOverride")
                .ok()
                .filter(|s| !s.trim().is_empty());
            return SystemProxyInfo {
                enabled: enabled != 0,
                server,
                bypass,
            };
        }
    }

    SystemProxyInfo {
        enabled: false,
        server: None,
        bypass: None,
    }
}
