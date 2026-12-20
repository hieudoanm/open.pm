use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Json;
use pm_core::{CreateMemberRequest, Member, Result, UpdateMemberRequest};
use pm_store::{activity, members};

use super::{connection, not_found};
use crate::auth::CurrentWorkspace;
use crate::state::AppState;

pub async fn list(
    State(state): State<Arc<AppState>>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
) -> Result<Json<Vec<Member>>> {
    let conn = connection(&state).await?;
    Ok(Json(members::list_members(&conn, &workspace.0)?))
}

pub async fn get(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Member>> {
    let conn = connection(&state).await?;
    members::get_member(&conn, &id)?
        .map(Json)
        .ok_or_else(|| not_found("member"))
}

pub async fn create(
    State(state): State<Arc<AppState>>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
    Json(request): Json<CreateMemberRequest>,
) -> Result<Json<Member>> {
    let conn = connection(&state).await?;
    let member = members::create_member(&conn, &workspace.0, &request)?;
    activity::record_activity(
        &conn,
        None,
        None,
        Some(&member.id),
        "member.created",
        &format!("Added {} to the team", member.name),
    )?;
    Ok(Json(member))
}

pub async fn update(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<UpdateMemberRequest>,
) -> Result<Json<Member>> {
    let conn = connection(&state).await?;
    let member =
        members::update_member(&conn, &id, &request)?.ok_or_else(|| not_found("member"))?;
    activity::record_activity(
        &conn,
        None,
        None,
        Some(&member.id),
        "member.updated",
        &format!("Updated {}", member.name),
    )?;
    Ok(Json(member))
}

pub async fn remove(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode> {
    let conn = connection(&state).await?;
    if !members::delete_member(&conn, &id)? {
        return Err(not_found("member"));
    }
    activity::record_activity(
        &conn,
        None,
        None,
        None,
        "member.deleted",
        "Removed a team member",
    )?;
    Ok(StatusCode::NO_CONTENT)
}
