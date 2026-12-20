use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Json;
use pm_core::{CreateMilestoneRequest, Milestone, Result, UpdateMilestoneRequest};
use pm_store::{activity, milestones, projects};

use super::{connection, not_found};
use crate::state::AppState;

#[derive(serde::Deserialize)]
pub struct MilestoneQuery {
    project_id: Option<String>,
}

pub async fn list(
    State(state): State<Arc<AppState>>,
    Query(query): Query<MilestoneQuery>,
) -> Result<Json<Vec<Milestone>>> {
    let conn = connection(&state).await?;
    Ok(Json(milestones::list_milestones(
        &conn,
        query.project_id.as_deref(),
    )?))
}

pub async fn create(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateMilestoneRequest>,
) -> Result<Json<Milestone>> {
    let conn = connection(&state).await?;
    if projects::get_project(&conn, &request.project_id)?.is_none() {
        return Err(not_found("project"));
    }
    let milestone = milestones::create_milestone(&conn, &request)?;
    activity::record_activity(
        &conn,
        Some(&milestone.project_id),
        None,
        None,
        "milestone.created",
        &format!("Created milestone “{}”", milestone.name),
    )?;
    Ok(Json(milestone))
}

pub async fn update(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<UpdateMilestoneRequest>,
) -> Result<Json<Milestone>> {
    let conn = connection(&state).await?;
    milestones::update_milestone(&conn, &id, &request)?
        .ok_or_else(|| not_found("milestone"))
        .map(Json)
}

pub async fn remove(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode> {
    let conn = connection(&state).await?;
    if !milestones::delete_milestone(&conn, &id)? {
        return Err(not_found("milestone"));
    }
    Ok(StatusCode::NO_CONTENT)
}
