//! Checklists, votes, card duplication and link attachments.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Json;
use pm_core::{
    AppError, Checklist, ChecklistItem, CreateChecklistItemRequest, CreateChecklistRequest,
    LinkAttachmentRequest, Result, Task, UpdateChecklistItemRequest, VoteRequest,
};
use uuid::Uuid;

use super::{connection, not_found};
use crate::auth::CurrentWorkspace;
use crate::state::AppState;

// ---- Checklists ----

pub async fn create_checklist(
    State(state): State<Arc<AppState>>,
    Path(task_id): Path<String>,
    Json(request): Json<CreateChecklistRequest>,
) -> Result<Json<Checklist>> {
    let conn = connection(&state).await?;
    Ok(Json(pm_store::checklists::create_checklist(
        &conn,
        &task_id,
        &request.title,
    )?))
}

pub async fn list_checklists(
    State(state): State<Arc<AppState>>,
    Path(task_id): Path<String>,
) -> Result<Json<Vec<Checklist>>> {
    let conn = connection(&state).await?;
    Ok(Json(pm_store::checklists::list_checklists(
        &conn, &task_id,
    )?))
}

pub async fn delete_checklist(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode> {
    let conn = connection(&state).await?;
    if !pm_store::checklists::delete_checklist(&conn, &id)? {
        return Err(not_found("checklist"));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn add_checklist_item(
    State(state): State<Arc<AppState>>,
    Path(checklist_id): Path<String>,
    Json(request): Json<CreateChecklistItemRequest>,
) -> Result<Json<ChecklistItem>> {
    let conn = connection(&state).await?;
    Ok(Json(pm_store::checklists::add_item(
        &conn,
        &checklist_id,
        &request.title,
    )?))
}

pub async fn update_checklist_item(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<UpdateChecklistItemRequest>,
) -> Result<Json<ChecklistItem>> {
    let conn = connection(&state).await?;
    pm_store::checklists::update_item(&conn, &id, request.title.as_deref(), request.done)?
        .map(Json)
        .ok_or_else(|| not_found("checklist item"))
}

pub async fn delete_checklist_item(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode> {
    let conn = connection(&state).await?;
    if !pm_store::checklists::delete_item(&conn, &id)? {
        return Err(not_found("checklist item"));
    }
    Ok(StatusCode::NO_CONTENT)
}

// ---- Votes ----

pub async fn vote(
    State(state): State<Arc<AppState>>,
    Path(task_id): Path<String>,
    Json(request): Json<VoteRequest>,
) -> Result<StatusCode> {
    let conn = connection(&state).await?;
    pm_store::votes::add_vote(&conn, &task_id, &request.member_id)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn unvote(
    State(state): State<Arc<AppState>>,
    Path((task_id, member_id)): Path<(String, String)>,
) -> Result<StatusCode> {
    let conn = connection(&state).await?;
    pm_store::votes::remove_vote(&conn, &task_id, &member_id)?;
    Ok(StatusCode::NO_CONTENT)
}

// ---- Duplication ----

pub async fn duplicate_task(
    State(state): State<Arc<AppState>>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
    Path(id): Path<String>,
) -> Result<Json<Task>> {
    let conn = connection(&state).await?;
    let copy = pm_store::tasks::duplicate_task(&conn, &id)?.ok_or_else(|| not_found("task"))?;
    crate::automation_hooks::after_task_created(&conn, &workspace.0, &copy);
    Ok(Json(copy))
}

pub async fn duplicate_project(
    State(state): State<Arc<AppState>>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
    Path(id): Path<String>,
) -> Result<Json<pm_core::Project>> {
    let conn = connection(&state).await?;
    pm_store::projects::duplicate_project(&conn, &workspace.0, &id)?
        .map(Json)
        .ok_or_else(|| not_found("project"))
}

// ---- Link attachments ----

pub async fn attach_link(
    State(state): State<Arc<AppState>>,
    Path(task_id): Path<String>,
    Json(request): Json<LinkAttachmentRequest>,
) -> Result<Json<pm_core::Attachment>> {
    let url = request.url.trim();
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(AppError::BadRequest(
            "link attachments require an http(s) URL".into(),
        ));
    }
    let conn = connection(&state).await?;
    let label = request
        .label
        .as_deref()
        .map(str::trim)
        .filter(|label| !label.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| url.to_string());
    let attachment = pm_store::attachments::create_attachment(
        &conn,
        &pm_store::attachments::NewAttachment {
            id: Uuid::new_v4().to_string(),
            task_id,
            filename: label,
            content_type: "text/x-uri".to_string(),
            size_bytes: 0,
            storage_path: String::new(),
            uploaded_by: None,
            external_url: Some(url.to_string()),
        },
    )?;
    Ok(Json(attachment))
}
