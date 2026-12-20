use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::Json;
use pm_core::{ProjectHealth, Result};

use super::{connection, not_found};
use crate::state::AppState;

pub async fn project_health(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<ProjectHealth>> {
    let conn = connection(&state).await?;
    pm_store::health::project_health(&conn, &id)?
        .map(Json)
        .ok_or_else(|| not_found("project"))
}

pub async fn project_health_csv(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<(HeaderMap, String)> {
    let conn = connection(&state).await?;
    let health =
        pm_store::health::project_health(&conn, &id)?.ok_or_else(|| not_found("project"))?;
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        "text/csv; charset=utf-8".parse().expect("csv content type"),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        format!(
            "attachment; filename=\"{}-health.csv\"",
            health.project.key.to_lowercase()
        )
        .parse()
        .unwrap_or_else(|_| "attachment".parse().expect("fallback header")),
    );
    let _ = StatusCode::OK;
    Ok((headers, pm_store::health::health_csv(&health)))
}
