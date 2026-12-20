//! Shared collaboration side effects: auto-watch, assignment/mention/watcher
//! notifications. Handlers call these small helpers after successful mutations
//! so the behavior stays consistent across endpoints.

use pm_core::Result;
use pm_store::{notifications, watchers};
use rusqlite::Connection;

pub fn auto_watch(conn: &Connection, task_id: &str, member_id: Option<&str>) {
    if let Some(member) = member_id {
        let _ = watchers::watch(conn, task_id, member);
    }
}

pub fn notify_assignment(
    conn: &Connection,
    task_id: &str,
    task_title: &str,
    assignee: Option<&str>,
    actor: Option<&str>,
) -> Result<()> {
    let Some(assignee) = assignee else {
        return Ok(());
    };
    if Some(assignee) == actor {
        return Ok(());
    }
    notifications::create_notification(
        conn,
        assignee,
        Some(task_id),
        "assignment",
        &format!("You were assigned to “{task_title}”"),
    )?;
    Ok(())
}

pub fn notify_mentions(
    conn: &Connection,
    workspace_id: &str,
    task_id: &str,
    task_title: &str,
    body: &str,
    actor: Option<&str>,
) -> Result<()> {
    for member_id in watchers::mentioned_member_ids(conn, workspace_id, body)? {
        if Some(member_id.as_str()) == actor {
            continue;
        }
        notifications::create_notification(
            conn,
            &member_id,
            Some(task_id),
            "mention",
            &format!("You were mentioned in a comment on “{task_title}”"),
        )?;
        auto_watch(conn, task_id, Some(&member_id));
    }
    Ok(())
}

/// Notifies watchers about task activity, skipping the acting member and any
/// member already notified through a more specific trigger.
pub fn notify_watchers(
    conn: &Connection,
    task_id: &str,
    task_title: &str,
    kind: &str,
    message_suffix: &str,
    actor: Option<&str>,
    skip: &[String],
) -> Result<()> {
    for member_id in watchers::list_watchers(conn, task_id)? {
        if Some(member_id.as_str()) == actor || skip.contains(&member_id) {
            continue;
        }
        notifications::create_notification(
            conn,
            &member_id,
            Some(task_id),
            kind,
            &format!("“{task_title}” {message_suffix}"),
        )?;
    }
    Ok(())
}
