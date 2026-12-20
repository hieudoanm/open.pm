use pm_core::{Notification, Result};
use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::{internal, now, write_error};

const COLS: &str = "id, member_id, task_id, kind, message, read_at, created_at";

fn row_to_notification(row: &rusqlite::Row) -> rusqlite::Result<Notification> {
    Ok(Notification {
        id: row.get(0)?,
        member_id: row.get(1)?,
        task_id: row.get(2)?,
        kind: row.get(3)?,
        message: row.get(4)?,
        read_at: row.get(5)?,
        created_at: row.get(6)?,
    })
}

pub fn create_notification(
    conn: &Connection,
    member_id: &str,
    task_id: Option<&str>,
    kind: &str,
    message: &str,
) -> Result<Notification> {
    let notification = Notification {
        id: Uuid::new_v4().to_string(),
        member_id: member_id.to_string(),
        task_id: task_id.map(str::to_string),
        kind: kind.to_string(),
        message: message.to_string(),
        read_at: None,
        created_at: now(),
    };
    conn.execute(
        "INSERT INTO notifications (id, member_id, task_id, kind, message, read_at, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6)",
        params![
            notification.id,
            notification.member_id,
            notification.task_id,
            notification.kind,
            notification.message,
            notification.created_at
        ],
    )
    .map_err(|error| write_error("create notification", error))?;
    Ok(notification)
}

pub fn list_notifications(
    conn: &Connection,
    member_id: &str,
    unread_only: bool,
    limit: i64,
) -> Result<Vec<Notification>> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT {COLS} FROM notifications
             WHERE member_id = ?1 AND (?2 = 0 OR read_at IS NULL)
             ORDER BY created_at DESC LIMIT ?3"
        ))
        .map_err(|error| internal("prepare notifications", error))?;
    let rows = statement
        .query_map(
            params![member_id, i64::from(unread_only), limit.clamp(1, 200)],
            row_to_notification,
        )
        .map_err(|error| internal("query notifications", error))?;
    let mut result = Vec::new();
    for row in rows {
        result.push(row.map_err(|error| internal("read notifications", error))?);
    }
    Ok(result)
}

pub fn unread_count(conn: &Connection, member_id: &str) -> Result<i64> {
    conn.query_row(
        "SELECT COUNT(*) FROM notifications WHERE member_id = ?1 AND read_at IS NULL",
        params![member_id],
        |row| row.get(0),
    )
    .map_err(|error| internal("unread count", error))
}

pub fn mark_read(conn: &Connection, id: &str, member_id: &str) -> Result<bool> {
    let count = conn
        .execute(
            "UPDATE notifications SET read_at = ?3 WHERE id = ?1 AND member_id = ?2 AND read_at IS NULL",
            params![id, member_id, now()],
        )
        .map_err(|error| write_error("mark notification read", error))?;
    Ok(count > 0)
}

pub fn mark_all_read(conn: &Connection, member_id: &str) -> Result<i64> {
    let count = conn
        .execute(
            "UPDATE notifications SET read_at = ?2 WHERE member_id = ?1 AND read_at IS NULL",
            params![member_id, now()],
        )
        .map_err(|error| write_error("mark notifications read", error))?;
    Ok(count as i64)
}

/// Notifies a task's assignee plus every watcher, deduplicated. Shared by the
/// automation engine and the due-date escalation pass.
pub fn notify_task_participants(
    conn: &Connection,
    task_id: &str,
    kind: &str,
    message: &str,
) -> Result<()> {
    let mut recipients: Vec<String> = Vec::new();
    let assignee: Option<String> = conn
        .query_row(
            "SELECT assignee_id FROM tasks WHERE id = ?1",
            params![task_id],
            |row| row.get(0),
        )
        .unwrap_or(None);
    if let Some(assignee) = assignee {
        recipients.push(assignee);
    }
    let mut statement = conn
        .prepare("SELECT member_id FROM task_watchers WHERE task_id = ?1")
        .map_err(|error| internal("prepare watchers", error))?;
    let rows = statement
        .query_map(params![task_id], |row| row.get::<_, String>(0))
        .map_err(|error| internal("query watchers", error))?;
    for row in rows {
        let member = row.map_err(|error| internal("read watchers", error))?;
        if !recipients.contains(&member) {
            recipients.push(member);
        }
    }
    for member in recipients {
        create_notification(conn, &member, Some(task_id), kind, message)?;
    }
    Ok(())
}
