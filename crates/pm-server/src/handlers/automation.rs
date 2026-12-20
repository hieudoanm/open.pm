//! Automation rule CRUD plus per-project firing history.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Json;
use pm_core::{AutomationRule, CreateAutomationRuleRequest, Result, UpdateAutomationRuleRequest};

use super::{connection, not_found};
use crate::state::AppState;

pub async fn list_rules(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
) -> Result<Json<Vec<AutomationRule>>> {
    let conn = connection(&state).await?;
    Ok(Json(pm_store::automation::list_rules(&conn, &project_id)?))
}

pub async fn create_rule(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateAutomationRuleRequest>,
) -> Result<Json<AutomationRule>> {
    let conn = connection(&state).await?;
    Ok(Json(pm_store::automation::create_rule(&conn, &request)?))
}

pub async fn update_rule(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<UpdateAutomationRuleRequest>,
) -> Result<Json<AutomationRule>> {
    let conn = connection(&state).await?;
    pm_store::automation::update_rule(&conn, &id, &request)?
        .map(Json)
        .ok_or_else(|| not_found("automation rule"))
}

pub async fn delete_rule(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode> {
    let conn = connection(&state).await?;
    if !pm_store::automation::delete_rule(&conn, &id)? {
        return Err(not_found("automation rule"));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn rule_log(
    State(state): State<Arc<AppState>>,
    Path(project_id): Path<String>,
) -> Result<Json<Vec<pm_core::AutomationLogEntry>>> {
    let conn = connection(&state).await?;
    let mut statement = conn
        .prepare(
            "SELECT l.id, l.rule_id, l.task_id, l.fired_at, l.detail
             FROM automation_log l
             JOIN automation_rules r ON r.id = l.rule_id
             WHERE r.project_id = ?1
             ORDER BY l.fired_at DESC LIMIT 100",
        )
        .map_err(|error| pm_core::AppError::Internal(format!("prepare automation log: {error}")))?;
    let rows = statement
        .query_map(rusqlite::params![project_id], |row| {
            Ok(pm_core::AutomationLogEntry {
                id: row.get(0)?,
                rule_id: row.get(1)?,
                task_id: row.get(2)?,
                fired_at: row.get(3)?,
                detail: row.get(4)?,
            })
        })
        .map_err(|error| pm_core::AppError::Internal(format!("query automation log: {error}")))?;
    let mut entries = Vec::new();
    for row in rows {
        entries.push(row.map_err(|error| {
            pm_core::AppError::Internal(format!("read automation log: {error}"))
        })?);
    }
    Ok(Json(entries))
}
