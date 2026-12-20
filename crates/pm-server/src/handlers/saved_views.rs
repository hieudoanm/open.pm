use std::sync::Arc;

use axum::Extension;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Json;
use pm_core::{CreateSavedViewRequest, Result, SavedView, UpdateSavedViewRequest};
use pm_store::saved_views;

use super::{connection, not_found};
use crate::auth::CurrentUser;
use crate::state::AppState;

pub async fn list(
    State(state): State<Arc<AppState>>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<Vec<SavedView>>> {
    let conn = connection(&state).await?;
    Ok(Json(saved_views::list_saved_views(&conn, &current.0.id)?))
}

pub async fn create(
    State(state): State<Arc<AppState>>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<CreateSavedViewRequest>,
) -> Result<Json<SavedView>> {
    let conn = connection(&state).await?;
    Ok(Json(saved_views::create_saved_view(
        &conn,
        &current.0.id,
        &request,
    )?))
}

pub async fn update(
    State(state): State<Arc<AppState>>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
    Json(request): Json<UpdateSavedViewRequest>,
) -> Result<Json<SavedView>> {
    let conn = connection(&state).await?;
    saved_views::update_saved_view(&conn, &id, &current.0.id, &request)?
        .map(Json)
        .ok_or_else(|| not_found("saved view"))
}

pub async fn remove(
    State(state): State<Arc<AppState>>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<StatusCode> {
    let conn = connection(&state).await?;
    if !saved_views::delete_saved_view(&conn, &id, &current.0.id)? {
        return Err(not_found("saved view"));
    }
    Ok(StatusCode::NO_CONTENT)
}
