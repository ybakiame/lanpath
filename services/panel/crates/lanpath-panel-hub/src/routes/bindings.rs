use axum::{
    extract::{Path, State},
    response::Json,
};
use lanpath_panel_db::entities::{
    certificate, node, node_binding, node_binding_group_binding, protocol_config,
};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter, QuerySelect, Set,
    TransactionTrait,
};
use serde_json::{Value, json};
use std::sync::Arc;
use uuid::Uuid;

use crate::response::{ApiError, ApiResponse, ApiResult, PaginatedResponse, PaginatedResult};
use crate::service::protocol::{UPDATE_TYPE_CONFIG, mark_pending};
use crate::state::AppState;
use lanpath_panel_common::CoreType;

async fn mark_binding_pending(
    tx: &sea_orm::DatabaseTransaction,
    node_id: Uuid,
) -> Result<(), ApiError> {
    mark_pending(tx, [node_id], CoreType::SingBox, UPDATE_TYPE_CONFIG)
        .await
        .map_err(|error| ApiError::from(anyhow::Error::from(error)))
}

async fn get_binding_group_ids(
    db: &sea_orm::DatabaseConnection,
    binding_id: Uuid,
) -> Result<Vec<Uuid>, sea_orm::DbErr> {
    let bindings = node_binding_group_binding::Entity::find()
        .filter(node_binding_group_binding::Column::NodeBindingId.eq(binding_id))
        .all(db)
        .await?;
    Ok(bindings.into_iter().map(|b| b.group_id).collect())
}

fn binding_to_json(b: node_binding::Model, group_ids: Vec<Uuid>) -> Value {
    json!({
        "id": b.id,
        "node_id": b.node_id,
        "protocol_config_id": b.protocol_config_id,
        "is_active": b.is_active,
        "override_settings": b.override_settings,
        "group_ids": group_ids,
    })
}

