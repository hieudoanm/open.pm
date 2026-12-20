use pm_core::{Result, WatcherLink};
use rusqlite::{Connection, params};

use crate::{internal, now, write_error};

pub fn watch(conn: &Connection, task_id: &str, member_id: &str) -> Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO task_watchers (task_id, member_id, created_at) VALUES (?1, ?2, ?3)",
        params![task_id, member_id, now()],
    )
    .map_err(|error| write_error("watch task", error))?;
    Ok(())
}

pub fn unwatch(conn: &Connection, task_id: &str, member_id: &str) -> Result<bool> {
    let count = conn
        .execute(
            "DELETE FROM task_watchers WHERE task_id = ?1 AND member_id = ?2",
            params![task_id, member_id],
        )
        .map_err(|error| write_error("unwatch task", error))?;
    Ok(count > 0)
}

pub fn list_watchers(conn: &Connection, task_id: &str) -> Result<Vec<String>> {
    let mut statement = conn
        .prepare("SELECT member_id FROM task_watchers WHERE task_id = ?1 ORDER BY member_id")
        .map_err(|error| internal("prepare watchers", error))?;
    let rows = statement
        .query_map(params![task_id], |row| row.get::<_, String>(0))
        .map_err(|error| internal("list watchers", error))?;
    let mut result = Vec::new();
    for row in rows {
        result.push(row.map_err(|error| internal("read watcher", error))?);
    }
    Ok(result)
}

pub fn list_all_watchers(conn: &Connection) -> Result<Vec<WatcherLink>> {
    let mut statement = conn
        .prepare("SELECT task_id, member_id FROM task_watchers")
        .map_err(|error| internal("prepare watchers", error))?;
    let rows = statement
        .query_map([], |row| {
            Ok(WatcherLink {
                task_id: row.get(0)?,
                member_id: row.get(1)?,
            })
        })
        .map_err(|error| internal("list watchers", error))?;
    let mut result = Vec::new();
    for row in rows {
        result.push(row.map_err(|error| internal("read watchers", error))?);
    }
    Ok(result)
}

/// Extracts member ids mentioned as `@Name` in a comment body. Mentioned
/// members are matched case-insensitively against their full display name.
pub fn mentioned_member_ids(
    conn: &Connection,
    workspace_id: &str,
    body: &str,
) -> Result<Vec<String>> {
    let mut result = Vec::new();
    for member in crate::members::list_members(conn, workspace_id)? {
        let needle = format!("@{}", member.name.to_lowercase());
        if body.to_lowercase().contains(&needle) {
            result.push(member.id);
        }
    }
    Ok(result)
}
