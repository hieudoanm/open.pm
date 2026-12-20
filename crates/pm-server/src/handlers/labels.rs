use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Json;
use pm_core::{CreateLabelRequest, Label, Result, UpdateLabelRequest};
use pm_store::{activity, taxonomy};

use super::{connection, not_found};
use crate::auth::CurrentWorkspace;
use crate::state::AppState;

pub async fn list(
    State(state): State<Arc<AppState>>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
) -> Result<Json<Vec<Label>>> {
    let conn = connection(&state).await?;
    Ok(Json(taxonomy::list_labels(&conn, &workspace.0)?))
}

pub async fn create(
    State(state): State<Arc<AppState>>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
    Json(request): Json<CreateLabelRequest>,
) -> Result<Json<Label>> {
    let conn = connection(&state).await?;
    let label = taxonomy::create_label(&conn, &workspace.0, &request)?;
    activity::record_activity(
        &conn,
        None,
        None,
        None,
        "label.created",
        &format!("Created label {}", label.name),
    )?;
    Ok(Json(label))
}

pub async fn update(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<UpdateLabelRequest>,
) -> Result<Json<Label>> {
    let conn = connection(&state).await?;
    taxonomy::update_label(&conn, &id, &request)?
        .map(Json)
        .ok_or_else(|| not_found("label"))
}

pub async fn remove(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode> {
    let conn = connection(&state).await?;
    if !taxonomy::delete_label(&conn, &id)? {
        return Err(not_found("label"));
    }
    Ok(StatusCode::NO_CONTENT)
}
