use std::sync::Arc;

use axum::extract::{Query, State};
use axum::response::Json;
use pm_core::{Result, SearchQuery, SearchResult};

use super::connection;
use crate::auth::CurrentWorkspace;
use crate::state::AppState;

pub async fn search(
    State(state): State<Arc<AppState>>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
    Query(query): Query<SearchQuery>,
) -> Result<Json<Vec<SearchResult>>> {
    let conn = connection(&state).await?;
    Ok(Json(pm_store::search::search(
        &conn,
        &workspace.0,
        &query.q,
        query.project_id.as_deref(),
        query.limit.unwrap_or(25),
    )?))
}
