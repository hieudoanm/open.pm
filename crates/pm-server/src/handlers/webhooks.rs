use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Json;
use pm_core::{CreateWebhookRequest, Result, UpdateWebhookRequest, Webhook};
use pm_store::webhooks;

use super::{connection, not_found};
use crate::state::AppState;

/// Secrets are write-only over the API: responses mask them so list endpoints
/// and exports through the HTTP surface never disclose signing keys. The value
/// remains in SQLite (and therefore in file-level backups) for delivery.
fn masked(mut webhook: Webhook) -> Webhook {
    if !webhook.secret.is_empty() {
        webhook.secret = "********".to_string();
    }
    webhook
}

pub async fn list(State(state): State<Arc<AppState>>) -> Result<Json<Vec<Webhook>>> {
    let conn = connection(&state).await?;
    Ok(Json(
        webhooks::list_webhooks(&conn)?
            .into_iter()
            .map(masked)
            .collect(),
    ))
}

pub async fn create(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateWebhookRequest>,
) -> Result<Json<Webhook>> {
    let conn = connection(&state).await?;
    Ok(Json(masked(webhooks::create_webhook(&conn, &request)?)))
}

pub async fn update(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<UpdateWebhookRequest>,
) -> Result<Json<Webhook>> {
    let conn = connection(&state).await?;
    webhooks::update_webhook(&conn, &id, &request)?
        .map(|webhook| Json(masked(webhook)))
        .ok_or_else(|| not_found("webhook"))
}

pub async fn remove(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<StatusCode> {
    let conn = connection(&state).await?;
    if !webhooks::delete_webhook(&conn, &id)? {
        return Err(not_found("webhook"));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn deliveries(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>> {
    let conn = connection(&state).await?;
    if webhooks::get_webhook(&conn, &id)?.is_none() {
        return Err(not_found("webhook"));
    }
    Ok(Json(serde_json::json!(webhooks::list_deliveries(
        &conn, &id, 50
    )?)))
}

pub async fn test(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>> {
    let conn = connection(&state).await?;
    if webhooks::get_webhook(&conn, &id)?.is_none() {
        return Err(not_found("webhook"));
    }
    state.test_webhook(&id);
    Ok(Json(serde_json::json!({ "sent": true })))
}
