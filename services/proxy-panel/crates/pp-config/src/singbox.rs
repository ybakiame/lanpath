mod tls;
use tls::{build_singbox_reality_tls, build_singbox_server_tls};

use pp_common::{CoreType, PanelError, PanelResult, ProtocolType};
use serde_json::{Value, json};
use tracing::warn;

use super::builder::{ConfigBuilder, InboundConfig};

/// sing-box configuration builder.
pub struct SingBoxConfigBuilder;

impl ConfigBuilder for SingBoxConfigBuilder {
    fn core_type(&self) -> CoreType {
        CoreType::SingBox
    }

    fn build_inbound(
        &self,
        protocol: ProtocolType,
        settings: &Value,
        tls: Option<&Value>,
    ) -> PanelResult<Value> {
        match protocol {
            ProtocolType::VlessReality => build_vless_inbound(settings, tls),
            ProtocolType::Hysteria2 => build_hysteria2_inbound(settings, tls),
            ProtocolType::Anytls => build_anytls_inbound(settings, tls),
            _ => Err(PanelError::Config(format!(
                "protocol {:?} not supported by sing-box",
                protocol
            ))),
        }
    }

    fn build_full_config(&self, inbounds: &[InboundConfig]) -> PanelResult<Value> {
        let mut sb_inbounds = Vec::with_capacity(inbounds.len());
        for inbound in inbounds {
            match self.build_inbound(inbound.protocol, &inbound.settings, inbound.tls.as_ref()) {
                Ok(value) => sb_inbounds.push(value),
                Err(e) => {
                    let err_msg = e.to_string();
                    if matches!(
                        inbound.protocol,
                        ProtocolType::Hysteria2 | ProtocolType::Anytls
                    ) && err_msg.contains("TLS")
                    {
                        warn!("skipping sing-box inbound {}: {}", inbound.tag, err_msg);
                        continue;
                    }
                    return Err(e);
                }
            }
        }

        let effective_version = effective_singbox_version(inbounds);
        let use_new_api = version_gte(&effective_version, "1.14.0");
        let route = build_singbox_route();

        let mut config = json!({
            "log": {
                "level": "warning",
                "timestamp": true
            },
            "inbounds": sb_inbounds,
            "outbounds": [
                {
                    "type": "direct",
                    "tag": "direct"
                },
                {
                    "type": "block",
                    "tag": "block"
                }
            ],
            "route": route
        });

        if use_new_api {
            let services = build_api_service();
            if let Some(arr) = services.as_array()
                && !arr.is_empty()
            {
                config["services"] = services;
            }
            // The 1.14 api service's connection tracking and Clash mode methods
            // require the Clash API to be configured alongside it.
            let experimental = build_clash_api_experimental();
            config["experimental"] = experimental;
        } else {
            let experimental = build_legacy_api_services();
            config["experimental"] = experimental;
        }

        Ok(config)
    }
}

fn build_singbox_route() -> Value {
    json!({
        "auto_detect_interface": true,
        "rules": [
            {
                "protocol": "bittorrent",
                "outbound": "block"
            }
        ]
    })
}

fn effective_singbox_version(inbounds: &[InboundConfig]) -> String {
    let requested: Vec<&str> = inbounds
        .iter()
        .filter_map(|i| i.core_version.as_deref())
        .filter(|v| !v.is_empty())
        .collect();

    if requested.is_empty() {
        return "1.14.0".to_string();
    }

    requested
        .into_iter()
        .max_by(|a, b| compare_versions(a, b))
        .unwrap_or("1.14.0")
        .to_string()
}

fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    fn parse(v: &str) -> Vec<u32> {
        v.split(|c: char| !c.is_ascii_digit())
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse().ok())
            .collect()
    }
    parse(a).cmp(&parse(b))
}

fn version_gte(version: &str, target: &str) -> bool {
    compare_versions(version, target) != std::cmp::Ordering::Less
}

/// sing-box API listen address shared by the config generator (Hub) and the
/// stats collectors (Agent); both sides must agree.
///
/// `PROXYPANEL_SINGBOX_API_LISTEN` wins; the legacy
/// `PROXYPANEL_SINGBOX_HTTP_API_LISTEN` is kept as a fallback.
fn singbox_api_listen() -> String {
    std::env::var("PROXYPANEL_SINGBOX_API_LISTEN")
        .or_else(|_| std::env::var("PROXYPANEL_SINGBOX_HTTP_API_LISTEN"))
        .unwrap_or_else(|_| "127.0.0.1:9090".to_string())
}

