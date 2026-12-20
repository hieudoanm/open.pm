use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Json;
use pm_core::{CreateTaskRequest, MoveTaskRequest, Result, Task, TaskListQuery, UpdateTaskRequest};
use pm_store::{activity, attachments, tasks};

use super::{attachments::remove_attachment_file, connection, not_found};
use crate::state::AppState;

pub async fn list(
    State(state): State<Arc<AppState>>,
    Query(query): Query<TaskListQuery>,
) -> Result<Json<Vec<Task>>> {
    let conn = connection(&state).await?;
    Ok(Json(tasks::list_tasks(&conn, &query)?))
}

pub async fn get(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> Result<Json<Task>> {
    let conn = connection(&state).await?;
    tasks::get_task(&conn, &id)?
        .map(Json)
        .ok_or_else(|| not_found("task"))
}

pub async fn create(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateTaskRequest>,
) -> Result<Json<Task>> {
    let conn = connection(&state).await?;
    let task = tasks::create_task(&conn, &request)?;
    activity::record_activity(
        &conn,
        Some(&task.project_id),
        Some(&task.id),
        task.reporter_id.as_deref(),
        "task.created",
        &format!("Created “{}”", task.title),
    )?;
    Ok(Json(task))
}

pub async fn update(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<UpdateTaskRequest>,
) -> Result<Json<Task>> {
    let conn = connection(&state).await?;
    let task = tasks::update_task(&conn, &id, &request)?.ok_or_else(|| not_found("task"))?;
    activity::record_activity(
        &conn,
        Some(&task.project_id),
        Some(&task.id),
        task.assignee_id.as_deref(),
        "task.updated",
        &format!("Updated “{}”", task.title),
    )?;
    Ok(Json(task))
}

pub async fn move_task(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<MoveTaskRequest>,
) -> Result<Json<Task>> {
    let conn = connection(&state).await?;
    let task = tasks::move_task(&conn, &id, &request.status, request.position)?
        .ok_or_else(|| not_found("task"))?;
    activity::record_activity(
        &conn,
        Some(&task.project_id),
        Some(&task.id),
        task.assignee_id.as_deref(),
        "task.moved",
        &format!(
            "Moved “{}” to {}",
            task.title,
            task.status.replace('_', " ")
        ),
    )?;
    Ok(Json(task))
}

pub async fn remove(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode> {
    let conn = connection(&state).await?;
    let task = tasks::get_task(&conn, &id)?.ok_or_else(|| not_found("task"))?;
    let files = attachments::list_attachments(&conn, &id)?;
    if !tasks::delete_task(&conn, &id)? {
        return Err(not_found("task"));
    }
    for file in files {
        remove_attachment_file(&state.data_dir, &file.storage_path).await;
    }
    activity::record_activity(
        &conn,
        Some(&task.project_id),
        None,
        task.assignee_id.as_deref(),
        "task.deleted",
        &format!("Deleted “{}”", task.title),
    )?;
    Ok(StatusCode::NO_CONTENT)
}
