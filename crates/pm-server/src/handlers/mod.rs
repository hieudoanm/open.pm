use std::sync::Arc;

use axum::extract::State;
use axum::response::Json;
use pm_core::{AppError, Health, Result};
use pm_store::{
    ConnectionManager, activity as activity_store, dashboard as dashboard_store, export,
};

use crate::auth::CurrentWorkspace;
use crate::state::AppState;

pub mod activity;
pub mod attachments;
pub mod auth;
pub mod automation;
pub mod bulk;
pub mod collaboration;
pub mod comments;
pub mod factory;
pub mod health_reports;
pub mod import_export;
pub mod labels;
pub mod layouts;
pub mod members;
pub mod milestones;
pub mod notifications;
pub mod notify;
pub mod presence;
pub mod projects;
pub mod realtime;
pub mod saved_views;
pub mod search;
pub mod sprints;
pub mod tasks;
pub mod templates;
pub mod webhooks;
pub mod workspaces;

pub(crate) type Connection = deadpool::managed::Object<ConnectionManager>;

pub(crate) async fn connection(state: &Arc<AppState>) -> Result<Connection> {
    state
        .db
        .get()
        .await
        .map_err(|error| AppError::Internal(format!("database connection: {error}")))
}

pub(crate) fn not_found(entity: &str) -> AppError {
    AppError::NotFound(format!("{entity} not found"))
}

pub async fn health() -> Json<Health> {
    Json(Health {
        status: "ok".into(),
        service: "open-pm".into(),
        version: env!("CARGO_PKG_VERSION").into(),
    })
}

pub async fn dashboard(
    State(state): State<Arc<AppState>>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
) -> Result<Json<pm_core::Dashboard>> {
    let conn = connection(&state).await?;
    Ok(Json(dashboard_store::dashboard(&conn, &workspace.0)?))
}

pub async fn export_workspace(
    State(state): State<Arc<AppState>>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
) -> Result<Json<pm_core::WorkspaceExport>> {
    let conn = connection(&state).await?;
    Ok(Json(export::export_workspace(&conn, &workspace.0)?))
}

pub async fn seed_workspace(State(state): State<Arc<AppState>>) -> Result<Json<serde_json::Value>> {
    let conn = connection(&state).await?;
    let seeded = pm_store::seed::seed_if_empty(&conn)?;
    Ok(Json(serde_json::json!({ "seeded": seeded })))
}

pub async fn activity(
    State(state): State<Arc<AppState>>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
    axum::extract::Query(query): axum::extract::Query<pm_core::ActivityQuery>,
) -> Result<Json<Vec<pm_core::Activity>>> {
    let conn = connection(&state).await?;
    Ok(Json(activity_store::list_activity(
        &conn,
        &workspace.0,
        &query,
    )?))
}
