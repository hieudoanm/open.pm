use pm_core::{CreateSavedViewRequest, Result, SavedView, UpdateSavedViewRequest};
use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::{internal, now, write_error};

const COLS: &str = "id, user_id, name, view, filters, created_at, updated_at";

fn row_to_view(row: &rusqlite::Row) -> rusqlite::Result<SavedView> {
    let filters_raw: String = row.get(4)?;
    Ok(SavedView {
        id: row.get(0)?,
        user_id: row.get(1)?,
        name: row.get(2)?,
        view: row.get(3)?,
        filters: serde_json::from_str(&filters_raw).unwrap_or_else(|_| serde_json::json!({})),
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
    })
}

pub fn create_saved_view(
    conn: &Connection,
    user_id: &str,
    request: &CreateSavedViewRequest,
) -> Result<SavedView> {
    if request.name.trim().is_empty() || request.view.trim().is_empty() {
        return Err(pm_core::AppError::BadRequest(
            "view name and target view are required".into(),
        ));
    }
    let timestamp = now();
    let view = SavedView {
        id: Uuid::new_v4().to_string(),
        user_id: user_id.to_string(),
        name: request.name.trim().to_string(),
        view: request.view.trim().to_string(),
        filters: request.filters.clone(),
        created_at: timestamp.clone(),
        updated_at: timestamp,
    };
    conn.execute(
        "INSERT INTO saved_views (id, user_id, name, view, filters, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            view.id,
            view.user_id,
            view.name,
            view.view,
            serde_json::to_string(&view.filters).unwrap_or_else(|_| "{}".into()),
            view.created_at,
            view.updated_at
        ],
    )
    .map_err(|error| write_error("create saved view", error))?;
    Ok(view)
}

pub fn list_saved_views(conn: &Connection, user_id: &str) -> Result<Vec<SavedView>> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT {COLS} FROM saved_views WHERE user_id = ?1 ORDER BY name"
        ))
        .map_err(|error| internal("prepare saved views", error))?;
    let rows = statement
        .query_map(params![user_id], row_to_view)
        .map_err(|error| internal("query saved views", error))?;
    let mut result = Vec::new();
    for row in rows {
        result.push(row.map_err(|error| internal("read saved views", error))?);
    }
    Ok(result)
}

pub fn get_saved_view(conn: &Connection, id: &str) -> Result<Option<SavedView>> {
    let mut statement = conn
        .prepare(&format!("SELECT {COLS} FROM saved_views WHERE id = ?1"))
        .map_err(|error| internal("prepare saved view", error))?;
    let mut rows = statement
        .query_map(params![id], row_to_view)
        .map_err(|error| internal("query saved view", error))?;
    match rows.next() {
        Some(Ok(view)) => Ok(Some(view)),
        Some(Err(error)) => Err(internal("read saved view", error)),
        None => Ok(None),
    }
}

pub fn update_saved_view(
    conn: &Connection,
    id: &str,
    user_id: &str,
    request: &UpdateSavedViewRequest,
) -> Result<Option<SavedView>> {
    let Some(mut view) = get_saved_view(conn, id)? else {
        return Ok(None);
    };
    if view.user_id != user_id {
        return Err(pm_core::AppError::Forbidden(
            "only the owner can change this saved view".into(),
        ));
    }
    if let Some(value) = &request.name {
        if value.trim().is_empty() {
            return Err(pm_core::AppError::BadRequest(
                "view name cannot be empty".into(),
            ));
        }
        view.name = value.trim().to_string();
    }
    if let Some(value) = &request.filters {
        view.filters = value.clone();
    }
    view.updated_at = now();
    conn.execute(
        "UPDATE saved_views SET name = ?2, filters = ?3, updated_at = ?4 WHERE id = ?1",
        params![
            view.id,
            view.name,
            serde_json::to_string(&view.filters).unwrap_or_else(|_| "{}".into()),
            view.updated_at
        ],
    )
    .map_err(|error| write_error("update saved view", error))?;
    Ok(Some(view))
}

pub fn delete_saved_view(conn: &Connection, id: &str, user_id: &str) -> Result<bool> {
    let count = conn
        .execute(
            "DELETE FROM saved_views WHERE id = ?1 AND user_id = ?2",
            params![id, user_id],
        )
        .map_err(|error| write_error("delete saved view", error))?;
    Ok(count > 0)
}
