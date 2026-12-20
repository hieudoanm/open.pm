//! Per-user, per-workspace dashboard layout preferences.

use pm_core::{DashboardLayout, Result};
use rusqlite::{Connection, params};

use crate::internal;

pub fn get_layout(
    conn: &Connection,
    user_id: &str,
    workspace_id: &str,
) -> Result<Option<DashboardLayout>> {
    let result = conn.query_row(
        "SELECT user_id, workspace_id, layout, updated_at
         FROM dashboard_layouts WHERE user_id = ?1 AND workspace_id = ?2",
        params![user_id, workspace_id],
        |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        },
    );
    match result {
        Ok((user_id, workspace_id, layout, updated_at)) => Ok(Some(DashboardLayout {
            user_id,
            workspace_id,
            layout: serde_json::from_str(&layout).unwrap_or(serde_json::Value::Null),
            updated_at,
        })),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(error) => Err(internal("read dashboard layout", error)),
    }
}

pub fn put_layout(
    conn: &Connection,
    user_id: &str,
    workspace_id: &str,
    layout: &serde_json::Value,
) -> Result<DashboardLayout> {
    let serialized = serde_json::to_string(layout).unwrap_or_else(|_| "{}".into());
    let timestamp = crate::now();
    conn.execute(
        "INSERT INTO dashboard_layouts (user_id, workspace_id, layout, updated_at)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (user_id, workspace_id) DO UPDATE SET layout = ?3, updated_at = ?4",
        params![user_id, workspace_id, serialized, timestamp],
    )
    .map_err(|error| internal("save dashboard layout", error))?;
    Ok(DashboardLayout {
        user_id: user_id.to_string(),
        workspace_id: workspace_id.to_string(),
        layout: layout.clone(),
        updated_at: timestamp,
    })
}
