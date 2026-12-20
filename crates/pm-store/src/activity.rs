use pm_core::{Activity, ActivityQuery, Result};
use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::{internal, now};

fn row_to_activity(row: &rusqlite::Row) -> rusqlite::Result<Activity> {
    Ok(Activity {
        id: row.get(0)?,
        project_id: row.get(1)?,
        task_id: row.get(2)?,
        actor_id: row.get(3)?,
        action: row.get(4)?,
        message: row.get(5)?,
        created_at: row.get(6)?,
    })
}

pub fn record_activity(
    conn: &Connection,
    project_id: Option<&str>,
    task_id: Option<&str>,
    actor_id: Option<&str>,
    action: &str,
    message: &str,
) -> Result<Activity> {
    let activity = Activity {
        id: Uuid::new_v4().to_string(),
        project_id: project_id.map(str::to_string),
        task_id: task_id.map(str::to_string),
        actor_id: actor_id.map(str::to_string),
        action: action.to_string(),
        message: message.to_string(),
        created_at: now(),
    };
    conn.execute(
        "INSERT INTO activity (id, project_id, task_id, actor_id, action, message, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            activity.id,
            activity.project_id,
            activity.task_id,
            activity.actor_id,
            activity.action,
            activity.message,
            activity.created_at
        ],
    )
    .map_err(|error| internal("record activity", error))?;
    Ok(activity)
}

pub fn list_activity(
    conn: &Connection,
    workspace_id: &str,
    query: &ActivityQuery,
) -> Result<Vec<Activity>> {
    let limit = query.limit.unwrap_or(100).clamp(1, 500);
    let mut statement = conn
        .prepare(
            "SELECT id, project_id, task_id, actor_id, action, message, created_at
             FROM activity
             WHERE (?1 IS NULL OR project_id = ?1)
               AND (project_id IS NULL OR project_id IN
                    (SELECT id FROM projects WHERE workspace_id = ?3))
             ORDER BY created_at DESC LIMIT ?2",
        )
        .map_err(|error| internal("prepare activity", error))?;
    let rows = statement
        .query_map(
            params![query.project_id, limit, workspace_id],
            row_to_activity,
        )
        .map_err(|error| internal("query activity", error))?;
    let mut activity = Vec::new();
    for row in rows {
        activity.push(row.map_err(|error| internal("read activity", error))?);
    }
    Ok(activity)
}
