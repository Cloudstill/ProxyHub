use serde::{Deserialize, Serialize};
use std::time::Duration;

use crate::config::ClashConfig;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClashStatus {
    pub reachable: bool,
    pub controller_url: String,
    pub version: Option<String>,
    pub mode: Option<String>,
    pub mixed_port: Option<u16>,
    pub http_port: Option<u16>,
    pub socks_port: Option<u16>,
    pub recommended_port: Option<u16>,
    pub tun_enabled: bool,
    pub fake_ip_enabled: bool,
    pub warnings: Vec<String>,
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ClashVersionResp {
    version: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ClashConfigsResp {
    #[serde(rename = "mixed-port")]
    mixed_port: Option<u16>,
    port: Option<u16>,
    #[serde(rename = "socks-port")]
    socks_port: Option<u16>,
    mode: Option<String>,
    tun: Option<ClashTunResp>,
    dns: Option<ClashDnsResp>,
}

#[derive(Debug, Deserialize)]
struct ClashTunResp {
    enable: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct ClashDnsResp {
    #[serde(rename = "enhanced-mode")]
    enhanced_mode: Option<String>,
}

pub async fn fetch_clash_status(cfg: &ClashConfig) -> ClashStatus {
    let base = cfg.controller_url.trim().trim_end_matches('/').to_string();
    if base.is_empty() {
        return ClashStatus {
            reachable: false,
            controller_url: base,
            version: None,
            mode: None,
            mixed_port: None,
            http_port: None,
            socks_port: None,
            recommended_port: None,
            tun_enabled: false,
            fake_ip_enabled: false,
            warnings: vec![],
            error: Some("Controller URL 为空".to_string()),
        };
    }

    let client = match reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(3))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            return ClashStatus {
                reachable: false,
                controller_url: base,
                version: None,
                mode: None,
                mixed_port: None,
                http_port: None,
                socks_port: None,
                recommended_port: None,
                tun_enabled: false,
                fake_ip_enabled: false,
                warnings: vec![],
                error: Some(format!("初始化 HTTP 客户端失败: {e}")),
            };
        }
    };

    let mut req_configs = client.get(format!("{base}/configs"));
    let mut req_version = client.get(format!("{base}/version"));
    if !cfg.secret.trim().is_empty() {
        let auth = format!("Bearer {}", cfg.secret.trim());
        req_configs = req_configs.header("Authorization", auth.clone());
        req_version = req_version.header("Authorization", auth);
    }

    let configs_res = req_configs.send().await;
    let version = match req_version.send().await {
        Ok(resp) if resp.status().is_success() => resp
            .json::<ClashVersionResp>()
            .await
            .ok()
            .and_then(|v| v.version),
        _ => None,
    };

    match configs_res {
        Ok(resp) => {
            if !resp.status().is_success() {
                let status_code = resp.status();
                return ClashStatus {
                    reachable: false,
                    controller_url: base,
                    version,
                    mode: None,
                    mixed_port: None,
                    http_port: None,
                    socks_port: None,
                    recommended_port: None,
                    tun_enabled: false,
                    fake_ip_enabled: false,
                    warnings: vec![],
                    error: Some(if status_code.as_u16() == 401 {
                        "认证失败 (401)：请填写正确的 External Controller Secret".to_string()
                    } else {
                        format!("Controller 返回异常状态码：{status_code}")
                    }),
                };
            }

            match resp.json::<ClashConfigsResp>().await {
                Ok(parsed) => {
                    let mixed_port = parsed.mixed_port.filter(|&p| p > 0);
                    let http_port = parsed.port.filter(|&p| p > 0);
                    let socks_port = parsed.socks_port.filter(|&p| p > 0);
                    let recommended_port = mixed_port.or(http_port).or(socks_port);
                    let tun_enabled = parsed.tun.and_then(|t| t.enable).unwrap_or(false);
                    let fake_ip_enabled = parsed
                        .dns
                        .and_then(|d| d.enhanced_mode)
                        .map(|m| m.eq_ignore_ascii_case("fake-ip"))
                        .unwrap_or(false);

                    let mut warnings = Vec::new();
                    if tun_enabled && fake_ip_enabled {
                        warnings.push(
                            "检测到 Clash 同时开启了 TUN 模式与 Fake-IP：若应用仍出现 TLS/EOF 报错，建议为该应用使用明确的 HTTP 代理端口，或在 Clash 中将对应域名加入 fake-ip-filter。"
                                .to_string(),
                        );
                    } else if fake_ip_enabled {
                        warnings.push(
                            "检测到 Clash 启用了 Fake-IP (198.18.0.0/15)：直连模式下的部分客户端可能因 DNS 返回虚拟 IP 导致 TLS 异常。"
                                .to_string(),
                        );
                    }

                    ClashStatus {
                        reachable: true,
                        controller_url: base,
                        version,
                        mode: parsed.mode,
                        mixed_port,
                        http_port,
                        socks_port,
                        recommended_port,
                        tun_enabled,
                        fake_ip_enabled,
                        warnings,
                        error: None,
                    }
                }
                Err(e) => ClashStatus {
                    reachable: false,
                    controller_url: base,
                    version,
                    mode: None,
                    mixed_port: None,
                    http_port: None,
                    socks_port: None,
                    recommended_port: None,
                    tun_enabled: false,
                    fake_ip_enabled: false,
                    warnings: vec![],
                    error: Some(format!("解析 Clash 配置失败: {e}")),
                },
            }
        }
        Err(e) => ClashStatus {
            reachable: false,
            controller_url: base,
            version,
            mode: None,
            mixed_port: None,
            http_port: None,
            socks_port: None,
            recommended_port: None,
            tun_enabled: false,
            fake_ip_enabled: false,
            warnings: vec![],
            error: Some(format!("无法连接到 Clash/Mihomo Controller: {e}")),
        },
    }
}
