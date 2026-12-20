use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Json;
use pm_core::{CreateProjectRequest, Project, Result, UpdateProjectRequest};
use pm_store::{activity, attachments, projects, tasks};

use super::{attachments::remove_attachment_file, connection, not_found};
use crate::auth::CurrentWorkspace;
use crate::state::AppState;

pub async fn list(
    State(state): State<Arc<AppState>>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
) -> Result<Json<Vec<Project>>> {
    let conn = connection(&state).await?;
    Ok(Json(projects::list_projects(&conn, &workspace.0)?))
}

pub async fn get(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Project>> {
    let conn = connection(&state).await?;
    projects::get_project(&conn, &id)?
        .map(Json)
        .ok_or_else(|| not_found("project"))
}

pub async fn create(
    State(state): State<Arc<AppState>>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
    Json(request): Json<CreateProjectRequest>,
) -> Result<Json<Project>> {
    let conn = connection(&state).await?;
    let project = projects::create_project(&conn, &workspace.0, &request)?;
    activity::record_activity(
        &conn,
        Some(&project.id),
        None,
        project.lead_id.as_deref(),
        "project.created",
        &format!("Created project {} ({})", project.name, project.key),
    )?;
    Ok(Json(project))
}

pub async fn update(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<UpdateProjectRequest>,
) -> Result<Json<Project>> {
    let conn = connection(&state).await?;
    let project =
        projects::update_project(&conn, &id, &request)?.ok_or_else(|| not_found("project"))?;
    activity::record_activity(
        &conn,
        Some(&project.id),
        None,
        project.lead_id.as_deref(),
        "project.updated",
        &format!("Updated project {}", project.name),
    )?;
    Ok(Json(project))
}

pub async fn remove(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode> {
    let conn = connection(&state).await?;
    let project = projects::get_project(&conn, &id)?.ok_or_else(|| not_found("project"))?;
    let project_tasks = tasks::list_tasks(
        &conn,
        &project.workspace_id,
        &pm_core::TaskListQuery {
            project_id: Some(id.clone()),
            status: None,
            assignee_id: None,
            sprint_id: None,
            search: None,
            cursor: None,
            limit: None,
        },
    )?;
    let task_ids: std::collections::HashSet<&str> =
        project_tasks.iter().map(|task| task.id.as_str()).collect();
    let files: Vec<pm_core::Attachment> = attachments::list_all_attachments(&conn)?
        .into_iter()
        .filter(|attachment| task_ids.contains(attachment.task_id.as_str()))
        .collect();
    if !projects::delete_project(&conn, &id)? {
        return Err(not_found("project"));
    }
    for file in files {
        remove_attachment_file(&state.data_dir, &file.storage_path).await;
    }
    activity::record_activity(
        &conn,
        None,
        None,
        project.lead_id.as_deref(),
        "project.deleted",
        &format!("Deleted project {}", project.name),
    )?;
    Ok(StatusCode::NO_CONTENT)
}
