use pp_common::{PanelError, PanelResult, ProtocolType};
use serde_json::Value;

use crate::generator::ProxyNode;

/// Validate a generated sing-box config against the official JSON Schema.
/// Maps schema errors into `PanelError::Subscription`.
fn validate(config: &Value) -> PanelResult<()> {
    pp_config::validate_singbox_config(config)
        .map_err(|e| PanelError::Subscription(format!("sing-box schema: {e}")))
}

/// Protocols supported by the sing-box subscription generator.
fn is_supported(protocol: ProtocolType) -> bool {
    matches!(
        protocol,
        ProtocolType::VlessReality | ProtocolType::Hysteria2 | ProtocolType::Anytls
    )
}

/// Generate sing-box JSON subscription with outbounds array.
/// `base_config` is raw JSON template text. Supported placeholders:
///   - `<OUTBOUND_REPLACE>`  -> JSON array of generated node outbounds (spliced)
///   - `<NODE_REPLACE>`     -> JSON array of node names
///
/// Three paths:
///
///   (a) **Template path** — `base_config` contains `<OUTBOUND_REPLACE>` or
///       `<NODE_REPLACE>`:
///       Placeholders are replaced via `render_template`; generated node
///       outbounds fill `<OUTBOUND_REPLACE>`. The template must declare its
///       own selector groups / direct outbound.
///
///   (b) **Merge path** — `base_config` is plain JSON without placeholders:
///       Each generated node outbound is **appended** to
///       `base["outbounds"]` (the array is created if missing).  Base-defined
///       outbounds (direct, selectors, etc.) are preserved intact.  This
///       matches the clash.rs merge convention.
///
///   (c) **Default minimal path** — no `base_config`:
///       outbounds = node outbounds only.  When there are zero supported
///       nodes a minimal `direct` outbound is emitted so the config still
///       passes schema validation.
///
/// All three paths validate the final config against the sing-box JSON schema.
pub fn generate(nodes: &[ProxyNode], base_config: Option<&str>) -> PanelResult<String> {
    let supported: Vec<&ProxyNode> = nodes.iter().filter(|n| is_supported(n.protocol)).collect();

    let node_outbounds: Vec<_> = supported
        .iter()
        .map(|n| build_outbound(n))
        .collect::<Result<Vec<_>, _>>()?;

    let node_names: Vec<String> = supported.iter().map(|n| n.name.clone()).collect();

    // (a) Template path — placeholders present
    if let Some(base) = base_config
        && (base.contains("<OUTBOUND_REPLACE>") || base.contains("<NODE_REPLACE>"))
    {
        let rendered = render_template(base.to_string(), &node_outbounds, &node_names)?;
        validate(&rendered)?;
        return Ok(serde_json::to_string_pretty(&rendered)?);
    }

    // (b) Merge path — plain JSON base without placeholders
    if let Some(base) = base_config {
        let mut config: Value = serde_json::from_str(base).map_err(|e| {
            PanelError::Subscription(format!("failed to parse sing-box template json: {e}"))
        })?;
        // Append each node outbound to the existing outbounds array.
        // If the field is missing or not an array, create a new one.
        match config.get_mut("outbounds") {
            Some(Value::Array(arr)) => {
                arr.extend(node_outbounds);
            }
            _ => {
                config["outbounds"] = Value::Array(node_outbounds);
            }
        }
        validate(&config)?;
        return Ok(serde_json::to_string_pretty(&config)?);
    }

    // (c) Default minimal path — no base config
    let outbounds = if node_outbounds.is_empty() {
        // A valid sing-box config needs at least one outbound.
        vec![serde_json::json!({"type": "direct", "tag": "direct"})]
    } else {
        node_outbounds
    };
    let mut config = serde_json::json!({ "outbounds": [] });
    config["outbounds"] = Value::Array(outbounds);
    validate(&config)?;
    Ok(serde_json::to_string_pretty(&config)?)
}

fn render_template(
    base_str: String,
    outbounds: &[Value],
    node_names: &[String],
) -> PanelResult<Value> {
    let outbounds_json = serde_json::to_string(&outbounds)?;
    let names_json = serde_json::to_string(&node_names)?;

    // Splice array elements into the template's array position: strip the
    // outer brackets so `<OUTBOUND_REPLACE>` inside `[ ... ]` expands inline,
    // avoiding double-nested arrays (e.g. `[[{...},{...}], {"type":"direct"}]`).
    let outbounds_inner = outbounds_json
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(&outbounds_json);
    let names_inner = names_json
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(&names_json);

    let rendered = splice_placeholder(base_str, "\"<OUTBOUND_REPLACE>\"", outbounds_inner);
    let rendered = splice_placeholder(rendered, "\"<NODE_REPLACE>\"", names_inner);

    serde_json::from_str(&rendered).map_err(|e| {
        PanelError::Subscription(format!("failed to render subscription template: {e}"))
    })
}

/// Replace a quoted JSON placeholder with spliced array elements.
/// When `inner` is empty (no elements), remove the placeholder together with
/// any adjacent comma to avoid invalid JSON like `[ , {...} ]`.
fn splice_placeholder(template: String, quoted_marker: &str, inner: &str) -> String {
    if inner.trim().is_empty() {
        template
            .replace(&format!("{}, ", quoted_marker), "")
            .replace(&format!("{},", quoted_marker), "")
            .replace(&format!(", {}", quoted_marker), "")
            .replace(&format!(",{}", quoted_marker), "")
            .replace(quoted_marker, "null")
    } else {
        template.replace(quoted_marker, inner)
    }
}

