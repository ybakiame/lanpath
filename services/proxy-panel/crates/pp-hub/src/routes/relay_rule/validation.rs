use super::*;

pub(super) async fn validate_relay_payload(
    db: &sea_orm::DatabaseConnection,
    node_id: Uuid,
    exit_binding_id: Uuid,
    match_type: &str,
    match_config: &Value,
) -> Result<(), ApiError> {
    // Node must exist
    let entry_node = node::Entity::find_by_id(node_id)
        .one(db)
        .await
        .map_err(ApiError::from)?
        .ok_or_else(|| ApiError::not_found("node not found"))?;
    let _ = entry_node; // unused but confirms existence

    // Exit binding must exist
    let exit_binding = node_binding::Entity::find_by_id(exit_binding_id)
        .one(db)
        .await
        .map_err(ApiError::from)?
        .ok_or_else(|| ApiError::not_found("exit binding not found"))?;

    // No self-relay
    if exit_binding.node_id == node_id {
        return Err(ApiError::bad_request(
            "self_relay",
            "exit binding belongs to the same node as the entry node",
        ));
    }

    // Exit binding's protocol config must be a supported relay core+protocol
    let pc = protocol_config::Entity::find_by_id(exit_binding.protocol_config_id)
        .one(db)
        .await
        .map_err(ApiError::from)?
        .ok_or_else(|| {
            ApiError::bad_request(
                "protocol_config_missing",
                "exit binding's protocol config not found",
            )
        })?;

    if pc.core_type != "sing-box" && pc.core_type != "mihomo" {
        return Err(ApiError::bad_request(
            "unsupported_core",
            "exit binding core type must be sing-box or mihomo",
        ));
    }
    if pc.protocol_type != "vless_reality"
        && pc.protocol_type != "hysteria2"
        && pc.protocol_type != "anytls"
    {
        return Err(ApiError::bad_request(
            "unsupported_protocol",
            "exit binding protocol type must be vless_reality, hysteria2, or anytls",
        ));
    }

    // Validate match_type and match_config
    match match_type {
        "inline" => {
            let domains = match_config
                .get("domains")
                .and_then(|v| v.as_array())
                .map(|a| a.len())
                .unwrap_or(0);
            let domain_suffixes = match_config
                .get("domain_suffixes")
                .and_then(|v| v.as_array())
                .map(|a| a.len())
                .unwrap_or(0);
            if domains + domain_suffixes == 0 {
                return Err(ApiError::bad_request(
                    "invalid_match_config",
                    "inline match_config must contain at least one entry in 'domains' or 'domain_suffixes'",
                ));
            }
        }
        "rule_set" => {
            if let Some(library_name) = match_config.get("library").and_then(|v| v.as_str()) {
                if library_lookup(library_name).is_none() {
                    return Err(ApiError::bad_request(
                        "unknown_rule_set_library",
                        format!("unknown library rule set: {}", library_name),
                    ));
                }
            } else if let Some(custom) = match_config.get("custom") {
                let sb_url = custom
                    .get("singbox")
                    .and_then(|v| v.get("url"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let mh_url = custom
                    .get("mihomo")
                    .and_then(|v| v.get("url"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if sb_url.is_empty() || mh_url.is_empty() {
                    return Err(ApiError::bad_request(
                        "invalid_custom_rule_set",
                        "custom rule_set must have non-empty singbox.url and mihomo.url",
                    ));
                }
            } else {
                return Err(ApiError::bad_request(
                    "invalid_match_config",
                    "rule_set match_config must have 'library' or 'custom'",
                ));
            }
        }
        _ => {
            return Err(ApiError::bad_request(
                "invalid_match_type",
                "match_type must be 'inline' or 'rule_set'",
            ));
        }
    }

    Ok(())
}
