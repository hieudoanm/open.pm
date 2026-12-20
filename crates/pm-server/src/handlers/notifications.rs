use std::sync::Arc;

use axum::Extension;
use axum::extract::{Path, Query, State};
use axum::response::Json;
use pm_core::{Notification, NotificationQuery, Result};
use pm_store::notifications;

use super::connection;
use crate::auth::CurrentUser;
use crate::state::AppState;

/// Members without a linked profile simply have no notifications; the UI
/// hides the bell for them.
fn member_or_empty(current: &CurrentUser) -> Option<&str> {
    current.0.member_id.as_deref()
}

pub async fn list(
    State(state): State<Arc<AppState>>,
    Extension(current): Extension<CurrentUser>,
    Query(query): Query<NotificationQuery>,
) -> Result<Json<serde_json::Value>> {
    let conn = connection(&state).await?;
    let Some(member_id) = member_or_empty(&current) else {
        return Ok(Json(
            serde_json::json!({ "notifications": [], "unread_count": 0 }),
        ));
    };
    let items: Vec<Notification> = notifications::list_notifications(
        &conn,
        member_id,
        query.unread.unwrap_or(false),
        query.limit.unwrap_or(50),
    )?;
    let unread = notifications::unread_count(&conn, member_id)?;
    Ok(Json(serde_json::json!({
        "notifications": items,
        "unread_count": unread,
    })))
}

pub async fn mark_read(
    State(state): State<Arc<AppState>>,
    Extension(current): Extension<CurrentUser>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>> {
    let conn = connection(&state).await?;
    let Some(member_id) = member_or_empty(&current) else {
        return Err(crate::handlers::not_found("notification"));
    };
    if !notifications::mark_read(&conn, &id, member_id)? {
        return Err(crate::handlers::not_found("notification"));
    }
    Ok(Json(serde_json::json!({ "read": true })))
}

pub async fn mark_all_read(
    State(state): State<Arc<AppState>>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<serde_json::Value>> {
    let conn = connection(&state).await?;
    let count = match member_or_empty(&current) {
        Some(member_id) => notifications::mark_all_read(&conn, member_id)?,
        None => 0,
    };
    Ok(Json(serde_json::json!({ "read": count })))
}
