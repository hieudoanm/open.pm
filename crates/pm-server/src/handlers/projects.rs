use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Json;
use pm_core::{CreateProjectRequest, Project, Result, UpdateProjectRequest};
use pm_store::{activity, projects};

use super::{connection, not_found};
use crate::state::AppState;

pub async fn list(State(state): State<Arc<AppState>>) -> Result<Json<Vec<Project>>> {
    let conn = connection(&state).await?;
    Ok(Json(projects::list_projects(&conn)?))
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
    Json(request): Json<CreateProjectRequest>,
) -> Result<Json<Project>> {
    let conn = connection(&state).await?;
    let project = projects::create_project(&conn, &request)?;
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
    if !projects::delete_project(&conn, &id)? {
        return Err(not_found("project"));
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
