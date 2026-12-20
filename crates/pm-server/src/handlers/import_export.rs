use std::sync::Arc;

use axum::extract::State;
use axum::response::Json;
use pm_core::{Result, WorkspaceExport};
use pm_store::import;

use super::connection;
use crate::auth::CurrentWorkspace;
use crate::state::AppState;

/// Restores a full workspace export into an empty database. Attachment file
/// bytes are not part of the export and must be copied into the data
/// directory separately.
pub async fn import_workspace(
    State(state): State<Arc<AppState>>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
    Json(export): Json<WorkspaceExport>,
) -> Result<Json<serde_json::Value>> {
    let conn = connection(&state).await?;
    import::import_workspace(&conn, &workspace.0, &export)?;
    pm_store::migrate::rebuild_search_index(&conn)?;
    Ok(Json(serde_json::json!({
        "imported": true,
        "projects": export.projects.len(),
        "tasks": export.tasks.len(),
    })))
}
