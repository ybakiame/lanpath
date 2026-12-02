use super::*;

pub(super) fn build_singbox_reality_tls(settings: &Value, _tls: Option<&Value>) -> Option<Value> {
    let dest = settings
        .get("reality_dest")
        .and_then(|v| v.as_str())
        .or_else(|| settings.get("dest").and_then(|v| v.as_str()))?;
    if dest.is_empty() {
        return None;
    }
    let private_key = settings
        .get("reality_private_key")
        .and_then(|v| v.as_str())
        .or_else(|| settings.get("private_key").and_then(|v| v.as_str()))?;
    if private_key.is_empty() {
        return None;
    }

    // Parse dest into server and port
    let (server, server_port) = if let Some((host, port_str)) = dest.rsplit_once(':') {
        let port = port_str.parse::<u64>().unwrap_or(443);
        (host.to_string(), port)
    } else {
        (dest.to_string(), 443)
    };

    let server_name = lanpath_panel_common::settings_helper::first_server_name(settings)
        .unwrap_or_else(|| server.clone());

    let short_ids: Vec<String> = lanpath_panel_common::settings_helper::first_short_id(settings)
        .map(|id| vec![id])
        .unwrap_or_else(|| {
            settings
                .get("reality_short_id")
                .or_else(|| settings.get("short_id"))
                .and_then(|v| v.as_str())
                .map(|s| {
                    s.split(',')
                        .map(|x| x.trim().to_string())
                        .filter(|x| !x.is_empty())
                        .collect()
                })
                .unwrap_or_default()
        });

    let tls_obj = json!({
        "enabled": true,
        "server_name": server_name,
        "reality": {
            "enabled": true,
            "handshake": {
                "server": server,
                "server_port": server_port,
            },
            "private_key": private_key,
            "short_id": if short_ids.is_empty() { json!([""]) } else { json!(short_ids) },
        }
    });

    Some(tls_obj)
}

pub(super) fn build_singbox_server_tls(tls: Option<&Value>) -> PanelResult<Value> {
    let tls = tls.ok_or_else(|| PanelError::Validation("TLS configuration is required".into()))?;

    // Managed certificate issued by the agent's built-in ACME client; the
    // unified certs dir sits next to sing-box's working directory.
    let managed = tls
        .get("managed_domain")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if !managed.is_empty() {
        return Ok(json!({
            "enabled": true,
            "certificate_path": format!("certs/{0}.crt", managed),
            "key_path": format!("certs/{0}.key", managed),
        }));
    }

    // User-provided certificate files
    let cert_file = tls.get("certFile").and_then(|v| v.as_str()).unwrap_or("");
    let key_file = tls.get("keyFile").and_then(|v| v.as_str()).unwrap_or("");
    if !cert_file.is_empty() && !key_file.is_empty() {
        return Ok(json!({
            "enabled": true,
            "certificate_path": cert_file,
            "key_path": key_file,
        }));
    }

    // ACME automatic certificate
    let domain = tls.get("domain").and_then(|v| v.as_str()).unwrap_or("");
    if !domain.is_empty() {
        return Ok(json!({
            "enabled": true,
            "acme": {
                "domain": [domain],
                "data_directory": "acme",
            },
        }));
    }

    Err(PanelError::Validation(
        "TLS requires certFile+keyFile or a domain for ACME".into(),
    ))
}