fn build_outbound(node: &ProxyNode) -> Result<Value, PanelError> {
    match node.protocol {
        ProtocolType::VlessReality => build_vless_reality_outbound(node),
        ProtocolType::Hysteria2 => build_hysteria2_outbound(node),
        ProtocolType::Anytls => build_anytls_outbound(node),
        ProtocolType::VlessXhttp => Err(PanelError::Subscription(
            "sing-box does not support the vless xhttp transport".into(),
        )),
    }
}

fn build_vless_reality_outbound(node: &ProxyNode) -> Result<Value, PanelError> {
    let uuid = pp_common::settings_helper::client_uuid(&node.settings)
        .ok_or_else(|| PanelError::Subscription("missing vless uuid".into()))?;

    let flow = node
        .settings
        .get("flow")
        .and_then(|v| v.as_str())
        .unwrap_or("");

    let network = node
        .settings
        .get("network")
        .and_then(|v| v.as_str())
        .unwrap_or("tcp");

    let mut outbound = serde_json::json!({
        "type": "vless",
        "tag": node.name,
        "server": node.server,
        "server_port": node.port,
        "uuid": uuid,
        "packet_encoding": "xudp",
    });

    if !flow.is_empty() {
        outbound["flow"] = serde_json::json!(flow);
    }

    if network != "tcp" {
        outbound["transport"] = serde_json::json!({
            "type": network,
        });
        if let Some(path) = node.settings.get("path").and_then(|v| v.as_str()) {
            outbound["transport"]["path"] = serde_json::json!(path);
        }
        if let Some(host) = node.settings.get("host").and_then(|v| v.as_str()) {
            outbound["transport"]["host"] = serde_json::json!(host);
        }
    }

    let public_key = node
        .settings
        .get("public_key")
        .and_then(|v| v.as_str())
        .ok_or_else(|| PanelError::Subscription("missing REALITY public_key".into()))?;
    if public_key.is_empty() {
        return Err(PanelError::Subscription(
            "missing REALITY public_key".into(),
        ));
    }
    let server_name =
        pp_common::settings_helper::first_server_name(&node.settings).unwrap_or_default();
    let short_id = pp_common::settings_helper::first_short_id(&node.settings).unwrap_or_default();
    let spider_x = node
        .settings
        .get("spider_x")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let fingerprint = node
        .settings
        .get("fingerprint")
        .and_then(|v| v.as_str())
        .unwrap_or("chrome");

    let mut reality = serde_json::json!({
        "enabled": true,
        "public_key": public_key,
        "short_id": short_id,
    });
    if !spider_x.is_empty() {
        reality["spider_x"] = serde_json::json!(spider_x);
    }

    outbound["tls"] = serde_json::json!({
        "enabled": true,
        "server_name": server_name,
        "utls": {
            "enabled": true,
            "fingerprint": fingerprint,
        },
        "reality": reality,
    });

    Ok(outbound)
}

fn build_hysteria2_outbound(node: &ProxyNode) -> Result<Value, PanelError> {
    let password = pp_common::settings_helper::client_password(&node.settings)
        .ok_or_else(|| PanelError::Subscription("missing hysteria2 password".into()))?;

    let server_name = node
        .tls
        .as_ref()
        .and_then(|t| t.get("serverName"))
        .and_then(|v| v.as_str())
        .or_else(|| node.settings.get("sni").and_then(|v| v.as_str()))
        .unwrap_or("")
        .to_string();

    let skip_verify = node
        .settings
        .get("skip_cert_verify")
        .and_then(|v| v.as_bool())
        .unwrap_or(!pp_common::settings_helper::tls_has_real_certificate(
            node.tls.as_ref(),
        ));

    let mut outbound = serde_json::json!({
        "type": "hysteria2",
        "tag": node.name,
        "server": node.server,
        "server_port": node.port,
        "password": password,
        "tls": {
            "enabled": true,
            "server_name": server_name,
            "insecure": skip_verify,
            "alpn": ["h3"],
        },
    });

    if let Some(up) = node.settings.get("up_mbps").and_then(|v| v.as_u64()) {
        outbound["up_mbps"] = serde_json::json!(up);
    }
    if let Some(down) = node.settings.get("down_mbps").and_then(|v| v.as_u64()) {
        outbound["down_mbps"] = serde_json::json!(down);
    }
    if let Some(obfs_type) = node.settings.get("obfs_type").and_then(|v| v.as_str())
        && obfs_type != "none"
        && let Some(obfs_password) = node.settings.get("obfs_password").and_then(|v| v.as_str())
    {
        outbound["obfs"] = serde_json::json!({
            "type": obfs_type,
            "password": obfs_password,
        });
    }

    Ok(outbound)
}

fn build_anytls_outbound(node: &ProxyNode) -> Result<Value, PanelError> {
    let password = pp_common::settings_helper::client_password(&node.settings)
        .ok_or_else(|| PanelError::Subscription("missing anytls password".into()))?;

    let server_name = node
        .tls
        .as_ref()
        .and_then(|t| t.get("serverName"))
        .and_then(|v| v.as_str())
        .or_else(|| node.settings.get("sni").and_then(|v| v.as_str()))
        .unwrap_or("")
        .to_string();

    let skip_verify = node
        .settings
        .get("skip_cert_verify")
        .and_then(|v| v.as_bool())
        .unwrap_or(!pp_common::settings_helper::tls_has_real_certificate(
            node.tls.as_ref(),
        ));

    Ok(serde_json::json!({
        "type": "anytls",
        "tag": node.name,
        "server": node.server,
        "server_port": node.port,
        "password": password,
        "tls": {
            "enabled": true,
            "server_name": server_name,
            "insecure": skip_verify,
        },
    }))
}

#[cfg(test)]
#[path = "singbox_tests.rs"]
mod tests;
