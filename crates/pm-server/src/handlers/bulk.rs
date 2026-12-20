use std::sync::Arc;

use axum::extract::State;
use axum::response::Json;
use pm_core::{AppError, BulkTaskUpdateRequest, Result, UpdateTaskRequest};
use pm_store::tasks;

use super::connection;
use crate::state::AppState;

/// Applies one partial update to many tasks atomically enough for self-hosted
/// use: each task is validated independently, and any failure aborts the
/// request with the per-task error. Returns the number of updated tasks.
pub async fn bulk_update(
    State(state): State<Arc<AppState>>,
    Json(request): Json<BulkTaskUpdateRequest>,
) -> Result<Json<serde_json::Value>> {
    if request.ids.is_empty() {
        return Err(AppError::BadRequest("ids must not be empty".into()));
    }
    if request.ids.len() > 200 {
        return Err(AppError::BadRequest(
            "bulk updates are limited to 200 tasks".into(),
        ));
    }
    let conn = connection(&state).await?;
    let mut updated = 0;
    for id in &request.ids {
        let partial = UpdateTaskRequest {
            project_id: None,
            title: None,
            description: None,
            status: request.status.clone(),
            priority: request.priority.clone(),
            kind: None,
            sprint_id: request.sprint_id.clone(),
            parent_id: None,
            assignee_id: request.assignee_id.clone(),
            reporter_id: None,
            estimate: None,
            position: None,
            start_date: None,
            due_date: None,
            labels: None,
            recurrence: None,
            cover_color: None,
        };
        match tasks::update_task(&conn, id, &partial)? {
            Some(_) => updated += 1,
            None => return Err(AppError::NotFound(format!("task {id} not found"))),
        }
    }
    Ok(Json(serde_json::json!({ "updated": updated })))
}
