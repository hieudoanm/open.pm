use pm_core::{CreateWebhookRequest, Result, UpdateWebhookRequest, Webhook, WebhookDelivery};
use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::{internal, now, write_error};

const COLS: &str = "id, url, secret, events, active, created_at, updated_at";

fn row_to_webhook(row: &rusqlite::Row) -> rusqlite::Result<Webhook> {
    Ok(Webhook {
        id: row.get(0)?,
        url: row.get(1)?,
        secret: row.get(2)?,
        events: row.get(3)?,
        active: row.get::<_, i64>(4)? != 0,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
    })
}

pub fn create_webhook(conn: &Connection, request: &CreateWebhookRequest) -> Result<Webhook> {
    if !(request.url.starts_with("http://") || request.url.starts_with("https://")) {
        return Err(pm_core::AppError::BadRequest(
            "webhook url must use http or https".into(),
        ));
    }
    let timestamp = now();
    let webhook = Webhook {
        id: Uuid::new_v4().to_string(),
        url: request.url.clone(),
        secret: request.secret.clone(),
        events: request.events.clone(),
        active: request.active,
        created_at: timestamp.clone(),
        updated_at: timestamp,
    };
    conn.execute(
        "INSERT INTO webhooks (id, url, secret, events, active, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            webhook.id,
            webhook.url,
            webhook.secret,
            webhook.events,
            i64::from(webhook.active),
            webhook.created_at,
            webhook.updated_at
        ],
    )
    .map_err(|error| write_error("create webhook", error))?;
    Ok(webhook)
}

pub fn list_webhooks(conn: &Connection) -> Result<Vec<Webhook>> {
    let mut statement = conn
        .prepare(&format!("SELECT {COLS} FROM webhooks ORDER BY created_at"))
        .map_err(|error| internal("prepare webhooks", error))?;
    let rows = statement
        .query_map([], row_to_webhook)
        .map_err(|error| internal("query webhooks", error))?;
    let mut result = Vec::new();
    for row in rows {
        result.push(row.map_err(|error| internal("read webhooks", error))?);
    }
    Ok(result)
}

pub fn get_webhook(conn: &Connection, id: &str) -> Result<Option<Webhook>> {
    let mut statement = conn
        .prepare(&format!("SELECT {COLS} FROM webhooks WHERE id = ?1"))
        .map_err(|error| internal("prepare webhook", error))?;
    let mut rows = statement
        .query_map(params![id], row_to_webhook)
        .map_err(|error| internal("query webhook", error))?;
    match rows.next() {
        Some(Ok(webhook)) => Ok(Some(webhook)),
        Some(Err(error)) => Err(internal("read webhook", error)),
        None => Ok(None),
    }
}

pub fn update_webhook(
    conn: &Connection,
    id: &str,
    request: &UpdateWebhookRequest,
) -> Result<Option<Webhook>> {
    let Some(mut webhook) = get_webhook(conn, id)? else {
        return Ok(None);
    };
    if let Some(value) = &request.url {
        if !(value.starts_with("http://") || value.starts_with("https://")) {
            return Err(pm_core::AppError::BadRequest(
                "webhook url must use http or https".into(),
            ));
        }
        webhook.url = value.clone();
    }
    if let Some(value) = &request.secret {
        webhook.secret = value.clone();
    }
    if let Some(value) = &request.events {
        webhook.events = value.clone();
    }
    if let Some(value) = request.active {
        webhook.active = value;
    }
    webhook.updated_at = now();
    conn.execute(
        "UPDATE webhooks SET url = ?2, secret = ?3, events = ?4, active = ?5, updated_at = ?6 WHERE id = ?1",
        params![
            webhook.id,
            webhook.url,
            webhook.secret,
            webhook.events,
            i64::from(webhook.active),
            webhook.updated_at
        ],
    )
    .map_err(|error| write_error("update webhook", error))?;
    Ok(Some(webhook))
}

pub fn delete_webhook(conn: &Connection, id: &str) -> Result<bool> {
    let count = conn
        .execute("DELETE FROM webhooks WHERE id = ?1", params![id])
        .map_err(|error| write_error("delete webhook", error))?;
    Ok(count > 0)
}

pub fn list_active_webhooks(conn: &Connection) -> Result<Vec<Webhook>> {
    let mut statement = conn
        .prepare(&format!("SELECT {COLS} FROM webhooks WHERE active = 1"))
        .map_err(|error| internal("prepare active webhooks", error))?;
    let rows = statement
        .query_map([], row_to_webhook)
        .map_err(|error| internal("query active webhooks", error))?;
    let mut result = Vec::new();
    for row in rows {
        result.push(row.map_err(|error| internal("read active webhooks", error))?);
    }
    Ok(result)
}

pub fn record_delivery(
    conn: &Connection,
    webhook_id: &str,
    event: &str,
    status: &str,
    detail: &str,
) -> Result<()> {
    conn.execute(
        "INSERT INTO webhook_deliveries (id, webhook_id, event, status, detail, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            Uuid::new_v4().to_string(),
            webhook_id,
            event,
            status,
            detail,
            now()
        ],
    )
    .map_err(|error| write_error("record webhook delivery", error))?;
    Ok(())
}

pub fn list_deliveries(
    conn: &Connection,
    webhook_id: &str,
    limit: i64,
) -> Result<Vec<WebhookDelivery>> {
    let mut statement = conn
        .prepare(
            "SELECT id, webhook_id, event, status, detail, created_at FROM webhook_deliveries
             WHERE webhook_id = ?1 ORDER BY created_at DESC LIMIT ?2",
        )
        .map_err(|error| internal("prepare deliveries", error))?;
    let rows = statement
        .query_map(params![webhook_id, limit.clamp(1, 100)], |row| {
            Ok(WebhookDelivery {
                id: row.get(0)?,
                webhook_id: row.get(1)?,
                event: row.get(2)?,
                status: row.get(3)?,
                detail: row.get(4)?,
                created_at: row.get(5)?,
            })
        })
        .map_err(|error| internal("query deliveries", error))?;
    let mut result = Vec::new();
    for row in rows {
        result.push(row.map_err(|error| internal("read deliveries", error))?);
    }
    Ok(result)
}