pub async fn list_bindings(
    State(state): State<Arc<AppState>>,
    axum::extract::Query(params): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> PaginatedResult<Value> {
    let mut query = node_binding::Entity::find();

    if let Some(node_id) = params.get("node_id")
        && let Ok(id) = Uuid::parse_str(node_id)
    {
        query = query.filter(node_binding::Column::NodeId.eq(id));
    }
    if let Some(config_id) = params.get("config_id")
        && let Ok(id) = Uuid::parse_str(config_id)
    {
        query = query.filter(node_binding::Column::ProtocolConfigId.eq(id));
    }

    let (bindings, total) =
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

    let mut data = Vec::with_capacity(bindings.len());
    for b in bindings {
        let group_ids = get_binding_group_ids(&state.db, b.id)
            .await
            .map_err(ApiError::from)?;
        data.push(binding_to_json(b, group_ids));
    }
    Ok(PaginatedResponse::new(data, total))
}

#[derive(serde::Deserialize)]
pub struct CreateBindingPayload {
    pub node_id: Uuid,
    pub protocol_config_id: Uuid,
    pub override_settings: Option<Value>,
    pub is_active: Option<bool>,
}

/// Validate a binding-level TLS override: managed certificates must belong
/// to the binding's node, and built-in ACME (domain) is sing-box only.
async fn validate_tls_override(
    db: &sea_orm::DatabaseConnection,
    node_id: Uuid,
    protocol_config_id: Uuid,
    override_settings: Option<&Value>,
) -> Result<(), ApiError> {
    let Some(tls) = override_settings.and_then(|o| o.get("tls_settings")) else {
        return Ok(());
    };

    if let Some(cert_id_raw) = tls.get("cert_id").and_then(|v| v.as_str()) {
        let cert_id = Uuid::parse_str(cert_id_raw)
            .map_err(|_| ApiError::bad_request("invalid_cert_id", "invalid cert id"))?;
        let cert = certificate::Entity::find_by_id(cert_id)
            .one(db)
            .await
            .map_err(ApiError::from)?
            .ok_or_else(|| ApiError::not_found("certificate not found"))?;
        if cert.node_id != node_id {
            return Err(ApiError::bad_request(
                "cert_node_mismatch",
                "certificate does not belong to the binding's node",
            ));
        }
    }

    let has_domain = tls
        .get("domain")
        .and_then(|v| v.as_str())
        .is_some_and(|s| !s.is_empty());
    if has_domain {
        let core_type = protocol_config::Entity::find_by_id(protocol_config_id)
            .one(db)
            .await
            .map_err(ApiError::from)?
            .map(|c| c.core_type)
            .unwrap_or_default();
        if core_type != "sing-box" {
            return Err(ApiError::bad_request(
                "acme_singbox_only",
                "built-in ACME is only available for sing-box protocols; use a managed certificate instead",
            ));
        }
    }

    Ok(())
}

pub async fn create_binding(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateBindingPayload>,
) -> ApiResult<Value> {
    let node_exists = node::Entity::find_by_id(payload.node_id)
        .one(&state.db)
        .await
        .map_err(ApiError::from)?
        .is_some();
    if !node_exists {
        return Err(ApiError::not_found("node not found"));
    }

    let config_exists = protocol_config::Entity::find_by_id(payload.protocol_config_id)
        .one(&state.db)
        .await
        .map_err(ApiError::from)?
        .is_some();
    if !config_exists {
        return Err(ApiError::not_found("protocol config not found"));
    }

    validate_tls_override(
        &state.db,
        payload.node_id,
        payload.protocol_config_id,
        payload.override_settings.as_ref(),
    )
    .await?;

    let active = node_binding::ActiveModel {
        id: Set(Uuid::new_v4()),
        node_id: Set(payload.node_id),
        protocol_config_id: Set(payload.protocol_config_id),
        override_settings: Set(payload.override_settings),
        is_active: Set(payload.is_active.unwrap_or(true)),
        created_at: Set(chrono::Utc::now().into()),
    };

    let tx = state.db.begin().await.map_err(ApiError::from)?;
    let inserted = active.insert(&tx).await.map_err(ApiError::from)?;
    if inserted.is_active {
        mark_binding_pending(&tx, inserted.node_id).await?;
    }
    tx.commit().await.map_err(ApiError::from)?;

    Ok(ApiResponse::new(binding_to_json(inserted, Vec::new())))
}

#[derive(serde::Deserialize, Default)]
pub struct UpdateBindingPayload {
    pub is_active: Option<bool>,
    pub override_settings: Option<Value>,
}

pub async fn update_binding(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdateBindingPayload>,
) -> ApiResult<Value> {
    let tx = state.db.begin().await.map_err(ApiError::from)?;
    let binding = node_binding::Entity::find_by_id(id)
        .one(&tx)
        .await
        .map_err(ApiError::from)?
        .ok_or_else(|| ApiError::not_found("binding not found"))?;

    let mut active: node_binding::ActiveModel = binding.clone().into();

    if let Some(is_active) = payload.is_active {
        active.is_active = Set(is_active);
    }
    if payload.override_settings.is_some() {
        validate_tls_override(
            &state.db,
            binding.node_id,
            binding.protocol_config_id,
            payload.override_settings.as_ref(),
        )
        .await?;
        active.override_settings = Set(payload.override_settings);
    }

    let updated = active.update(&tx).await.map_err(ApiError::from)?;
    if updated.is_active != binding.is_active
        || (updated.is_active && updated.override_settings != binding.override_settings)
    {
        mark_binding_pending(&tx, updated.node_id).await?;
    }
    tx.commit().await.map_err(ApiError::from)?;
    let group_ids = get_binding_group_ids(&state.db, updated.id)
        .await
        .map_err(ApiError::from)?;
    Ok(ApiResponse::new(binding_to_json(updated, group_ids)))
}

pub async fn delete_binding(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<axum::http::StatusCode, ApiError> {
    let tx = state.db.begin().await.map_err(ApiError::from)?;
    let binding = node_binding::Entity::find_by_id(id)
        .one(&tx)
        .await
        .map_err(ApiError::from)?
        .ok_or_else(|| ApiError::not_found("binding not found"))?;

    node_binding_group_binding::Entity::delete_many()
        .filter(node_binding_group_binding::Column::NodeBindingId.eq(id))
        .exec(&tx)
        .await
        .map_err(ApiError::from)?;
    let res = node_binding::Entity::delete_by_id(id)
        .exec(&tx)
        .await
        .map_err(ApiError::from)?;
    if res.rows_affected == 0 {
        return Err(ApiError::not_found("binding not found"));
    }
    if binding.is_active {
        mark_binding_pending(&tx, binding.node_id).await?;
    }
    tx.commit().await.map_err(ApiError::from)?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}
