use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Json;
use pm_core::{CreateSprintRequest, Result, Sprint, UpdateSprintRequest};
use pm_store::{activity, taxonomy};
use serde::Deserialize;

use super::{connection, not_found};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct SprintListQuery {
    pub project_id: Option<String>,
}

pub async fn list(
    State(state): State<Arc<AppState>>,
    Query(query): Query<SprintListQuery>,
) -> Result<Json<Vec<Sprint>>> {
    let conn = connection(&state).await?;
    Ok(Json(taxonomy::list_sprints(
        &conn,
        query.project_id.as_deref(),
    )?))
}

pub async fn get(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Sprint>> {
    let conn = connection(&state).await?;
    taxonomy::get_sprint(&conn, &id)?
        .map(Json)
        .ok_or_else(|| not_found("sprint"))
}

pub async fn create(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateSprintRequest>,
) -> Result<Json<Sprint>> {
    let conn = connection(&state).await?;
    let sprint = taxonomy::create_sprint(&conn, &request)?;
    activity::record_activity(
        &conn,
        Some(&sprint.project_id),
        None,
        None,
        "sprint.created",
        &format!("Created sprint {}", sprint.name),
    )?;
    Ok(Json(sprint))
}

pub async fn update(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<UpdateSprintRequest>,
) -> Result<Json<Sprint>> {
    let conn = connection(&state).await?;
    let sprint =
        taxonomy::update_sprint(&conn, &id, &request)?.ok_or_else(|| not_found("sprint"))?;
    activity::record_activity(
        &conn,
        Some(&sprint.project_id),
        None,
        None,
        "sprint.updated",
        &format!("Updated sprint {}", sprint.name),
    )?;
    Ok(Json(sprint))
}

pub async fn remove(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode> {
    let conn = connection(&state).await?;
    if !taxonomy::delete_sprint(&conn, &id)? {
        return Err(not_found("sprint"));
    }
    activity::record_activity(
        &conn,
        None,
        None,
        None,
        "sprint.deleted",
        "Deleted a sprint",
    )?;
    Ok(StatusCode::NO_CONTENT)
}
