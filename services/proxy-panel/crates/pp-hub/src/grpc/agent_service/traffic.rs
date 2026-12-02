use super::*;

pub(super) async fn handle_traffic(
    state: &AppState,
    agent_id: Uuid,
    traffic: TrafficReport,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    tracing::debug!(
        "traffic report from {}: {} inbounds, {} users",
        agent_id,
        traffic.inbounds.len(),
        traffic.users.len()
    );

    let hour = chrono::Utc::now()
        .with_minute(0)
        .and_then(|d| d.with_second(0))
        .and_then(|d| d.with_nanosecond(0))
        .unwrap_or_else(chrono::Utc::now);

    // Look up the node to get its usage_coefficient (traffic rate multiplier)
    let node_model = node::Entity::find_by_id(agent_id).one(&state.db).await?;
    let rate = node_model
        .as_ref()
        .map(|n| n.usage_coefficient)
        .unwrap_or(1.0);

    // 1. Persist per-inbound traffic to traffic_records (hourly aggregated
    // upsert), resolving each reported tag back to its protocol config.
    if !traffic.inbounds.is_empty() {
        let tag_map = inbound_tag_map(state, agent_id).await;

        for inbound in &traffic.inbounds {
            let protocol_config_id = tag_map.get(inbound.tag.as_str()).copied();

            let mut query = traffic_record::Entity::find()
                .filter(traffic_record::Column::NodeId.eq(agent_id))
                .filter(traffic_record::Column::ClientId.is_null())
                .filter(traffic_record::Column::HourBucket.eq(hour));
            query = match protocol_config_id {
                Some(id) => query.filter(traffic_record::Column::ProtocolConfigId.eq(id)),
                None => query.filter(traffic_record::Column::ProtocolConfigId.is_null()),
            };
            let existing = query.one(&state.db).await?;

            if let Some(record) = existing {
                let mut active: traffic_record::ActiveModel = record.into();
                active.upload_bytes = Set(active.upload_bytes.as_ref() + inbound.upload_bytes);
                active.download_bytes =
                    Set(active.download_bytes.as_ref() + inbound.download_bytes);
                if let Err(e) = active.update(&state.db).await {
                    tracing::warn!("failed to update inbound traffic record: {}", e);
                }
            } else {
                let active = traffic_record::ActiveModel {
                    id: Set(Uuid::new_v4()),
                    node_id: Set(Some(agent_id)),
                    protocol_config_id: Set(protocol_config_id),
                    client_id: Set(None),
                    hour_bucket: Set(hour.into()),
                    upload_bytes: Set(inbound.upload_bytes),
                    download_bytes: Set(inbound.download_bytes),
                    created_at: Set(chrono::Utc::now().into()),
                };
                if let Err(e) = active.insert(&state.db).await {
                    tracing::warn!("failed to insert inbound traffic record: {}", e);
                }
            }
        }
    }

    // 2. Persist user-level traffic to node_user_usage_records and update client stats
    let raws: Vec<String> = traffic.users.iter().map(|u| u.client_id.clone()).collect();
    let resolved = resolve_client_ids(&state.db, &raws).await;

    // Prefetch every referenced client once to avoid per-user lookups.
    let client_ids: Vec<Uuid> = resolved.values().copied().collect();
    let client_map: std::collections::HashMap<Uuid, client::Model> = if client_ids.is_empty() {
        std::collections::HashMap::new()
    } else {
        client::Entity::find()
            .filter(client::Column::Id.is_in(client_ids))
            .all(&state.db)
            .await?
            .into_iter()
            .map(|c| (c.id, c))
            .collect()
    };

    for user in &traffic.users {
        let Some(client_id) = resolved.get(&user.client_id).copied() else {
            continue;
        };

        // Apply rate multiplier: counted bytes = real bytes × rate
        let counted_upload = (user.upload_bytes as f32 * rate) as i64;
        let counted_download = (user.download_bytes as f32 * rate) as i64;

        // Upsert node_user_usage_records
        let existing = node_user_usage_record::Entity::find()
            .filter(node_user_usage_record::Column::NodeId.eq(agent_id))
            .filter(node_user_usage_record::Column::ClientId.eq(client_id))
            .filter(node_user_usage_record::Column::HourBucket.eq(hour))
            .one(&state.db)
            .await?;

        if let Some(record) = existing {
            let mut active: node_user_usage_record::ActiveModel = record.into();
            active.upload_bytes = Set(active.upload_bytes.as_ref() + counted_upload);
            active.download_bytes = Set(active.download_bytes.as_ref() + counted_download);
            if let Err(e) = active.update(&state.db).await {
                tracing::warn!("failed to update node_user_usage record: {}", e);
            }
        } else {
            let active = node_user_usage_record::ActiveModel {
                id: Set(Uuid::new_v4()),
                node_id: Set(agent_id),
                client_id: Set(client_id),
                hour_bucket: Set(hour.into()),
                upload_bytes: Set(counted_upload),
                download_bytes: Set(counted_download),
                rate: Set(rate),
                created_at: Set(chrono::Utc::now().into()),
            };
            if let Err(e) = active.insert(&state.db).await {
                tracing::warn!("failed to insert node_user_usage record: {}", e);
            }
        }

        // Update client's traffic_used_bytes (using rate-adjusted values)
        if let Some(c) = client_map.get(&client_id) {
            // Skip on_hold clients — their traffic shouldn't count until activated
            if c.status == "on_hold" {
                continue;
            }
            let prev_used = c.traffic_used_bytes;
            let mut active: client::ActiveModel = c.clone().into();
            active.traffic_used_bytes = Set(prev_used + counted_upload + counted_download);
            if let Err(e) = active.update(&state.db).await {
                tracing::warn!("failed to update client traffic: {}", e);
            }
        }
    }

    Ok(())
}

/// Map inbound tags (`{name}-{id}`) reported by agents back to their
/// protocol config IDs for this node's bindings. Tags that don't resolve
/// (e.g. synthetic core-level tags) are kept with a NULL protocol_config_id.
async fn inbound_tag_map(
    state: &AppState,
    agent_id: Uuid,
) -> std::collections::HashMap<String, Uuid> {
    let bindings = match node_binding::Entity::find()
        .filter(node_binding::Column::NodeId.eq(agent_id))
        .all(&state.db)
        .await
    {
        Ok(b) => b,
        Err(e) => {
            tracing::warn!("failed to load bindings for tag resolution: {}", e);
            return std::collections::HashMap::new();
        }
    };
    let config_ids: Vec<Uuid> = bindings.iter().map(|b| b.protocol_config_id).collect();
    if config_ids.is_empty() {
        return std::collections::HashMap::new();
    }

    match protocol_config::Entity::find()
        .filter(protocol_config::Column::Id.is_in(config_ids))
        .all(&state.db)
        .await
    {
        Ok(configs) => configs
            .into_iter()
            .map(|c| (format!("{}-{}", c.name, c.id), c.id))
            .collect(),
        Err(e) => {
            tracing::warn!("failed to load protocol configs for tag resolution: {}", e);
            std::collections::HashMap::new()
        }
    }
}