fn singbox_api_secret() -> String {
    std::env::var("PROXYPANEL_SINGBOX_API_SECRET").unwrap_or_default()
}

/// Build the sing-box 1.14.0+ API service definition.
fn build_api_service() -> Value {
    let listen = singbox_api_listen();
    let (listen_addr, listen_port) = split_listen_addr(&listen);

    let mut api = json!({
        "type": "api",
        "listen": listen_addr,
        "listen_port": listen_port,
    });
    let secret = singbox_api_secret();
    if !secret.is_empty() {
        api["secret"] = serde_json::json!(secret);
    }

    json!([api])
}

/// Split a `host:port` listen address into (host, port), defaulting to port 9090
/// when the port is missing or unparsable.
fn split_listen_addr(http_listen: &str) -> (&str, u16) {
    match http_listen.rsplit_once(':') {
        Some((addr, port)) => (addr, port.parse().unwrap_or(9090)),
        None => (http_listen, 9090),
    }
}

/// Build the Clash API definition required by the 1.14 api service for
/// connection tracking and Clash mode methods.
///
/// Listens on a separate loopback port from the api service
/// (`PROXYPANEL_SINGBOX_CLASH_API_LISTEN`, default `127.0.0.1:9091`).
fn build_clash_api_experimental() -> Value {
    let listen = std::env::var("PROXYPANEL_SINGBOX_CLASH_API_LISTEN")
        .unwrap_or_else(|_| "127.0.0.1:9091".to_string());
    let secret = singbox_api_secret();

    let mut clash_api = json!({
        "external_controller": listen,
    });
    if !secret.is_empty() {
        clash_api["secret"] = serde_json::json!(secret);
    }

    json!({
        "clash_api": clash_api,
    })
}

/// Build the legacy sing-box experimental clash_api definition (pre-1.14.0).
fn build_legacy_api_services() -> Value {
    let secret = singbox_api_secret();

    let mut clash_api = json!({
        "external_controller": singbox_api_listen(),
    });
    if !secret.is_empty() {
        clash_api["secret"] = serde_json::json!(secret);
    }

    json!({
        "clash_api": clash_api,
    })
}

fn build_vless_inbound(settings: &Value, tls: Option<&Value>) -> PanelResult<Value> {
    let users = vless_clients_to_users(settings);
    let flow = settings.get("flow").and_then(|v| v.as_str()).unwrap_or("");
    let network = settings
        .get("network")
        .and_then(|v| v.as_str())
        .unwrap_or("tcp");

    let mut inbound = json!({
        "type": "vless",
        "tag": settings.get("tag").and_then(|v| v.as_str()).unwrap_or("vless-in"),
        "listen": settings.get("listen").and_then(|v| v.as_str()).unwrap_or("::"),
        "listen_port": settings.get("port").and_then(|v| v.as_u64()).unwrap_or(443),
        "users": users,
    });

    let transport = build_singbox_transport(network, settings);
    if !transport.is_null() {
        inbound["transport"] = transport;
    }

    if !flow.is_empty() {
        // Apply flow to all users
        if let Some(arr) = inbound["users"].as_array_mut() {
            for user in arr.iter_mut() {
                user["flow"] = json!(flow);
            }
        }
    }

    let reality_tls = build_singbox_reality_tls(settings, tls).ok_or_else(|| {
        PanelError::Validation("VLESS+REALITY requires reality_dest and reality_private_key".into())
    })?;
    inbound["tls"] = reality_tls;

    Ok(inbound)
}

/// Build sing-box transport object from neutral transport settings.
fn build_singbox_transport(network: &str, settings: &Value) -> Value {
    match network {
        "ws" => {
            let path = settings.get("path").and_then(|v| v.as_str()).unwrap_or("/");
            let host = settings.get("host").and_then(|v| v.as_str()).unwrap_or("");
            json!({
                "type": "ws",
                "path": path,
                "headers": if host.is_empty() { json!({}) } else { json!({ "Host": host }) },
            })
        }
        "grpc" => {
            let service_name = settings
                .get("service_name")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            json!({
                "type": "grpc",
                "service_name": service_name,
            })
        }
        "httpupgrade" | "xhttp" => {
            let path = settings
                .get("path")
                .and_then(|v| v.as_str())
                .or_else(|| settings.get("xhttp_path").and_then(|v| v.as_str()))
                .unwrap_or("/");
            let host = settings
                .get("host")
                .and_then(|v| v.as_str())
                .or_else(|| settings.get("xhttp_host").and_then(|v| v.as_str()))
                .unwrap_or("");
            json!({
                "type": "httpupgrade",
                "path": path,
                "host": host,
            })
        }
        _ => serde_json::Value::Null,
    }
}

