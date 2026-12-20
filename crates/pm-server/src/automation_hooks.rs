//! Thin glue between mutation handlers and the automation engine. Failures
//! are logged, never propagated — automation must never break user writes.

use pm_core::Task;
use rusqlite::Connection;

pub fn after_task_created(conn: &Connection, workspace_id: &str, task: &Task) {
    if let Err(error) =
        pm_store::automation::evaluate_task_event(conn, workspace_id, task, "task_created")
    {
        eprintln!("automation evaluation failed: {error}");
    }
}

pub fn after_status_change(conn: &Connection, workspace_id: &str, task: &Task) {
    if let Err(error) =
        pm_store::automation::evaluate_task_event(conn, workspace_id, task, "status_change")
    {
        eprintln!("automation evaluation failed: {error}");
    }
}

/// Periodic pass shared with the escalation loop.
pub async fn automation_pass(pool: &deadpool::managed::Pool<pm_store::ConnectionManager>) {
    let Ok(conn) = pool.get().await else {
        return;
    };
    // Rules carry no workspace column; resolve each project's workspace lazily.
    let workspaces: Vec<String> = conn
        .prepare("SELECT DISTINCT workspace_id FROM projects WHERE workspace_id IS NOT NULL")
        .and_then(|mut statement| {
            let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
            Ok(rows.filter_map(std::result::Result::ok).collect())
        })
        .unwrap_or_default();
    for workspace in workspaces {
        if let Err(error) = pm_store::automation::run_scheduled(&conn, &workspace) {
            eprintln!("automation pass failed for {workspace}: {error}");
        }
    }
}
