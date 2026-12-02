use super::*;

pub async fn list_relay_rules(
    State(state): State<Arc<AppState>>,
    axum::extract::Query(params): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> PaginatedResult<Value> {
    let mut query = relay_rule::Entity::find();

    if let Some(node_id) = params.get("node_id")
        && let Ok(id) = Uuid::parse_str(node_id)
    {
        query = query.filter(relay_rule::Column::NodeId.eq(id));
    }

    let (rules, total) =
        if let Some((page, per_page)) = crate::routes::common::parse_pagination(&params) {
            let total = query
                .clone()
                .count(&state.db)
                .await
                .map_err(ApiError::from)? as u64;
            let items = query
                .offset((page - 1) * per_page)
                .limit(per_page)
                .all(&state.db)
                .await
                .map_err(ApiError::from)?;
            (items, total)
        } else {
            let items = query.all(&state.db).await.map_err(ApiError::from)?;
            let total = items.len() as u64;
            (items, total)
        };

    let mut data = Vec::with_capacity(rules.len());
    for r in rules {
        let node_name = node::Entity::find_by_id(r.node_id)
            .one(&state.db)
            .await
            .map_err(ApiError::from)?
            .map(|n| n.name)
            .unwrap_or_default();

        let (exit_node_id, exit_node_name, exit_config_name) = if let Some(binding) =
            node_binding::Entity::find_by_id(r.exit_binding_id)
                .one(&state.db)
                .await
                .map_err(ApiError::from)?
        {
            let enode_name = node::Entity::find_by_id(binding.node_id)
                .one(&state.db)
                .await
                .map_err(ApiError::from)?
                .map(|n| n.name)
                .unwrap_or_default();
            let config_name = protocol_config::Entity::find_by_id(binding.protocol_config_id)
                .one(&state.db)
                .await
                .map_err(ApiError::from)?
                .map(|c| c.name)
                .unwrap_or_default();
            (binding.node_id, enode_name, config_name)
        } else {
            (Uuid::nil(), String::new(), String::new())
        };

        let mut obj = relay_rule_to_json(r);
        obj["node_name"] = json!(node_name);
        obj["exit_node_id"] = json!(exit_node_id);
        obj["exit_node_name"] = json!(exit_node_name);
        obj["exit_config_name"] = json!(exit_config_name);
        data.push(obj);
    }

    Ok(PaginatedResponse::new(data, total))
}

pub async fn library(State(state): State<Arc<AppState>>) -> ApiResult<Value> {
    let _ = state;
    let entries: Vec<Value> = RULE_SET_LIBRARY
        .iter()
        .map(|e| {
            json!({
                "name": e.0,
                "singbox_url": e.1,
                "singbox_format": e.2,
                "mihomo_url": e.3,
                "mihomo_behavior": e.4,
            })
        })
        .collect();
    Ok(ApiResponse::new(json!(entries)))
}
