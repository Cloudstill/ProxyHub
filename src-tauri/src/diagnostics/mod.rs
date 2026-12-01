use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant};
use tokio::net::{lookup_host, TcpStream};

use crate::clash::fetch_clash_status;
use crate::config::{ProxyHubConfig, ProxyMode};
use crate::discovery::read_system_proxy;
use crate::launcher::{build_launch_plan, find_running_processes};

const COMMON_PROXY_PORTS: &[(u16, &str)] = &[
    (7897, "Clash Verge / Mihomo 默认混合端口"),
    (7890, "Clash 经典混合/HTTP 端口"),
    (7891, "Clash 经典 SOCKS5 端口"),
    (10808, "v2rayN 默认 SOCKS5 端口"),
    (10809, "v2rayN 默认 HTTP 端口"),
    (20171, "v2rayA / 常见本地代理端口"),
    (1080, "通用 SOCKS5 代理端口"),
    (2080, "Sing-box / NekoBox 常见端口"),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedProxyPort {
    pub host: String,
    pub port: u16,
    pub label: String,
    pub latency_ms: u128,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticItem {
    pub id: String,
    pub category: String,
    pub title: String,
    pub status: String, // "pass" | "warn" | "fail" | "info"
    pub latency_ms: Option<u128>,
    pub detail: String,
    pub suggestion: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticReport {
    pub generated_at: String,
    pub target_app_name: String,
    pub effective_proxy: Option<String>,
    pub summary_status: String, // "healthy" | "warning" | "critical"
    pub items: Vec<DiagnosticItem>,
    pub markdown: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogDiagnosisHit {
    pub rule_id: String,
    pub title: String,
    pub severity: String, // "critical" | "warning" | "info"
    pub matched_snippet: String,
    pub explanation: String,
    pub recommendations: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogAnalysisResult {
    pub hits: Vec<LogDiagnosisHit>,
    pub summary: String,
}

pub async fn probe_local_proxy_ports(extra_port: Option<u16>) -> Vec<DetectedProxyPort> {
    let mut candidates: Vec<(u16, String)> = COMMON_PROXY_PORTS
        .iter()
        .map(|(p, l)| (*p, (*l).to_string()))
        .collect();

    if let Some(port) = extra_port {
        if !candidates.iter().any(|(p, _)| *p == port) {
            candidates.insert(0, (port, "当前配置的默认端口".to_string()));
        }
    }

    // Also include Windows system proxy port if set
    let sys_proxy = read_system_proxy();
    if let Some(server) = sys_proxy.server {
        if let Some(port) = parse_port_from_server(&server) {
            if !candidates.iter().any(|(p, _)| *p == port) {
                candidates.insert(0, (port, "Windows 系统代理端口".to_string()));
            }
        }
    }

    let mut handles = Vec::new();
    for (port, label) in candidates {
        handles.push(tokio::spawn(async move {
            let addr = SocketAddr::from(([127, 0, 0, 1], port));
            let start = Instant::now();
            match tokio::time::timeout(Duration::from_millis(400), TcpStream::connect(addr)).await {
                Ok(Ok(_stream)) => Some(DetectedProxyPort {
                    host: "127.0.0.1".to_string(),
                    port,
                    label,
                    latency_ms: start.elapsed().as_millis(),
                }),
                _ => None,
            }
        }));
    }

    let mut found = Vec::new();
    for h in handles {
        if let Ok(Some(item)) = h.await {
            found.push(item);
        }
    }
    found.sort_by_key(|d| d.port);
    found
}

pub async fn run_full_diagnostics(
    cfg: &ProxyHubConfig,
    app_id: Option<String>,
) -> DiagnosticReport {
    let selected_app = app_id
        .as_deref()
        .and_then(|id| cfg.apps.iter().find(|a| a.id == id));

    let (target_app_name, effective_proxy, is_direct_mode) = match selected_app {
        Some(app) => {
            let plan = build_launch_plan(app, &cfg.global_proxy);
            (
                app.name.clone(),
                plan.effective_proxy,
                app.proxy_mode == ProxyMode::Direct,
            )
        }
        None => (
            "全局默认代理".to_string(),
            Some(cfg.global_proxy.to_proxy_url()),
            false,
        ),
    };

    let mut items = Vec::new();

    // 1. Local proxy TCP port reachability
    if let Some(proxy_url) = &effective_proxy {
        if let Ok(parsed) = url::Url::parse(proxy_url) {
            let host = parsed.host_str().unwrap_or("127.0.0.1").to_string();
            let port = parsed.port_or_known_default().unwrap_or(7897);
            let start = Instant::now();
            let tcp_ok = tokio::time::timeout(
                Duration::from_secs(2),
                TcpStream::connect((host.as_str(), port)),
            )
            .await
            .map(|r| r.is_ok())
            .unwrap_or(false);
            let latency = start.elapsed().as_millis();

            if tcp_ok {
                items.push(DiagnosticItem {
                    id: "proxy-tcp".to_string(),
                    category: "本地代理".to_string(),
                    title: format!("代理端口可达 ({host}:{port})"),
                    status: "pass".to_string(),
                    latency_ms: Some(latency),
                    detail: format!("成功建立 TCP 连接到 {host}:{port}，耗时 {latency} ms"),
                    suggestion: None,
                });
            } else {
                items.push(DiagnosticItem {
                    id: "proxy-tcp".to_string(),
                    category: "本地代理".to_string(),
                    title: format!("代理端口未监听 ({host}:{port})"),
                    status: "fail".to_string(),
                    latency_ms: Some(latency),
                    detail: format!("无法连接到 {host}:{port}，本地代理客户端可能未启动或端口不一致"),
                    suggestion: Some(
                        "请检查 Clash / v2rayN 是否已运行，或在「代理设置」点击「自动探测端口」。"
                            .to_string(),
                    ),
                });
            }
        }
    } else if is_direct_mode {
        items.push(DiagnosticItem {
            id: "proxy-direct".to_string(),
            category: "本地代理".to_string(),
            title: "当前目标为直连模式".to_string(),
            status: "info".to_string(),
            latency_ms: None,
            detail: "ProxyHub 启动该应用时会显式清空 HTTP_PROXY / HTTPS_PROXY / ALL_PROXY".to_string(),
            suggestion: None,
        });
    } else {
        let sys_proxy = read_system_proxy();
        items.push(DiagnosticItem {
            id: "proxy-system".to_string(),
            category: "本地代理".to_string(),
            title: "继承系统环境".to_string(),
            status: if sys_proxy.enabled { "pass" } else { "warn" }.to_string(),
            latency_ms: None,
            detail: if sys_proxy.enabled {
                format!(
                    "Windows 系统代理已启用：{}",
                    sys_proxy.server.unwrap_or_else(|| "未知地址".to_string())
                )
            } else {
                "Windows 系统代理当前未启用，该应用将直接走系统路由（或 TUN 网卡）".to_string()
            },
            suggestion: if !sys_proxy.enabled {
                Some("如果该应用登录或请求 API 超时，建议改为「本地代理」模式。".to_string())
            } else {
                None
            },
        });
    }

    // 2. DNS & Fake-IP check
    let dns_item = check_dns_and_fake_ip().await;
    items.push(dns_item);

    // 3. Clash / TUN / System Proxy awareness
    if cfg.clash.enabled {
        let clash = fetch_clash_status(&cfg.clash).await;
        if clash.reachable {
            let status = if !clash.warnings.is_empty() {
                "warn"
            } else {
                "pass"
            };
            let detail = format!(
                "已连接 Mihomo/Clash{} | 推荐端口: {:?} | TUN: {} | Fake-IP: {}",
                clash
                    .version
                    .as_deref()
                    .map(|v| format!(" ({v})"))
                    .unwrap_or_default(),
                clash.recommended_port,
                if clash.tun_enabled { "开启" } else { "关闭" },
                if clash.fake_ip_enabled { "开启" } else { "关闭" }
            );
            items.push(DiagnosticItem {
                id: "clash-controller".to_string(),
                category: "代理核心与路由".to_string(),
                title: "Clash / Mihomo 联动状态".to_string(),
                status: status.to_string(),
                latency_ms: None,
                detail,
                suggestion: clash.warnings.first().cloned(),
            });
        } else {
            items.push(DiagnosticItem {
                id: "clash-controller".to_string(),
                category: "代理核心与路由".to_string(),
                title: "Clash External Controller 未响应".to_string(),
                status: "info".to_string(),
                latency_ms: None,
                detail: clash
                    .error
                    .unwrap_or_else(|| "未检测到 Clash External Controller".to_string()),
                suggestion: Some(
                    "如果你不使用 Clash/Mihomo，可在「代理设置」中关闭 Clash 联动；如使用请核对 Controller 端口与 Secret。"
                        .to_string(),
                ),
            });
        }
    }

    // 4. TLS & AI API Endpoint Checks (through effective proxy or direct)
    let endpoints = [
        ("google-api", "Google APIs (Antigravity / Gemini)", "https://www.googleapis.com/generate_204"),
        ("openai-api", "OpenAI API (Codex CLI)", "https://api.openai.com/v1/models"),
        ("anthropic-api", "Anthropic API (Claude)", "https://api.anthropic.com/v1/messages"),
        ("github-api", "GitHub API (依赖与认证)", "https://api.github.com"),
    ];

    let mut ep_handles = Vec::new();
    for (id, name, url) in endpoints {
        let proxy_clone = effective_proxy.clone();
        let id = id.to_string();
        let name = name.to_string();
        let url = url.to_string();
        ep_handles.push(tokio::spawn(async move {
            check_https_endpoint(&id, &name, &url, proxy_clone.as_deref()).await
        }));
    }
    for h in ep_handles {
        if let Ok(item) = h.await {
            items.push(item);
        }
    }

    // 5. Stale running process check
    if let Some(app) = selected_app {
        let running = find_running_processes(app);
        if !running.is_empty() && app.single_instance_warning {
            let pids = running
                .iter()
                .map(|p| p.pid.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            items.push(DiagnosticItem {
                id: "stale-process".to_string(),
                category: "进程状态".to_string(),
                title: format!("检测到 {} 旧进程运行中", app.name),
                status: "warn".to_string(),
                latency_ms: None,
                detail: format!("正在运行的 PID: {pids}（共 {} 个进程）", running.len()),
                suggestion: Some(
                    "若你刚修改过代理设置，请通过 ProxyHub 的「强制重启并应用代理」重新启动，避免单实例锁导致新环境变量未生效。"
                        .to_string(),
                ),
            });
        } else {
            items.push(DiagnosticItem {
                id: "stale-process".to_string(),
                category: "进程状态".to_string(),
                title: format!("{} 无旧进程冲突", app.name),
                status: "pass".to_string(),
                latency_ms: None,
                detail: "当前未发现可能导致环境变量失效的残留单实例进程".to_string(),
                suggestion: None,
            });
        }
    }

    let has_fail = items.iter().any(|i| i.status == "fail");
    let has_warn = items.iter().any(|i| i.status == "warn");
    let summary_status = if has_fail {
        "critical"
    } else if has_warn {
        "warning"
    } else {
        "healthy"
    }
    .to_string();

    let mut report = DiagnosticReport {
        generated_at: Utc::now().to_rfc3339(),
        target_app_name,
        effective_proxy: effective_proxy.map(|u| redact_proxy_url(&u)),
        summary_status,
        items,
        markdown: String::new(),
    };
    report.markdown = render_diagnostic_markdown(&report);
    report
}

async fn check_dns_and_fake_ip() -> DiagnosticItem {
    let start = Instant::now();
    match tokio::time::timeout(Duration::from_secs(3), lookup_host("www.googleapis.com:443")).await {
        Ok(Ok(addrs)) => {
            let ips: Vec<IpAddr> = addrs.map(|s| s.ip()).collect();
            let latency = start.elapsed().as_millis();
            let fake_ip_hit = ips.iter().any(|ip| is_fake_ip(*ip));
            let ip_list = ips
                .iter()
                .take(4)
                .map(|ip| ip.to_string())
                .collect::<Vec<_>>()
                .join(", ");

            if fake_ip_hit {
                DiagnosticItem {
                    id: "dns-fakeip".to_string(),
                    category: "DNS 与路由".to_string(),
                    title: "检测到 Fake-IP 解析结果".to_string(),
                    status: "warn".to_string(),
                    latency_ms: Some(latency),
                    detail: format!("www.googleapis.com 解析到 Fake-IP 网段 (198.18.0.0/15): {ip_list}"),
                    suggestion: Some(
                        "Fake-IP 环境下，未走本地 HTTP/SOCKS 代理的应用可能出现 TLS 握手失败或 EOF。建议通过 ProxyHub 为目标应用注入明确的本地代理。"
                            .to_string(),
                    ),
                }
            } else {
                DiagnosticItem {
                    id: "dns-fakeip".to_string(),
                    category: "DNS 与路由".to_string(),
                    title: "DNS 解析正常".to_string(),
                    status: "pass".to_string(),
                    latency_ms: Some(latency),
                    detail: format!("www.googleapis.com 解析结果: {ip_list}"),
                    suggestion: None,
                }
            }
        }
        Ok(Err(e)) => DiagnosticItem {
            id: "dns-fakeip".to_string(),
            category: "DNS 与路由".to_string(),
            title: "DNS 解析失败".to_string(),
            status: "fail".to_string(),
            latency_ms: Some(start.elapsed().as_millis()),
            detail: format!("无法解析 www.googleapis.com: {e}"),
            suggestion: Some("请检查本机网络与 DNS 设置，或确认代理软件未异常劫持 DNS。".to_string()),
        },
        Err(_) => DiagnosticItem {
            id: "dns-fakeip".to_string(),
            category: "DNS 与路由".to_string(),
            title: "DNS 解析超时".to_string(),
            status: "fail".to_string(),
            latency_ms: Some(start.elapsed().as_millis()),
            detail: "解析 www.googleapis.com 超过 3 秒未响应".to_string(),
            suggestion: Some("检查系统 DNS 配置或代理客户端的 DNS 服务状态。".to_string()),
        },
    }
}

async fn check_https_endpoint(
    id: &str,
    title: &str,
    url: &str,
    proxy_url: Option<&str>,
) -> DiagnosticItem {
    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(6))
        .user_agent("ProxyHub-Diagnostics/0.1");

    if let Some(p) = proxy_url {
        match reqwest::Proxy::all(p) {
            Ok(proxy) => {
                builder = builder.proxy(proxy);
            }
            Err(e) => {
                return DiagnosticItem {
                    id: id.to_string(),
                    category: "TLS 与 API 连通性".to_string(),
                    title: title.to_string(),
                    status: "fail".to_string(),
                    latency_ms: None,
                    detail: format!("代理地址无效: {e}"),
                    suggestion: Some("请检查代理协议与端口格式，例如 http://127.0.0.1:7897".to_string()),
                };
            }
        }
    } else {
        builder = builder.no_proxy();
    }

    let client = match builder.build() {
        Ok(c) => c,
        Err(e) => {
            return DiagnosticItem {
                id: id.to_string(),
                category: "TLS 与 API 连通性".to_string(),
                title: title.to_string(),
                status: "fail".to_string(),
                latency_ms: None,
                detail: format!("创建 HTTPS 客户端失败: {e}"),
                suggestion: None,
            };
        }
    };

    let start = Instant::now();
    match client.get(url).send().await {
        Ok(resp) => {
            let latency = start.elapsed().as_millis();
            let code = resp.status().as_u16();
            // For APIs requiring API key (401/403/405), reaching the HTTP layer means TCP + TLS succeeded!
            let tls_ok = code < 500;
            DiagnosticItem {
                id: id.to_string(),
                category: "TLS 与 API 连通性".to_string(),
                title: title.to_string(),
                status: if tls_ok { "pass" } else { "warn" }.to_string(),
                latency_ms: Some(latency),
                detail: format!(
                    "TLS 握手与 HTTPS 请求成功（HTTP {code}，耗时 {latency} ms，路径：{}）",
                    if proxy_url.is_some() { "经由代理" } else { "直连" }
                ),
                suggestion: if !tls_ok {
                    Some("目标服务返回 5xx，可能是上游服务或代理节点临时异常。".to_string())
                } else {
                    None
                },
            }
        }
        Err(e) => {
            let latency = start.elapsed().as_millis();
            let err_str = e.to_string();
            let suggestion = if err_str.to_ascii_lowercase().contains("tls")
                || err_str.to_ascii_lowercase().contains("eof")
                || err_str.to_ascii_lowercase().contains("handshake")
            {
                "检测到 TLS 握手/EOF 异常：请切换支持稳定 HTTPS 的代理节点，或检查是否开启了不兼容的 MITM / Fake-IP 配置。"
            } else if err_str.to_ascii_lowercase().contains("timed out") {
                "请求超时：请确认本地代理端口可用且当前出站节点可以访问目标域名。"
            } else {
                "连接失败：建议切换代理节点，或在「代理设置」中核对代理协议（HTTP / SOCKS5）。"
            };

            DiagnosticItem {
                id: id.to_string(),
                category: "TLS 与 API 连通性".to_string(),
                title: title.to_string(),
                status: "fail".to_string(),
                latency_ms: Some(latency),
                detail: format!("请求失败 ({latency} ms): {err_str}"),
                suggestion: Some(suggestion.to_string()),
            }
        }
    }
}

pub fn analyze_error_log(log_text: &str, cfg: &ProxyHubConfig) -> LogAnalysisResult {
    let matches = analyze_log_lines(log_text);
    let mut hits = Vec::new();

    if let Some(line) = matches[LogRule::EofReset as usize] {
        hits.push(LogDiagnosisHit {
            rule_id: "eof-reset".to_string(),
            title: "连接被意外中断（EOF / Connection Reset）".to_string(),
            severity: "critical".to_string(),
            matched_snippet: format_log_snippet(line),
            explanation: "典型表现为浏览器 OAuth 登录成功，但桌面客户端连接 Google/OpenAI/Anthropic API 时被网络链路重置，通常因客户端未走代理或代理节点中断 TLS 连接。".to_string(),
            recommendations: vec![
                format!(
                    "通过 ProxyHub 为该应用启用「本地代理」({}:{}) 并使用「强制重启」重新启动。",
                    cfg.global_proxy.host, cfg.global_proxy.port
                ),
                "检查该应用后台是否有旧进程未退出（Electron 单实例锁会忽略新环境变量）。".to_string(),
                "若已走代理仍报 EOF，请在 Clash 中切换稳定性更高的节点并确认未出现 Fake-IP 冲突。".to_string(),
            ],
        });
    }

    if let Some(line) = matches[LogRule::Tls as usize] {
        hits.push(LogDiagnosisHit {
            rule_id: "tls-handshake".to_string(),
            title: "TLS / 证书握手异常".to_string(),
            severity: "critical".to_string(),
            matched_snippet: format_log_snippet(line),
            explanation: "客户端与远程 AI API 建立加密通道时失败，常见原因包括直连被阻断、代理协议配置错误（如把 SOCKS5 填成 HTTPS）、抓包工具自签名证书或 Fake-IP 导致的 SNI 异常。".to_string(),
            recommendations: vec![
                "确认代理协议填写正确：Clash 混合端口通常使用 http://127.0.0.1:7897，而非 https://。".to_string(),
                "排查是否同时运行了抓包软件（Fiddler/Charles/Reqable）导致证书链异常。".to_string(),
                "在「网络诊断」页测试对应 API 端点是否能通过本地代理完成 TLS 握手。".to_string(),
            ],
        });
    }

    if let Some(line) = matches[LogRule::Refused as usize] {
        hits.push(LogDiagnosisHit {
            rule_id: "conn-refused".to_string(),
            title: "本地代理端口连接被拒绝（Connection Refused）".to_string(),
            severity: "critical".to_string(),
            matched_snippet: format_log_snippet(line),
            explanation: "应用尝试连接配置的代理端口，但本机对应端口没有服务在监听。".to_string(),
            recommendations: vec![
                "确认你的代理客户端（Clash Verge / Mihomo / v2rayN）已经启动。".to_string(),
                "前往「代理设置」点击「自动探测本地端口」，一键同步实际监听端口。".to_string(),
            ],
        });
    }

    if let Some(line) = matches[LogRule::Auth as usize] {
        hits.push(LogDiagnosisHit {
            rule_id: "proxy-auth".to_string(),
            title: "代理需要身份认证（HTTP 407）".to_string(),
            severity: "warning".to_string(),
            matched_snippet: format_log_snippet(line),
            explanation: "目标代理服务器开启了用户名/密码认证，但当前代理 URL 中未包含凭据。"
                .to_string(),
            recommendations: vec![
                "在「代理设置」或该应用的「自定义代理」中补全用户名和密码。".to_string()
            ],
        });
    }

    if let Some(line) = matches[LogRule::FakeIp as usize] {
        hits.push(LogDiagnosisHit {
            rule_id: "fake-ip".to_string(),
            title: "疑似 Fake-IP 虚拟网段冲突".to_string(),
            severity: "warning".to_string(),
            matched_snippet: format_log_snippet(line),
            explanation: "日志中出现 198.18.0.0/15 网段或 Fake-IP 字样，部分工具在直连 Fake-IP 时容易发生校验或路由异常。".to_string(),
            recommendations: vec![
                "为该应用显式配置本地 HTTP 代理端口，让域名解析在代理侧完成。".to_string(),
                "或在 Clash 的 dns.fake-ip-filter 中放行对应的登录/API 域名。".to_string(),
            ],
        });
    }

    if let Some(line) = matches[LogRule::Dns as usize] {
        hits.push(LogDiagnosisHit {
            rule_id: "dns-error".to_string(),
            title: "域名解析失败（DNS Error）".to_string(),
            severity: "warning".to_string(),
            matched_snippet: format_log_snippet(line),
            explanation:
                "应用无法将目标域名解析为 IP 地址，可能由于本机 DNS 异常或未正确走代理侧解析。"
                    .to_string(),
            recommendations: vec![
                "检查网络连接并运行「一键诊断」查看 DNS 检查项结果。".to_string(),
                "确保该应用通过 ProxyHub 使用本地代理模式，避免本机 DNS 污染。".to_string(),
            ],
        });
    }

    if let Some(line) = matches[LogRule::Timeout as usize] {
        hits.push(LogDiagnosisHit {
            rule_id: "timeout".to_string(),
            title: "网络请求超时（Timeout）".to_string(),
            severity: "warning".to_string(),
            matched_snippet: format_log_snippet(line),
            explanation: "连接在规定时间内未得到响应，通常是应用未走代理直接访问受限域名，或当前代理节点延迟过高/丢包。".to_string(),
            recommendations: vec![
                "确认目标应用使用的是「本地代理」或「自定义代理」，而非「直连」。".to_string(),
                "在代理客户端中对出站节点测速并切换低延迟节点。".to_string(),
            ],
        });
    }

    let summary = if hits.is_empty() {
        "未命中内置高频代理故障特征。建议先运行上方「一键网络诊断」并检查目标应用是否真的通过 ProxyHub 启动。".to_string()
    } else {
        format!(
            "共识别到 {} 项可能根因，请优先按高危项建议逐一排查。",
            hits.len()
        )
    };

    LogAnalysisResult { hits, summary }
}

pub fn render_diagnostic_markdown(report: &DiagnosticReport) -> String {
    let mut lines = vec![
        "# ProxyHub 网络诊断报告".to_string(),
        String::new(),
        format!("- **生成时间 (UTC)**：{}", report.generated_at),
        format!("- **诊断目标**：{}", report.target_app_name),
        format!(
            "- **生效代理**：{}",
            report
                .effective_proxy
                .as_deref()
                .unwrap_or("无（系统默认或直连）")
        ),
        format!("- **总体状态**：`{}`", report.summary_status),
        String::new(),
        "## 分层检测详情".to_string(),
        String::new(),
        "| 分类 | 检查项 | 状态 | 耗时 | 说明 |".to_string(),
        "| --- | --- | --- | --- | --- |".to_string(),
    ];

    for item in &report.items {
        let status_label = match item.status.as_str() {
            "pass" => "PASS",
            "warn" => "WARN",
            "fail" => "FAIL",
            _ => "INFO",
        };
        let latency = item
            .latency_ms
            .map(|ms| format!("{ms} ms"))
            .unwrap_or_else(|| "-".to_string());
        lines.push(format!(
            "| {} | {} | **{}** | {} | {} |",
            item.category,
            item.title.replace('|', "\\|"),
            status_label,
            latency,
            item.detail.replace('|', "\\|")
        ));
    }

    let suggestions: Vec<_> = report
        .items
        .iter()
        .filter_map(|i| i.suggestion.as_ref().map(|s| (&i.title, s)))
        .collect();

    if !suggestions.is_empty() {
        lines.push(String::new());
        lines.push("## 修复建议".to_string());
        lines.push(String::new());
        for (title, sug) in suggestions {
            lines.push(format!("- **{}**：{}", title, sug));
        }
    }

    lines.join("\n")
}

fn is_fake_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let octets = v4.octets();
            octets[0] == 198 && (octets[1] == 18 || octets[1] == 19)
        }
        IpAddr::V6(_) => false,
    }
}

fn parse_port_from_server(server: &str) -> Option<u16> {
    let candidate = server
        .split(';')
        .find_map(|seg| seg.split('=').next_back())
        .unwrap_or(server)
        .trim();
    candidate.rsplit(':').next()?.parse::<u16>().ok()
}

#[derive(Clone, Copy)]
enum LogRule {
    EofReset,
    Tls,
    Refused,
    Auth,
    FakeIp,
    Dns,
    Timeout,
}

const LOG_RULES: [(LogRule, &[&str], &[&str]); 7] = [
    (LogRule::EofReset, &["eof"], &["connection reset"]),
    (
        LogRule::Tls,
        &["tls", "tlsv1", "tlsv2", "ssl", "sslv3", "x509"],
        &["handshake", "self-signed", "certificate"],
    ),
    (
        LogRule::Refused,
        &[],
        &["econnrefused", "connection refused", "actively refused"],
    ),
    (LogRule::Auth, &["407"], &["proxy authentication"]),
    (LogRule::FakeIp, &[], &["198.18.", "198.19.", "fake-ip"]),
    (
        LogRule::Dns,
        &[],
        &["enotfound", "getaddrinfo", "no such host"],
    ),
    (
        LogRule::Timeout,
        &[],
        &["timed out", "etimedout", "timeout"],
    ),
];

fn analyze_log_lines(log_text: &str) -> [Option<&str>; LOG_RULES.len()] {
    let mut first = [None; LOG_RULES.len()];
    // ASCII lowercase preserves byte offsets, so evidence can refer back to the
    // original text without allocating one lowercase string per line or per rule.
    let lowered = log_text.to_ascii_lowercase();
    for &(rule, tokens, phrases) in &LOG_RULES {
        let offset = phrases
            .iter()
            .filter(|&&phrase| lowered.contains(phrase))
            .filter_map(|phrase| lowered.find(phrase))
            .chain(
                tokens
                    .iter()
                    .filter_map(|token| find_log_token(&lowered, token)),
            )
            .min();
        if let Some(offset) = offset {
            let line_start = log_text[..offset].rfind('\n').map_or(0, |at| at + 1);
            let line_end = log_text[offset..]
                .find('\n')
                .map_or(log_text.len(), |at| offset + at);
            first[rule as usize] = Some(&log_text[line_start..line_end]);
        }
    }
    first
}

fn find_log_token(text: &str, token: &str) -> Option<usize> {
    if !text.contains(token) {
        return None;
    }
    let bytes = text.as_bytes();
    text.match_indices(token)
        .map(|(offset, _)| offset)
        .find(|&offset| {
            !offset
                .checked_sub(1)
                .is_some_and(|previous| bytes[previous].is_ascii_alphanumeric())
                && !bytes
                    .get(offset + token.len())
                    .is_some_and(u8::is_ascii_alphanumeric)
        })
}

fn format_log_snippet(line: &str) -> String {
    let line = line.trim();
    if line.len() <= 180 {
        return line.to_string();
    }
    let mut end = 180;
    while !line.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}...", &line[..end])
}

fn redact_proxy_url(raw: &str) -> String {
    if let Ok(mut parsed) = url::Url::parse(raw) {
        if !parsed.username().is_empty() || parsed.password().is_some() {
            let _ = parsed.set_username("***");
            let _ = parsed.set_password(Some("***"));
        }
        return parsed.to_string().trim_end_matches('/').to_string();
    }
    raw.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    #[test]
    fn test_fake_ip_detection() {
        assert!(is_fake_ip(IpAddr::V4(Ipv4Addr::new(198, 18, 0, 12))));
        assert!(is_fake_ip(IpAddr::V4(Ipv4Addr::new(198, 19, 255, 1))));
        assert!(!is_fake_ip(IpAddr::V4(Ipv4Addr::new(142, 250, 72, 10))));
    }

    #[test]
    fn test_log_analyzer_eof_and_tls() {
        let cfg = ProxyHubConfig::default();
        let sample =
            "Post \"https://oauth2.googleapis.com/token\": unexpected EOF during TLS handshake";
        let res = analyze_error_log(sample, &cfg);
        assert!(res.hits.iter().any(|h| h.rule_id == "eof-reset"));
        assert!(res.hits.iter().any(|h| h.rule_id == "tls-handshake"));
    }

    #[test]
    fn log_snippet_truncates_at_utf8_boundary() {
        let line = format!("EOF {}异常", "测".repeat(60));
        let snippet = format_log_snippet(&line);
        assert!(snippet.starts_with("EOF "));
        assert!(snippet.ends_with("..."));
        assert!(snippet.len() <= 183);
        assert_eq!(snippet, format!("EOF {}...", "测".repeat(58)));
        assert_eq!(format_log_snippet("EOF short"), "EOF short");
    }

    #[test]
    fn log_hits_quote_first_line_matching_the_same_rule() {
        let cfg = ProxyHubConfig::default();
        let res = analyze_error_log(
            "featureoff build=14070\nOriginal: SELF-SIGNED authority\nLater TLS text\nHTTP/1.1 407 denied",
            &cfg,
        );
        let hits: Vec<_> = res
            .hits
            .iter()
            .map(|h| (h.rule_id.as_str(), h.matched_snippet.as_str()))
            .collect();
        assert_eq!(
            hits,
            [
                ("tls-handshake", "Original: SELF-SIGNED authority"),
                ("proxy-auth", "HTTP/1.1 407 denied")
            ]
        );
        assert!(analyze_error_log("featureoff build=14070", &cfg)
            .hits
            .is_empty());
    }

    #[test]
    fn log_rules_handle_noise_crlf_and_late_original_evidence() {
        let cfg = ProxyHubConfig::default();
        let mut fixture = "正常状态 featureoff build=14070\r\n".repeat(4096);
        fixture.push_str("TLSv1.3 握手异常\r\n198.19.0.7\r\nEOF 后续\r\n");
        let report = analyze_error_log(&fixture, &cfg);
        let lines: Vec<_> = report
            .hits
            .into_iter()
            .map(|hit| hit.matched_snippet)
            .collect();
        assert_eq!(lines, ["EOF 后续", "TLSv1.3 握手异常", "198.19.0.7"]);
    }

    #[test]
    fn test_redact_proxy_url() {
        assert_eq!(
            redact_proxy_url("http://alice:supersecret@127.0.0.1:7897"),
            "http://***:***@127.0.0.1:7897"
        );
    }
}
