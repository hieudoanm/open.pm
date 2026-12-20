use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Json;
use pm_core::{
    AppError, CreateWorkspaceRequest, Result, UpdateWorkspaceRequest, Workspace,
    WorkspaceMembership,
};
use pm_store::{auth as auth_store, workspaces};

use super::{connection, not_found};
use crate::auth::CurrentUser;
use crate::state::AppState;

pub async fn list(
    State(state): State<Arc<AppState>>,
    axum::Extension(current): axum::Extension<CurrentUser>,
) -> Result<Json<Vec<Workspace>>> {
    let conn = connection(&state).await?;
    Ok(Json(workspaces::list_user_workspaces(
        &conn,
        &current.0.id,
    )?))
}

pub async fn create(
    State(state): State<Arc<AppState>>,
    axum::Extension(current): axum::Extension<CurrentUser>,
    Json(request): Json<CreateWorkspaceRequest>,
) -> Result<Json<Workspace>> {
    let conn = connection(&state).await?;
    let workspace = workspaces::create_workspace(&conn, &request)?;
    // The creator always joins their own workspace as its admin.
    workspaces::add_member(&conn, &workspace.id, &current.0.id, "admin")?;
    Ok(Json(workspace))
}

pub async fn update(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<UpdateWorkspaceRequest>,
) -> Result<Json<Workspace>> {
    let conn = connection(&state).await?;
    let Some(name) = request.name else {
        return Err(AppError::BadRequest("nothing to update".into()));
    };
    workspaces::rename_workspace(&conn, &id, &name)?
        .map(Json)
        .ok_or_else(|| not_found("workspace"))
}

pub async fn remove(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode> {
    let conn = connection(&state).await?;
    if id == "ws-default" {
        return Err(AppError::BadRequest(
            "the default workspace cannot be deleted".into(),
        ));
    }
    if !workspaces::delete_workspace(&conn, &id)? {
        return Err(not_found("workspace"));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn members(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<Vec<serde_json::Value>>> {
    let conn = connection(&state).await?;
    let memberships = workspaces::list_memberships(&conn, &id)?;
    let mut result = Vec::new();
    for membership in memberships {
        let user = auth_store::get_user(&conn, &membership.user_id)?;
        result.push(serde_json::json!({
            "workspace_id": membership.workspace_id,
            "user_id": membership.user_id,
            "role": membership.role,
            "created_at": membership.created_at,
            "user": user,
        }));
    }
    Ok(Json(result))
}

pub async fn add_member_endpoint(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<serde_json::Value>,
) -> Result<StatusCode> {
    let conn = connection(&state).await?;
    let Some(user_id) = request.get("user_id").and_then(|v| v.as_str()) else {
        return Err(AppError::BadRequest("user_id is required".into()));
    };
    let role = request
        .get("role")
        .and_then(|v| v.as_str())
        .unwrap_or("member");
    if auth_store::get_user(&conn, user_id)?.is_none() {
        return Err(not_found("user"));
    }
    workspaces::add_member(&conn, &id, user_id, role)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove_member_endpoint(
    State(state): State<Arc<AppState>>,
    Path((id, user_id)): Path<(String, String)>,
) -> Result<StatusCode> {
    let conn = connection(&state).await?;
    if !workspaces::remove_member(&conn, &id, &user_id)? {
        return Err(not_found("workspace member"));
    }
    Ok(StatusCode::NO_CONTENT)
}

#[allow(dead_code)]
fn _types(_: WorkspaceMembership) {}
