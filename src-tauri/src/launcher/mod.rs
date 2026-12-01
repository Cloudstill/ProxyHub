mod conflict;
pub use conflict::ExistingProcessAction;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use sysinfo::{Pid, ProcessRefreshKind, RefreshKind, Signal, System, UpdateKind};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use crate::config::{config_dir, AppKind, AppProfile, GlobalProxyConfig, ProxyMode};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const PROXY_ENV_KEYS: &[&str] = &[
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "ALL_PROXY",
    "http_proxy",
    "https_proxy",
    "all_proxy",
];

const NO_PROXY_ENV_KEYS: &[&str] = &["NO_PROXY", "no_proxy"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessInstance {
    pub pid: u32,
    pub name: String,
    pub exe_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppRuntimeStatus {
    pub app_id: String,
    pub running: bool,
    pub instances: Vec<ProcessInstance>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchPlan {
    pub effective_proxy: Option<String>,
    pub set_env: BTreeMap<String, String>,
    pub remove_env: Vec<String>,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchResult {
    pub status: String, // "launched" | "conflict" | "error"
    pub message: String,
    pub pid: Option<u32>,
    pub effective_proxy: Option<String>,
    pub running_instances: Vec<ProcessInstance>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactCreatedResult {
    pub file_path: String,
    pub helper_script_path: Option<String>,
    pub message: String,
}

pub fn build_launch_plan(app: &AppProfile, global: &GlobalProxyConfig) -> LaunchPlan {
    let mut set_env = BTreeMap::new();
    let mut remove_env = Vec::new();
    let mut args = app.extra_args.clone();
    let mut effective_proxy: Option<String> = None;

    match app.proxy_mode {
        ProxyMode::LocalProxy => {
            let url = global.to_proxy_url();
            for key in PROXY_ENV_KEYS {
                set_env.insert((*key).to_string(), url.clone());
            }
            let no_proxy = global.no_proxy.join(",");
            if !no_proxy.is_empty() {
                for key in NO_PROXY_ENV_KEYS {
                    set_env.insert((*key).to_string(), no_proxy.clone());
                }
            }
            if app.pass_chromium_proxy_flag && app.kind == AppKind::Gui {
                args.push(format!("--proxy-server={url}"));
            }
            effective_proxy = Some(url);
        }
        ProxyMode::Custom => {
            if let Some(custom) = &app.custom_proxy {
                let url = custom.to_proxy_url();
                for key in PROXY_ENV_KEYS {
                    set_env.insert((*key).to_string(), url.clone());
                }
                let no_proxy = if custom.no_proxy.is_empty() {
                    global.no_proxy.join(",")
                } else {
                    custom.no_proxy.join(",")
                };
                if !no_proxy.is_empty() {
                    for key in NO_PROXY_ENV_KEYS {
                        set_env.insert((*key).to_string(), no_proxy.clone());
                    }
                }
                if app.pass_chromium_proxy_flag && app.kind == AppKind::Gui {
                    args.push(format!("--proxy-server={url}"));
                }
                effective_proxy = Some(url);
            }
        }
        ProxyMode::System => {
            // Inherit OS / parent environment untouched
        }
        ProxyMode::Direct => {
            for key in PROXY_ENV_KEYS {
                remove_env.push((*key).to_string());
            }
            if app.pass_chromium_proxy_flag && app.kind == AppKind::Gui {
                args.push("--no-proxy-server".to_string());
            }
        }
    }

    for (k, v) in &app.extra_env {
        if !k.trim().is_empty() {
            set_env.insert(k.trim().to_string(), v.clone());
        }
    }

    LaunchPlan {
        effective_proxy,
        set_env,
        remove_env,
        args,
    }
}

fn process_snapshot() -> System {
    System::new_with_specifics(
        RefreshKind::new().with_processes(
            ProcessRefreshKind::new().with_exe(UpdateKind::OnlyIfNotSet),
        ),
    )
}

pub fn find_running_processes(app: &AppProfile) -> Vec<ProcessInstance> {
    let sys = process_snapshot();
    collect_matching_processes(&sys, app)
}

pub fn get_all_runtime_statuses(apps: &[AppProfile]) -> Vec<AppRuntimeStatus> {
    let sys = process_snapshot();

    apps.iter()
        .map(|app| {
            let instances = collect_matching_processes(&sys, app);
            AppRuntimeStatus {
                app_id: app.id.clone(),
                running: !instances.is_empty(),
                instances,
            }
        })
        .collect()
}

fn collect_matching_processes(sys: &System, app: &AppProfile) -> Vec<ProcessInstance> {
    let mut targets: Vec<String> = app
        .process_names
        .iter()
        .map(|n| n.to_ascii_lowercase())
        .collect();

    if !app.executable_path.trim().is_empty() {
        if let Some(fname) = Path::new(&app.executable_path).file_name() {
            let lowered = fname.to_string_lossy().to_ascii_lowercase();
            if !targets.contains(&lowered) {
                targets.push(lowered);
            }
        }
    }

    if targets.is_empty() {
        return Vec::new();
    }

    let mut matched = Vec::new();
    for (pid, proc_info) in sys.processes() {
        let pname = proc_info.name().to_string_lossy().to_ascii_lowercase();
        let exe_str = proc_info
            .exe()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();

        let is_match = targets.iter().any(|t| {
            pname == *t
                || pname.trim_end_matches(".exe") == t.trim_end_matches(".exe")
                || (!app.executable_path.is_empty()
                    && !exe_str.is_empty()
                    && exe_str.eq_ignore_ascii_case(&app.executable_path))
        });

        if is_match {
            matched.push(ProcessInstance {
                pid: pid.as_u32(),
                name: proc_info.name().to_string_lossy().to_string(),
                exe_path: exe_str,
            });
        }
    }
    matched
}

pub fn terminate_app_processes(app: &AppProfile) -> Result<usize, String> {
    let sys = process_snapshot();
    let running = collect_matching_processes(&sys, app);
    let mut terminated = 0;

    for inst in &running {
        if let Some(process) = sys.process(Pid::from_u32(inst.pid)) {
            if process.kill_with(Signal::Term).unwrap_or(false) || process.kill() {
                terminated += 1;
            }
        }
    }

    if terminated > 0 {
        std::thread::sleep(std::time::Duration::from_millis(600));
    }

    Ok(terminated)
}

pub fn launch_app(
    app: &AppProfile,
    global: &GlobalProxyConfig,
    existing: ExistingProcessAction,
) -> Result<LaunchResult, String> {
    let plan = build_launch_plan(app, global);

    if app.kind == AppKind::Gui {
        if app.executable_path.trim().is_empty() {
            return Ok(LaunchResult {
                status: "error".to_string(),
                message: format!("请先配置 {} 的可执行文件路径", app.name),
                pid: None,
                effective_proxy: plan.effective_proxy,
                running_instances: vec![],
            });
        }
        if !Path::new(&app.executable_path).exists() {
            return Ok(LaunchResult {
                status: "error".to_string(),
                message: format!("找不到可执行文件：{}", app.executable_path),
                pid: None,
                effective_proxy: plan.effective_proxy,
                running_instances: vec![],
            });
        }

        let running = find_running_processes(app);
        if !running.is_empty() {
            if existing == ExistingProcessAction::Restart {
                terminate_app_processes(app)?;
            } else if existing == ExistingProcessAction::Warn && app.single_instance_warning {
                return Ok(LaunchResult {
                    status: "conflict".to_string(),
                    message: format!(
                        "检测到 {} 已有 {} 个旧进程正在运行。单实例应用会复用旧进程，可能导致新代理环境变量不生效。",
                        app.name,
                        running.len()
                    ),
                    pid: None,
                    effective_proxy: plan.effective_proxy,
                    running_instances: running,
                });
            }
        }

        let mut cmd = Command::new(&app.executable_path);
        for key in &plan.remove_env {
            cmd.env_remove(key);
        }
        for (k, v) in &plan.set_env {
            cmd.env(k, v);
        }
        if !plan.args.is_empty() {
            cmd.args(&plan.args);
        }
        if let Some(parent) = Path::new(&app.executable_path).parent() {
            cmd.current_dir(parent);
        }

        let child = cmd
            .spawn()
            .map_err(|e| format!("启动 {} 失败: {e}", app.name))?;

        Ok(LaunchResult {
            status: "launched".to_string(),
            message: format!(
                "已启动 {}（代理：{}）",
                app.name,
                plan.effective_proxy
                    .as_deref()
                    .unwrap_or(match app.proxy_mode {
                        ProxyMode::System => "继承系统环境",
                        ProxyMode::Direct => "直连（已清理代理环境变量）",
                        _ => "未配置",
                    })
            ),
            pid: Some(child.id()),
            effective_proxy: plan.effective_proxy,
            running_instances: vec![],
        })
    } else {
        launch_cli_terminal(app, &plan)
    }
}

fn launch_cli_terminal(app: &AppProfile, plan: &LaunchPlan) -> Result<LaunchResult, String> {
    let target_cmd = if !app.executable_path.trim().is_empty() {
        app.executable_path.trim().to_string()
    } else if !app.cli_command.trim().is_empty() {
        app.cli_command.trim().to_string()
    } else {
        return Ok(LaunchResult {
            status: "error".to_string(),
            message: format!("请先配置 {} 的命令名或可执行路径", app.name),
            pid: None,
            effective_proxy: plan.effective_proxy.clone(),
            running_instances: vec![],
        });
    };

    #[cfg(windows)]
    {
        let proxy_label = plan
            .effective_proxy
            .as_deref()
            .unwrap_or(match app.proxy_mode {
                ProxyMode::System => "System Default",
                ProxyMode::Direct => "Direct (proxy env cleared)",
                _ => "None",
            });

        let mut ps_lines = vec![
            format!("$Host.UI.RawUI.WindowTitle = 'ProxyHub - {}'", app.name.replace('\'', "''")),
            format!(
                "Write-Host '[ProxyHub] {} | Proxy: {}' -ForegroundColor Cyan",
                app.name.replace('\'', "''"),
                proxy_label.replace('\'', "''")
            ),
        ];

        for key in &plan.remove_env {
            ps_lines.push(format!("Remove-Item Env:{} -ErrorAction SilentlyContinue", key));
        }
        for (k, v) in &plan.set_env {
            ps_lines.push(format!(
                "$env:{} = '{}'",
                k,
                v.replace('\'', "''")
            ));
        }

        let extra_args = if plan.args.is_empty() {
            String::new()
        } else {
            format!(
                " {}",
                plan.args
                    .iter()
                    .map(|a| format!("'{}'", a.replace('\'', "''")))
                    .collect::<Vec<_>>()
                    .join(" ")
            )
        };

        ps_lines.push(format!(
            "Write-Host 'Tip: Proxy environment variables are active in this terminal session.' -ForegroundColor DarkGray"
        ));
        ps_lines.push(format!(
            "Write-Host 'Ready command: {}{}' -ForegroundColor Green",
            target_cmd.replace('\'', "''"),
            extra_args.replace('\'', "''")
        ));

        let script_dir = config_dir()?.join("sessions");
        fs::create_dir_all(&script_dir).map_err(|e| format!("创建临时会话目录失败: {e}"))?;
        let script_path = script_dir.join(format!("{}_session.ps1", sanitize_filename(&app.id)));
        fs::write(&script_path, ps_lines.join("\r\n"))
            .map_err(|e| format!("写入终端初始化脚本失败: {e}"))?;

        let child = Command::new("cmd")
            .args([
                "/C",
                "start",
                "",
                "powershell.exe",
                "-NoExit",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                &script_path.to_string_lossy(),
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("打开终端失败: {e}"))?;

        Ok(LaunchResult {
            status: "launched".to_string(),
            message: format!("已为 {} 打开预配代理的 PowerShell 终端", app.name),
            pid: Some(child.id()),
            effective_proxy: plan.effective_proxy.clone(),
            running_instances: vec![],
        })
    }

    #[cfg(not(windows))]
    {
        let _ = target_cmd;
        Ok(LaunchResult {
            status: "error".to_string(),
            message: "当前版本 CLI 终端拉起仅支持 Windows".to_string(),
            pid: None,
            effective_proxy: plan.effective_proxy.clone(),
            running_instances: vec![],
        })
    }
}

pub fn create_desktop_shortcut(
    app: &AppProfile,
    global: &GlobalProxyConfig,
) -> Result<ArtifactCreatedResult, String> {
    if app.executable_path.trim().is_empty() && app.cli_command.trim().is_empty() {
        return Err(format!("请先配置 {} 的可执行路径或命令", app.name));
    }

    let plan = build_launch_plan(app, global);
    let launchers_dir = config_dir()?.join("launchers");
    fs::create_dir_all(&launchers_dir).map_err(|e| format!("无法创建启动脚本目录: {e}"))?;

    let safe_id = sanitize_filename(&app.id);
    let script_path = launchers_dir.join(format!("launch_{safe_id}.ps1"));

    let mut lines = vec![
        format!("# Generated by ProxyHub for {}", app.name),
        "$ErrorActionPreference = 'Stop'".to_string(),
    ];
    for key in &plan.remove_env {
        lines.push(format!(
            "Remove-Item Env:{} -ErrorAction SilentlyContinue",
            key
        ));
    }
    for (k, v) in &plan.set_env {
        lines.push(format!("$env:{} = '{}'", k, v.replace('\'', "''")));
    }

    let target = if !app.executable_path.trim().is_empty() {
        app.executable_path.trim()
    } else {
        app.cli_command.trim()
    };

    if app.kind == AppKind::Gui {
        if plan.args.is_empty() {
            lines.push(format!("Start-Process -FilePath '{}'", target.replace('\'', "''")));
        } else {
            let arg_list = plan
                .args
                .iter()
                .map(|a| format!("'{}'", a.replace('\'', "''")))
                .collect::<Vec<_>>()
                .join(", ");
            lines.push(format!(
                "Start-Process -FilePath '{}' -ArgumentList @({})",
                target.replace('\'', "''"),
                arg_list
            ));
        }
    } else {
        lines.push(format!(
            "& '{}' @args",
            target.replace('\'', "''")
        ));
    }

    fs::write(&script_path, lines.join("\r\n"))
        .map_err(|e| format!("写入启动脚本失败: {e}"))?;

    #[cfg(windows)]
    {
        let desktop_dir = resolve_desktop_dir()?;
        let shortcut_name = format!("{} (ProxyHub).lnk", sanitize_filename(&app.name));
        let shortcut_path = desktop_dir.join(shortcut_name);

        let icon_line = if !app.executable_path.trim().is_empty()
            && app.executable_path.to_ascii_lowercase().ends_with(".exe")
        {
            format!(
                "$s.IconLocation = '{},0'",
                app.executable_path.replace('\'', "''")
            )
        } else {
            String::new()
        };

        let window_style = if app.kind == AppKind::Gui { 7 } else { 1 };
        let ps_create = format!(
            "$ws = New-Object -ComObject WScript.Shell; \
             $s = $ws.CreateShortcut('{}'); \
             $s.TargetPath = 'powershell.exe'; \
             $s.Arguments = '-ExecutionPolicy Bypass -WindowStyle Hidden -File \"{}\"'; \
             $s.WindowStyle = {}; \
             $s.Description = 'Launch {} via ProxyHub'; \
             {} \
             $s.Save()",
            shortcut_path.to_string_lossy().replace('\'', "''"),
            script_path.to_string_lossy().replace('"', "`\""),
            window_style,
            app.name.replace('\'', "''"),
            icon_line
        );

        let output = Command::new("powershell.exe")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps_create])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("创建快捷方式失败: {e}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("创建桌面快捷方式失败: {stderr}"));
        }

        Ok(ArtifactCreatedResult {
            file_path: shortcut_path.to_string_lossy().to_string(),
            helper_script_path: Some(script_path.to_string_lossy().to_string()),
            message: format!("已在桌面创建「{} (ProxyHub)」快捷方式", app.name),
        })
    }

    #[cfg(not(windows))]
    {
        Ok(ArtifactCreatedResult {
            file_path: script_path.to_string_lossy().to_string(),
            helper_script_path: None,
            message: "已生成代理启动脚本".to_string(),
        })
    }
}

pub fn create_cli_shim(
    app: &AppProfile,
    global: &GlobalProxyConfig,
) -> Result<ArtifactCreatedResult, String> {
    let target = if !app.executable_path.trim().is_empty() {
        app.executable_path.trim().to_string()
    } else if !app.cli_command.trim().is_empty() {
        app.cli_command.trim().to_string()
    } else {
        return Err(format!("请先配置 {} 的命令名或可执行路径", app.name));
    };

    let plan = build_launch_plan(app, global);
    let shims_dir = config_dir()?.join("shims");
    fs::create_dir_all(&shims_dir).map_err(|e| format!("创建 Shim 目录失败: {e}"))?;

    let cmd_base = if !app.cli_command.trim().is_empty() {
        sanitize_filename(app.cli_command.trim())
    } else {
        sanitize_filename(&app.id)
    };
    let shim_name = format!("{cmd_base}-proxy.cmd");
    let shim_path = shims_dir.join(&shim_name);

    let mut cmd_lines = vec![
        "@echo off".to_string(),
        "setlocal".to_string(),
        format!("rem Generated by ProxyHub for {}", app.name),
    ];
    for key in &plan.remove_env {
        cmd_lines.push(format!("set \"{key}=\""));
    }
    for (k, v) in &plan.set_env {
        cmd_lines.push(format!("set \"{k}={v}\""));
    }
    let extra = if plan.args.is_empty() {
        String::new()
    } else {
        format!(" {}", plan.args.join(" "))
    };
    cmd_lines.push(format!("\"{target}\"{extra} %*"));

    fs::write(&shim_path, cmd_lines.join("\r\n"))
        .map_err(|e| format!("写入 CLI Shim 失败: {e}"))?;

    Ok(ArtifactCreatedResult {
        file_path: shim_path.to_string_lossy().to_string(),
        helper_script_path: Some(shims_dir.to_string_lossy().to_string()),
        message: format!(
            "已生成非侵入式命令包装 {}（将 {} 加入 PATH 后可直接在任意终端运行）",
            shim_name,
            shims_dir.to_string_lossy()
        ),
    })
}

fn resolve_desktop_dir() -> Result<PathBuf, String> {
    if let Some(user_dirs) = directories::UserDirs::new() {
        if let Some(desktop) = user_dirs.desktop_dir() {
            return Ok(desktop.to_path_buf());
        }
    }
    if let Ok(profile) = std::env::var("USERPROFILE") {
        return Ok(PathBuf::from(profile).join("Desktop"));
    }
    Err("无法定位桌面目录".to_string())
}

fn sanitize_filename(input: &str) -> String {
    input
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::default_builtin_apps;

    #[test]
    fn process_only_snapshot_retains_path_and_current_process() {
        let current = std::env::current_exe().unwrap();
        let mut app = default_builtin_apps().remove(0);
        app.process_names.clear();
        app.executable_path = current.to_string_lossy().into_owned();

        let statuses = get_all_runtime_statuses(&[app]);
        assert_eq!(statuses.len(), 1);
        let found = statuses[0]
            .instances
            .iter()
            .find(|process| process.pid == std::process::id())
            .unwrap();
        assert!(statuses[0].running);
        assert!(!found.exe_path.is_empty());
    }

    #[test]
    fn test_launch_plan_modes() {
        let global = GlobalProxyConfig::default();
        let apps = default_builtin_apps();

        // Antigravity -> local_proxy
        let agy = apps.iter().find(|a| a.id == "antigravity").unwrap();
        let plan = build_launch_plan(agy, &global);
        assert_eq!(plan.effective_proxy.as_deref(), Some("http://127.0.0.1:7897"));
        assert_eq!(plan.set_env.get("HTTPS_PROXY").map(String::as_str), Some("http://127.0.0.1:7897"));
        assert_eq!(plan.set_env.get("https_proxy").map(String::as_str), Some("http://127.0.0.1:7897"));
        assert!(plan.args.iter().any(|a| a.contains("--proxy-server=")));

        // OpenCode -> direct
        let oc = apps.iter().find(|a| a.id == "opencode").unwrap();
        let direct_plan = build_launch_plan(oc, &global);
        assert!(direct_plan.effective_proxy.is_none());
        assert!(direct_plan.remove_env.contains(&"HTTPS_PROXY".to_string()));
        assert!(direct_plan.remove_env.contains(&"https_proxy".to_string()));

        // Cursor -> system
        let cursor = apps.iter().find(|a| a.id == "cursor").unwrap();
        let sys_plan = build_launch_plan(cursor, &global);
        assert!(sys_plan.effective_proxy.is_none());
        assert!(sys_plan.set_env.is_empty());
        assert!(sys_plan.remove_env.is_empty());
    }
}
