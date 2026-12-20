use std::sync::Arc;

use axum::Extension;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Json;
use pm_core::{AppError, Comment, CreateCommentRequest, Result, UpdateCommentRequest};
use pm_store::{self, activity, tasks};

use super::{connection, not_found, notify};
use crate::auth::CurrentUser;
use crate::state::AppState;

pub async fn list(
    State(state): State<Arc<AppState>>,
    Path(task_id): Path<String>,
) -> Result<Json<Vec<Comment>>> {
    let conn = connection(&state).await?;
    if tasks::get_task(&conn, &task_id)?.is_none() {
        return Err(not_found("task"));
    }
    Ok(Json(tasks::list_comments(&conn, &task_id)?))
}

pub async fn create(
    State(state): State<Arc<AppState>>,
    Extension(current): Extension<CurrentUser>,
    Path(task_id): Path<String>,
    Json(request): Json<CreateCommentRequest>,
) -> Result<Json<Comment>> {
    let conn = connection(&state).await?;
    let actor = comment_actor(&current, &request);
    let task = tasks::get_task(&conn, &task_id)?.ok_or_else(|| not_found("task"))?;
    let workspace_id = pm_store::projects::get_project(&conn, &task.project_id)?
        .map(|project| project.workspace_id)
        .unwrap_or_else(|| "ws-default".into());
    let comment = tasks::create_comment(&conn, &task_id, &request)?;
    activity::record_activity(
        &conn,
        Some(&task.project_id),
        Some(&task.id),
        comment.author_id.as_deref(),
        "comment.created",
        &format!("Commented on “{}”", task.title),
    )?;
    notify::auto_watch(&conn, &task.id, comment.author_id.as_deref());
    notify::notify_mentions(
        &conn,
        &workspace_id,
        &task.id,
        &task.title,
        &comment.body,
        actor,
    )?;
    let mentioned = pm_store::watchers::mentioned_member_ids(&conn, &workspace_id, &comment.body)?;
    notify::notify_watchers(
        &conn,
        &task.id,
        &task.title,
        "comment",
        "has a new comment",
        actor,
        &mentioned,
    )?;
    Ok(Json(comment))
}

fn comment_actor<'a>(
    current: &'a CurrentUser,
    request: &'a CreateCommentRequest,
) -> Option<&'a str> {
    request
        .author_id
        .as_deref()
        .or(current.0.member_id.as_deref())
}

pub async fn update(
    State(state): State<Arc<AppState>>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<UpdateCommentRequest>,
) -> Result<Json<Comment>> {
    let conn = connection(&state).await?;
    let comment = tasks::get_comment(&conn, &id)?.ok_or_else(|| not_found("comment"))?;
    if current.0.role != "admin" && comment.author_id != current.0.member_id {
        return Err(AppError::Forbidden(
            "only the author or an administrator can edit this comment".into(),
        ));
    }
    tasks::update_comment(&conn, &id, &request.body)?
        .map(Json)
        .ok_or_else(|| not_found("comment"))
}

pub async fn remove(
    State(state): State<Arc<AppState>>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<StatusCode> {
    let conn = connection(&state).await?;
    let comment = tasks::get_comment(&conn, &id)?.ok_or_else(|| not_found("comment"))?;
    if current.0.role != "admin" && comment.author_id != current.0.member_id {
        return Err(AppError::Forbidden(
            "only the author or an administrator can delete this comment".into(),
        ));
    }
    if !tasks::delete_comment(&conn, &id)? {
        return Err(not_found("comment"));
    }
    Ok(StatusCode::NO_CONTENT)
}
