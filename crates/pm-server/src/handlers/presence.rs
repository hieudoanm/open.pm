//! Realtime presence: in-memory heartbeat registry. Entries expire after 45
//! seconds without a heartbeat, so crashed tabs disappear on their own.

use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Json;
use pm_core::{PresenceEntry, PresenceHeartbeatRequest, Result};

use crate::auth::CurrentUser;
use crate::state::AppState;

pub async fn heartbeat(
    State(state): State<Arc<AppState>>,
    axum::Extension(current): axum::Extension<CurrentUser>,
    Json(request): Json<PresenceHeartbeatRequest>,
) -> Result<StatusCode> {
    state.presence.write().await.insert(
        current.0.id.clone(),
        PresenceEntry {
            user_id: current.0.id.clone(),
            user_name: current.0.name.clone(),
            member_id: current.0.member_id.clone(),
            view: request.view,
            seen_at: chrono::Utc::now().to_rfc3339(),
        },
    );
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list(
    State(state): State<Arc<AppState>>,
    Query(query): Query<std::collections::HashMap<String, String>>,
) -> Result<Json<Vec<PresenceEntry>>> {
    let view = query.get("view").cloned().unwrap_or_default();
    let registry = state.presence.read().await;
    let now = chrono::Utc::now();
    let entries = registry
        .values()
        .filter(|entry| {
            if !view.is_empty() && entry.view != view {
                return false;
            }
            chrono::DateTime::parse_from_rfc3339(&entry.seen_at)
                .map(|seen| (now - seen.with_timezone(&chrono::Utc)).num_seconds() < 45)
                .unwrap_or(false)
        })
        .cloned()
        .collect();
    Ok(Json(entries))
}
