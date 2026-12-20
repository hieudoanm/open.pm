use std::sync::Arc;

use axum::extract::State;
use axum::response::Json;
use pm_core::{DashboardLayout, Result, UpdateDashboardLayoutRequest};

use super::connection;
use crate::auth::{CurrentUser, CurrentWorkspace};
use crate::state::AppState;

pub async fn get(
    State(state): State<Arc<AppState>>,
    axum::Extension(current): axum::Extension<CurrentUser>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
) -> Result<Json<serde_json::Value>> {
    let conn = connection(&state).await?;
    let layout = pm_store::layouts::get_layout(&conn, &current.0.id, &workspace.0)?;
    Ok(Json(match layout {
        Some(layout) => {
            serde_json::json!({ "layout": layout.layout, "updated_at": layout.updated_at })
        }
        None => serde_json::json!({ "layout": null }),
    }))
}

pub async fn put(
    State(state): State<Arc<AppState>>,
    axum::Extension(current): axum::Extension<CurrentUser>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
    Json(request): Json<UpdateDashboardLayoutRequest>,
) -> Result<Json<DashboardLayout>> {
    let conn = connection(&state).await?;
    Ok(Json(pm_store::layouts::put_layout(
        &conn,
        &current.0.id,
        &workspace.0,
        &request.layout,
    )?))
}
