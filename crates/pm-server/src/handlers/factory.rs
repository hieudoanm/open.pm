//! Agent-facing software-factory endpoints. These routes provide a compact,
//! machine-readable operating contract on top of the normal task APIs.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::response::Json;
use pm_core::{
    FactoryAdvanceRequest, FactoryAdvanceResponse, FactoryBoard, FactoryClaimResponse,
    FactoryEvent, FactoryFailureRequest, FactoryFailureResponse, FactoryHeartbeatRequest,
    FactoryMetrics, FactoryRequeueRequest, FactoryRequeueResponse, FactoryRun, FactoryTaskBrief,
    Result,
};

use super::{connection, not_found};
use crate::auth::{CurrentUser, CurrentWorkspace};
use crate::state::AppState;

pub async fn board(
    State(state): State<Arc<AppState>>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
    Path(id_or_key): Path<String>,
) -> Result<Json<FactoryBoard>> {
    let conn = connection(&state).await?;
    pm_store::factory::board(&conn, &workspace.0, &id_or_key)?
        .map(Json)
        .ok_or_else(|| not_found("project"))
}

pub async fn claim(
    State(state): State<Arc<AppState>>,
    axum::Extension(current): axum::Extension<CurrentUser>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
    Path(id_or_key): Path<String>,
) -> Result<Json<FactoryClaimResponse>> {
    let Some(member_id) = current.0.member_id.as_deref() else {
        return Err(pm_core::AppError::BadRequest(
            "factory claims require a user linked to a member profile".into(),
        ));
    };
    let conn = connection(&state).await?;
    let member = pm_store::members::get_member(&conn, member_id)?;
    if !member.is_some_and(|member| member.workspace_id == workspace.0) {
        return Err(pm_core::AppError::BadRequest(
            "factory claims require a linked member profile in this workspace".into(),
        ));
    }
    let response = pm_store::factory::claim_next(&conn, &workspace.0, &id_or_key, member_id)?
        .ok_or_else(|| not_found("project"))?;
    if let Some(task) = &response.task {
        pm_store::activity::record_activity(
            &conn,
            Some(&task.project_id),
            Some(&task.id),
            Some(member_id),
            "factory.claimed",
            &format!("Agent claimed “{}” in dev", task.title),
        )?;
        super::notify::auto_watch(&conn, &task.id, Some(member_id));
        crate::automation_hooks::after_status_change(&conn, &workspace.0, task);
    }
    Ok(Json(response))
}

pub async fn metrics(
    State(state): State<Arc<AppState>>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
    Path(id_or_key): Path<String>,
) -> Result<Json<FactoryMetrics>> {
    let conn = connection(&state).await?;
    pm_store::factory::metrics(&conn, &workspace.0, &id_or_key)?
        .map(Json)
        .ok_or_else(|| not_found("project"))
}

pub async fn brief(
    State(state): State<Arc<AppState>>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
    Path(task_id): Path<String>,
) -> Result<Json<FactoryTaskBrief>> {
    let conn = connection(&state).await?;
    pm_store::factory::brief(&conn, &workspace.0, &task_id)?
        .map(Json)
        .ok_or_else(|| not_found("task"))
}

pub async fn events(
    State(state): State<Arc<AppState>>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
    Path(task_id): Path<String>,
) -> Result<Json<Vec<FactoryEvent>>> {
    let conn = connection(&state).await?;
    pm_store::factory::events(&conn, &workspace.0, &task_id)?
        .map(Json)
        .ok_or_else(|| not_found("task"))
}

pub async fn heartbeat(
    State(state): State<Arc<AppState>>,
    axum::Extension(current): axum::Extension<CurrentUser>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
    Path(task_id): Path<String>,
    Json(request): Json<FactoryHeartbeatRequest>,
) -> Result<Json<FactoryRun>> {
    let conn = connection(&state).await?;
    pm_store::factory::heartbeat(
        &conn,
        &workspace.0,
        &task_id,
        &request,
        current.0.member_id.as_deref(),
    )?
    .map(Json)
    .ok_or_else(|| not_found("task"))
}

pub async fn fail(
    State(state): State<Arc<AppState>>,
    axum::Extension(current): axum::Extension<CurrentUser>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
    Path(task_id): Path<String>,
    Json(request): Json<FactoryFailureRequest>,
) -> Result<Json<FactoryFailureResponse>> {
    let actor = current.0.member_id.as_deref();
    let conn = connection(&state).await?;
    let response = pm_store::factory::fail(&conn, &workspace.0, &task_id, &request, actor)?
        .ok_or_else(|| not_found("task"))?;
    pm_store::activity::record_activity(
        &conn,
        Some(&response.task.project_id),
        Some(&response.task.id),
        actor.or(response.run.member_id.as_deref()),
        "factory.failed",
        &format!(
            "Factory attempt failed for “{}”: {}",
            response.task.title, request.failure_kind
        ),
    )?;
    crate::automation_hooks::after_status_change(&conn, &workspace.0, &response.task);
    Ok(Json(response))
}

pub async fn requeue(
    State(state): State<Arc<AppState>>,
    axum::Extension(current): axum::Extension<CurrentUser>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
    Path(task_id): Path<String>,
    body: Option<Json<FactoryRequeueRequest>>,
) -> Result<Json<FactoryRequeueResponse>> {
    if current.0.role != "admin" {
        return Err(pm_core::AppError::Forbidden(
            "factory requeue requires an admin operator".into(),
        ));
    }
    let request = body.map(|Json(value)| value).unwrap_or_default();
    let actor = current.0.member_id.as_deref();
    let conn = connection(&state).await?;
    let response =
        pm_store::factory::requeue(&conn, &workspace.0, &task_id, &request.reason, actor)?
            .ok_or_else(|| not_found("task"))?;
    pm_store::activity::record_activity(
        &conn,
        Some(&response.task.project_id),
        Some(&response.task.id),
        actor,
        "factory.requeued",
        &format!("Factory task “{}” was requeued", response.task.title),
    )?;
    crate::automation_hooks::after_status_change(&conn, &workspace.0, &response.task);
    Ok(Json(response))
}

pub async fn advance(
    State(state): State<Arc<AppState>>,
    axum::Extension(current): axum::Extension<CurrentUser>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
    Path(task_id): Path<String>,
    body: Option<Json<FactoryAdvanceRequest>>,
) -> Result<Json<FactoryAdvanceResponse>> {
    let request = body.map(|Json(value)| value).unwrap_or_default();
    let actor = current.0.member_id.as_deref();
    let conn = connection(&state).await?;
    let response = pm_store::factory::advance(&conn, &workspace.0, &task_id, &request, actor)?
        .ok_or_else(|| not_found("task"))?;
    pm_store::activity::record_activity(
        &conn,
        Some(&response.task.project_id),
        Some(&response.task.id),
        actor.or(response.task.assignee_id.as_deref()),
        "factory.advanced",
        &format!(
            "Agent advanced “{}” from {} to {}",
            response.task.title, response.from, response.to
        ),
    )?;
    let workspace_id: Option<String> = conn
        .query_row(
            "SELECT workspace_id FROM projects WHERE id = ?1",
            rusqlite::params![response.task.project_id],
            |row| row.get(0),
        )
        .ok();
    if let Some(workspace_id) = workspace_id {
        crate::automation_hooks::after_status_change(&conn, &workspace_id, &response.task);
    }
    Ok(Json(response))
}
