use super::*;

/// Push updated configs to all nodes that have active bindings.
///
/// Note: client_ids is not used for filtering because config push updates
/// inbound configurations (protocol/port/TLS), not client credentials.
/// Client access control is handled at subscription generation time based
/// on client status (active/limited/expired).
pub(super) async fn push_updated_configs_for_clients(
    state: &Arc<AppState>,
    _client_ids: &HashSet<Uuid>,
) -> Result<(), PanelError> {
    let bindings = node_binding::Entity::find()
        .filter(node_binding::Column::IsActive.eq(true))
        .all(&state.db)
        .await?;

    let mut node_ids = HashSet::new();
    for binding in bindings {
        node_ids.insert(binding.node_id);
    }

    for node_id in node_ids {
        push_config_for_core(state, node_id, pp_common::CoreType::SingBox).await;
        push_config_for_core(state, node_id, pp_common::CoreType::Mihomo).await;
    }

    Ok(())
}

/// Generate and push config for a specific core type, but only if the node
/// has active bindings for that core type (avoids pushing empty configs).
async fn push_config_for_core(
    state: &Arc<AppState>,
    node_id: Uuid,
    core_type: pp_common::CoreType,
) {
    // First check if there are any bindings that target this core type on this node
    let has_bindings = match check_bindings_for_core(&state.db, node_id, core_type).await {
        Ok(true) => true,
        _ => return,
    };

    if !has_bindings {
        return;
    }

    match crate::service::protocol::generate_node_config(&state.db, node_id, core_type).await {
        Ok((config, core_version)) => {
            // Verify the generated config has inbounds (the core needs at least one)
            let has_inbounds = config
                .get("inbounds")
                .and_then(|v| v.as_array())
                .map(|a| !a.is_empty())
                .unwrap_or(false);
            if !has_inbounds {
                return;
            }

            let config_str = match serde_json::to_string(&config) {
                Ok(s) => s,
                Err(e) => {
                    tracing::warn!("failed to serialize config for node {}: {}", node_id, e);
                    return;
                }
            };

            let build_id = crate::service::protocol::core_build_id_of(
                &state.db,
                core_type,
                core_version.as_deref(),
            )
            .await;
            let version = crate::service::protocol::push_version_of(&config_str, &build_id);
            let core_name = core_type.to_string();
            if state
                .agent_config_version(&node_id, &core_name)
                .await
                .as_deref()
                == Some(version.as_str())
            {
                return;
            }

            let proto_core = match core_type {
                pp_common::CoreType::SingBox => pp_proto::CoreType::SingBox,
                pp_common::CoreType::Mihomo => pp_proto::CoreType::Mihomo,
            };

            let message = pp_proto::HubMessage {
                payload: Some(pp_proto::hub_message::Payload::ConfigPush(
                    pp_proto::ConfigPush {
                        config_json: config_str,
                        target_core: proto_core as i32,
                        restart_required: false,
                        config_version: version.clone(),
                        core_version: core_version.unwrap_or_default(),
                        core_build_id: build_id,
                    },
                )),
            };

            match state.send_to_agent(node_id, message).await {
                Ok(()) => {
                    state
                        .set_agent_config_version(&node_id, &core_name, version)
                        .await;
                    if let Err(e) =
                        crate::service::protocol::clear_pending(&state.db, node_id, core_type).await
                    {
                        tracing::warn!("failed to clear pending for node {}: {}", node_id, e);
                    }
                }
                Err(e) => {
                    tracing::warn!(
                        "failed to push {:?} config to node {}: {}",
                        core_type,
                        node_id,
                        e
                    );
                }
            }
        }
        Err(e) => {
            tracing::warn!(
                "failed to generate {:?} config for node {}: {}",
                core_type,
                node_id,
                e
            );
        }
    }
}

/// Check if a node has active bindings for a specific core type.
pub(super) async fn check_bindings_for_core(
    db: &DatabaseConnection,
    node_id: Uuid,
    core_type: pp_common::CoreType,
) -> Result<bool, PanelError> {
    let bindings = node_binding::Entity::find()
        .filter(node_binding::Column::NodeId.eq(node_id))
        .filter(node_binding::Column::IsActive.eq(true))
        .all(db)
        .await?;

    for binding in bindings {
        let config = protocol_config::Entity::find_by_id(binding.protocol_config_id)
            .one(db)
            .await?
            .map(|c| c.core_type)
            .unwrap_or_default();

        let binding_core = match config.as_str() {
            "sing-box" | "singbox" => pp_common::CoreType::SingBox,
            "mihomo" => pp_common::CoreType::Mihomo,
            _ => pp_common::CoreType::SingBox,
        };

        if binding_core == core_type {
            return Ok(true);
        }
    }

    Ok(false)
}