/// Convert VLESS clients array (id, email, flow) to sing-box users array (uuid, name, flow).
fn vless_clients_to_users(settings: &Value) -> Value {
    if let Some(clients) = settings.get("clients").and_then(|v| v.as_array()) {
        let users: Vec<Value> = clients
            .iter()
            .map(|c| {
                let mut user = json!({
                    "uuid": c.get("id").and_then(|v| v.as_str()).unwrap_or(""),
                    "name": c.get("email").and_then(|v| v.as_str()).unwrap_or(""),
                });
                if let Some(flow) = c.get("flow").and_then(|v| v.as_str())
                    && !flow.is_empty()
                {
                    user["flow"] = json!(flow);
                }
                user
            })
            .collect();
        json!(users)
    } else {
        // Fallback: single user from uuid
        let uuid = settings.get("uuid").and_then(|v| v.as_str()).unwrap_or("");
        if uuid.is_empty() {
            json!([])
        } else {
            json!([{"uuid": uuid, "name": ""}])
        }
    }
}

/// Build sing-box TLS object with REALITY from neutral settings fields.
fn build_hysteria2_inbound(settings: &Value, tls: Option<&Value>) -> PanelResult<Value> {
    let users = password_clients_to_users(settings);
    let obfs_type = settings
        .get("obfs_type")
        .and_then(|v| v.as_str())
        .unwrap_or("none");
    let obfs_password = settings
        .get("obfs_password")
        .and_then(|v| v.as_str())
        .unwrap_or("");

    let mut tls_obj = build_singbox_server_tls(tls)?;
    tls_obj["alpn"] = json!(["h3"]);

    let mut inbound = json!({
        "type": "hysteria2",
        "tag": settings.get("tag").and_then(|v| v.as_str()).unwrap_or("hy2-in"),
        "listen": settings.get("listen").and_then(|v| v.as_str()).unwrap_or("::"),
        "listen_port": settings.get("port").and_then(|v| v.as_u64()).unwrap_or(443),
        "users": users,
        "tls": tls_obj,
        "up_mbps": settings.get("up_mbps").and_then(|v| v.as_u64()).unwrap_or(100),
        "down_mbps": settings.get("down_mbps").and_then(|v| v.as_u64()).unwrap_or(100),
    });

    if obfs_type != "none" && !obfs_password.is_empty() {
        inbound["obfs"] = json!({
            "type": obfs_type,
            "password": obfs_password,
        });
    }

    Ok(inbound)
}

fn build_anytls_inbound(settings: &Value, tls: Option<&Value>) -> PanelResult<Value> {
    let users = password_clients_to_users(settings);
    let mut inbound = json!({
        "type": "anytls",
        "tag": settings.get("tag").and_then(|v| v.as_str()).unwrap_or("anytls-in"),
        "listen": settings.get("listen").and_then(|v| v.as_str()).unwrap_or("::"),
        "listen_port": settings.get("port").and_then(|v| v.as_u64()).unwrap_or(443),
        "users": users,
        "tls": build_singbox_server_tls(tls)?,
    });

    if let Some(masquerade) = settings.get("masquerade").and_then(|v| v.as_str())
        && !masquerade.is_empty()
    {
        inbound["masquerade"] = json!(masquerade);
    }

    Ok(inbound)
}

/// Convert clients array with password auth to sing-box users array (name, password).
fn password_clients_to_users(settings: &Value) -> Value {
    if let Some(clients) = settings.get("clients").and_then(|v| v.as_array()) {
        let users: Vec<Value> = clients
            .iter()
            .map(|c| {
                json!({
                    "name": c.get("name").and_then(|v| v.as_str()).unwrap_or(""),
                    "password": c.get("password").and_then(|v| v.as_str()).unwrap_or(""),
                })
            })
            .collect();
        json!(users)
    } else {
        // Fallback: single user from settings.password
        let password = settings
            .get("password")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if password.is_empty() {
            json!([])
        } else {
            json!([{"name": "", "password": password}])
        }
    }
}

#[cfg(test)]
#[path = "singbox_tests.rs"]
mod tests;
