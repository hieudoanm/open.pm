use std::sync::Arc;

use axum::Extension;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Json;
use pm_core::{
    AddDependencyRequest, CreateTaskRequest, MoveTaskRequest, Result, Task, TaskListQuery,
    UpdateTaskRequest,
};
use pm_store::{activity, attachments, dependencies, tasks, watchers};

use super::{attachments::remove_attachment_file, connection, not_found, notify};
use crate::auth::CurrentUser;
use crate::auth::CurrentWorkspace;
use crate::state::AppState;

/// Looks up the workspace a project belongs to; automation evaluation is
/// scoped per workspace.
fn project_workspace(conn: &rusqlite::Connection, project_id: &str) -> Option<String> {
    conn.query_row(
        "SELECT workspace_id FROM projects WHERE id = ?1",
        rusqlite::params![project_id],
        |row| row.get::<_, String>(0),
    )
    .ok()
}

/// Spawns the next instance when a recurring task transitions into `release`
/// and records the recurrence in the audit feed.
fn spawn_recurrence_if_newly_released(
    conn: &rusqlite::Connection,
    before: Option<&Task>,
    task: &Task,
    actor: Option<&str>,
) -> Result<()> {
    if task.status != "release" || !before.is_some_and(|prior| prior.status != "release") {
        return Ok(());
    }
    if let Some(next) = tasks::spawn_recurrence(conn, task)? {
        activity::record_activity(
            conn,
            Some(&task.project_id),
            Some(&next.id),
            actor,
            "task.recurred",
            &format!(
                "Recurring task “{}” scheduled the next instance",
                task.title
            ),
        )?;
    }
    Ok(())
}

pub async fn list(
    State(state): State<Arc<AppState>>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
    Query(query): Query<TaskListQuery>,
) -> Result<Json<Vec<Task>>> {
    let conn = connection(&state).await?;
    Ok(Json(tasks::list_tasks(&conn, &workspace.0, &query)?))
}

