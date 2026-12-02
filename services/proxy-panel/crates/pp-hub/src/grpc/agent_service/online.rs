use super::*;

pub(super) async fn handle_online_users(
    state: &AppState,
    agent_id: Uuid,
    report: OnlineUsersReport,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let now = chrono::Utc::now();

    // Load existing sessions for this node, keyed by (client_id, ip_address)
    let existing_sessions = client_online_session::Entity::find()
        .filter(client_online_session::Column::NodeId.eq(agent_id))
        .all(&state.db)
        .await?;
    let session_map: std::collections::HashMap<(Uuid, &str), &client_online_session::Model> =
        existing_sessions
            .iter()
            .map(|s| ((s.client_id, s.ip_address.as_str()), s))
            .collect();

    let mut reported_keys: std::collections::HashSet<(Uuid, String)> =
        std::collections::HashSet::new();
    let mut kept_session_ids: std::collections::HashSet<Uuid> = std::collections::HashSet::new();

    // Upsert sessions and activate on-hold clients on first connection
    let raws: Vec<String> = report.users.iter().map(|u| u.client_id.clone()).collect();
    let resolved = resolve_client_ids(&state.db, &raws).await;

    // Prefetch referenced clients once for on-hold activation checks.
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

    for user in &report.users {
        let Some(client_id) = resolved.get(&user.client_id).copied() else {
            continue;
        };

        // Skip duplicates of the same (client_id, ip_address) within one report
        if !reported_keys.insert((client_id, user.ip_address.clone())) {
            continue;
        }

        // Activate on-hold clients on first actual connection
        if let Some(c) = client_map.get(&client_id)
            && c.status == "on_hold"
        {
            let now = chrono::Utc::now();
            let expire_date = c
                .on_hold_expire_duration_secs
                .map(|secs| now + chrono::Duration::seconds(secs));

            let mut active: client::ActiveModel = c.clone().into();
            active.status = Set("active".to_string());
            active.expiry_date = Set(expire_date.map(|d| d.into()));
            active.updated_at = Set(now.into());
            if let Err(e) = active.update(&state.db).await {
                tracing::warn!("failed to activate on-hold client {}: {}", client_id, e);
            } else {
                tracing::info!("activated on-hold client {} on first connection", client_id);

                let _ = crate::service::webhook::trigger_event(
                    &state.db,
                    "client_activated",
                    &serde_json::json!({
                        "client_id": client_id,
                        "activated_at": now.to_rfc3339(),
                        "expire_date": expire_date.map(|d| d.to_rfc3339()),
                    }),
                )
                .await;
            }
        }

        let key = (client_id, user.ip_address.as_str());
        if let Some(session) = session_map.get(&key) {
            // Existing session: only refresh last_active_at, keep connected_at
            kept_session_ids.insert(session.id);
            let mut active: client_online_session::ActiveModel = (*session).clone().into();
            active.last_active_at = Set(now.into());
            if let Err(e) = active.update(&state.db).await {
                tracing::warn!("failed to refresh online session {}: {}", session.id, e);
            }
        } else {
            let active = client_online_session::ActiveModel {
                id: Set(Uuid::new_v4()),
                client_id: Set(client_id),
                node_id: Set(agent_id),
                ip_address: Set(user.ip_address.clone()),
                inbound_tag: Set(if user.inbound_tag.is_empty() {
                    None
                } else {
                    Some(user.inbound_tag.clone())
                }),
                connected_at: Set(chrono::DateTime::from_timestamp(report.timestamp, 0)
                    .unwrap_or_else(chrono::Utc::now)
                    .into()),
                last_active_at: Set(now.into()),
            };
            match active.insert(&state.db).await {
                Ok(model) => {
                    kept_session_ids.insert(model.id);
                }
                Err(e) => {
                    tracing::warn!("failed to insert online session: {}", e);
                }
            }
        }
    }

    // Remove sessions that were not reported in this round
    let mut delete = client_online_session::Entity::delete_many()
        .filter(client_online_session::Column::NodeId.eq(agent_id));
    if !kept_session_ids.is_empty() {
        delete = delete.filter(client_online_session::Column::Id.is_not_in(kept_session_ids));
    }
    delete.exec(&state.db).await?;

    tracing::debug!(
        "online users report from {}: {} users",
        agent_id,
        report.users.len()
    );
    Ok(())
}
