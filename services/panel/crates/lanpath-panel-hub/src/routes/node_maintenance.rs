use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use lanpath_panel_common::{
    CoreType,
    release::{GitHubReleaseClient, parse_version},
};
use lanpath_panel_proto::{CoreCommand, CoreStop, HubMessage, core_command, hub_message};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    response::{ApiError, ApiResponse, ApiResult},
    state::AppState,
};

pub async fn agent_update(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> ApiResult<Value> {
    let current = state
        .agents
        .read()
        .await
        .get(&id)
        .and_then(|connection| parse_version(&connection.program_version).ok());
    let Some(current) = current else {
        return Ok(ApiResponse::new(json!({ "current": null })));
    };
    let current_text = current.to_string();
    let client = GitHubReleaseClient::new(&state.config.release_repo)
        .map_err(|error| ApiError::internal(error.to_string()))?;
    match client.latest_update(Some(&current_text)).await {
        Ok(release) => {
            let update_available = release.version > current;
            let command = update_available.then(|| {
                format!(
                    "sudo lanpath-panel upgrade agent --version v{} --repo {}",
                    release.version, state.config.release_repo
                )
            });
            Ok(ApiResponse::new(json!({
                "current": current,
                "latest": release.version,
                "update_available": update_available,
                "command": command,
            })))
        }
        Err(error) => {
            tracing::warn!("Agent update lookup failed: {error}");
            Ok(ApiResponse::new(json!({
                "current": current,
                "lookup_failed": true,
            })))
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoreAction {
    Apply,
    Stop,
}

pub async fn core_control(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
    Json(action): Json<CoreAction>,
) -> ApiResult<Value> {
    match action {
        CoreAction::Apply => {
            crate::service::protocol::push_node_config(&state, id, CoreType::SingBox, true, None)
                .await
                .map_err(|error| dispatch_error(error.to_string()))?
        }
        CoreAction::Stop => state
            .send_to_agent(
                id,
                HubMessage {
                    payload: Some(hub_message::Payload::CoreCmd(CoreCommand {
                        command: Some(core_command::Command::Stop(CoreStop {
                            core_type: lanpath_panel_proto::CoreType::SingBox as i32,
                        })),
                    })),
                },
            )
            .await
            .map_err(|error| dispatch_error(error.to_string()))?,
    }
    Ok(ApiResponse::new(json!({ "dispatched": true })))
}

fn dispatch_error(message: String) -> ApiError {
    ApiError::new(StatusCode::BAD_GATEWAY, "core_control_failed", message)
}