pub async fn get(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> Result<Json<Task>> {
    let conn = connection(&state).await?;
    tasks::get_task(&conn, &id)?
        .map(Json)
        .ok_or_else(|| not_found("task"))
}

pub async fn create(
    State(state): State<Arc<AppState>>,
    Extension(current): Extension<CurrentUser>,
    Extension(workspace): Extension<CurrentWorkspace>,
    Json(request): Json<CreateTaskRequest>,
) -> Result<Json<Task>> {
    let conn = connection(&state).await?;
    let actor = current.0.member_id.as_deref();
    let task = tasks::create_task(&conn, &request)?;
    activity::record_activity(
        &conn,
        Some(&task.project_id),
        Some(&task.id),
        task.reporter_id.as_deref().or(actor),
        "task.created",
        &format!("Created “{}”", task.title),
    )?;
    notify::auto_watch(&conn, &task.id, task.reporter_id.as_deref().or(actor));
    notify::auto_watch(&conn, &task.id, task.assignee_id.as_deref());
    notify::notify_assignment(
        &conn,
        &task.id,
        &task.title,
        task.assignee_id.as_deref(),
        actor,
    )?;
    crate::email_notifications::after_assignment(&state, &conn, &task);
    crate::automation_hooks::after_task_created(&conn, &workspace.0, &task);
    Ok(Json(task))
}

pub async fn update(
    State(state): State<Arc<AppState>>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<UpdateTaskRequest>,
) -> Result<Json<Task>> {
    let conn = connection(&state).await?;
    let actor = current.0.member_id.as_deref();
    let previous = tasks::get_task(&conn, &id)?;
    let reassigned = matches!(
        (&request.assignee_id, &previous),
        (Some(Some(new)), Some(before)) if before.assignee_id.as_ref() != Some(new)
    );
    let task = tasks::update_task(&conn, &id, &request)?.ok_or_else(|| not_found("task"))?;
    activity::record_activity(
        &conn,
        Some(&task.project_id),
        Some(&task.id),
        actor.or(task.assignee_id.as_deref()),
        "task.updated",
        &format!("Updated “{}”", task.title),
    )?;
    if previous
        .as_ref()
        .is_some_and(|before| before.status != task.status)
        && let Some(workspace_id) = project_workspace(&conn, &task.project_id)
    {
        crate::automation_hooks::after_status_change(&conn, &workspace_id, &task);
    }
    if reassigned {
        crate::email_notifications::after_assignment(&state, &conn, &task);
    }
    notify::auto_watch(&conn, &task.id, task.assignee_id.as_deref());
    let mut skip = Vec::new();
    if reassigned {
        notify::notify_assignment(
            &conn,
            &task.id,
            &task.title,
            task.assignee_id.as_deref(),
            actor,
        )?;
        if let Some(assignee) = &task.assignee_id {
            skip.push(assignee.clone());
        }
    }
    spawn_recurrence_if_newly_released(&conn, previous.as_ref(), &task, actor)?;
    notify::notify_watchers(
        &conn,
        &task.id,
        &task.title,
        "update",
        "was updated",
        actor,
        &skip,
    )?;
    Ok(Json(task))
}

pub async fn move_task(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<MoveTaskRequest>,
) -> Result<Json<Task>> {
    let conn = connection(&state).await?;
    let before = tasks::get_task(&conn, &id)?;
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
    spawn_recurrence_if_newly_released(&conn, before.as_ref(), &task, task.assignee_id.as_deref())?;
    notify::notify_watchers(
        &conn,
        &task.id,
        &task.title,
        "update",
        &format!("moved to {}", task.status.replace('_', " ")),
        task.assignee_id.as_deref(),
        &[],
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

pub async fn dependencies(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>> {
    let conn = connection(&state).await?;
    if tasks::get_task(&conn, &id)?.is_none() {
        return Err(not_found("task"));
    }
    Ok(Json(serde_json::json!({
        "blockers": dependencies::list_blockers(&conn, &id)?,
        "blocking": dependencies::list_blocked(&conn, &id)?,
    })))
}

pub async fn add_dependency(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<AddDependencyRequest>,
) -> Result<Json<serde_json::Value>> {
    let conn = connection(&state).await?;
    let dependency = dependencies::add_dependency(&conn, &request.blocker_id, &id)?;
    activity::record_activity(
        &conn,
        None,
        Some(&id),
        None,
        "task.dependency_added",
        "Dependency added",
    )?;
    Ok(Json(serde_json::json!(dependency)))
}

pub async fn remove_dependency(
    State(state): State<Arc<AppState>>,
    Path((id, blocker_id)): Path<(String, String)>,
) -> Result<StatusCode> {
    let conn = connection(&state).await?;
    if !dependencies::remove_dependency(&conn, &blocker_id, &id)? {
        return Err(not_found("dependency"));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn watchers_endpoint(
    State(state): State<Arc<AppState>>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>> {
    let conn = connection(&state).await?;
    if tasks::get_task(&conn, &id)?.is_none() {
        return Err(not_found("task"));
    }
    let list = watchers::list_watchers(&conn, &id)?;
    let watching = current
        .0
        .member_id
        .as_ref()
        .is_some_and(|member| list.contains(member));
    Ok(Json(serde_json::json!({
        "watchers": list,
        "watching": watching,
    })))
}

pub async fn watch(
    State(state): State<Arc<AppState>>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>> {
    let conn = connection(&state).await?;
    if tasks::get_task(&conn, &id)?.is_none() {
        return Err(not_found("task"));
    }
    let Some(member_id) = current.0.member_id.as_deref() else {
        return Err(pm_core::AppError::BadRequest(
            "your account is not linked to a member profile".into(),
        ));
    };
    watchers::watch(&conn, &id, member_id)?;
    Ok(Json(serde_json::json!({ "watching": true })))
}

pub async fn unwatch(
    State(state): State<Arc<AppState>>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<StatusCode> {
    let conn = connection(&state).await?;
    let Some(member_id) = current.0.member_id.as_deref() else {
        return Err(pm_core::AppError::BadRequest(
            "your account is not linked to a member profile".into(),
        ));
    };
    watchers::unwatch(&conn, &id, member_id)?;
    Ok(StatusCode::NO_CONTENT)
}
