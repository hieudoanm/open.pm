use pm_core::{Result, Task, TaskDependency};
use rusqlite::{Connection, params};

use crate::{internal, now, tasks, write_error};

/// Walks the blocker chain upward from `blocker_id`. Adding `blocker blocks
/// blocked` would create a cycle if `blocked` already blocks `blocker`,
/// directly or transitively.
fn creates_cycle(conn: &Connection, blocker_id: &str, blocked_id: &str) -> Result<bool> {
    let mut frontier = vec![blocker_id.to_string()];
    let mut seen = std::collections::HashSet::new();
    while let Some(current) = frontier.pop() {
        if current == blocked_id {
            return Ok(true);
        }
        if !seen.insert(current.clone()) {
            continue;
        }
        let mut statement = conn
            .prepare("SELECT blocker_id FROM task_dependencies WHERE blocked_id = ?1")
            .map_err(|error| internal("prepare dependency walk", error))?;
        let rows = statement
            .query_map(params![current], |row| row.get::<_, String>(0))
            .map_err(|error| internal("walk dependencies", error))?;
        for row in rows {
            frontier.push(row.map_err(|error| internal("read dependency walk", error))?);
        }
    }
    Ok(false)
}

pub fn add_dependency(
    conn: &Connection,
    blocker_id: &str,
    blocked_id: &str,
) -> Result<TaskDependency> {
    if blocker_id == blocked_id {
        return Err(pm_core::AppError::BadRequest(
            "a task cannot block itself".into(),
        ));
    }
    if tasks::get_task(conn, blocker_id)?.is_none() {
        return Err(pm_core::AppError::NotFound("blocker task not found".into()));
    }
    if tasks::get_task(conn, blocked_id)?.is_none() {
        return Err(pm_core::AppError::NotFound("blocked task not found".into()));
    }
    if creates_cycle(conn, blocker_id, blocked_id)? {
        return Err(pm_core::AppError::Conflict(
            "dependency would create a cycle".into(),
        ));
    }
    let dependency = TaskDependency {
        blocker_id: blocker_id.to_string(),
        blocked_id: blocked_id.to_string(),
        created_at: now(),
    };
    conn.execute(
        "INSERT OR IGNORE INTO task_dependencies (blocker_id, blocked_id, created_at) VALUES (?1, ?2, ?3)",
        params![dependency.blocker_id, dependency.blocked_id, dependency.created_at],
    )
    .map_err(|error| write_error("add dependency", error))?;
    Ok(dependency)
}

pub fn remove_dependency(conn: &Connection, blocker_id: &str, blocked_id: &str) -> Result<bool> {
    let count = conn
        .execute(
            "DELETE FROM task_dependencies WHERE blocker_id = ?1 AND blocked_id = ?2",
            params![blocker_id, blocked_id],
        )
        .map_err(|error| write_error("remove dependency", error))?;
    Ok(count > 0)
}

fn dependency_tasks(conn: &Connection, task_id: &str, direction: &str) -> Result<Vec<Task>> {
    let (join_column, filter_column) = if direction == "blockers" {
        ("blocker_id", "blocked_id")
    } else {
        ("blocked_id", "blocker_id")
    };
    let mut statement = conn
        .prepare(&format!(
            "SELECT task_id FROM (SELECT {join_column} AS task_id FROM task_dependencies WHERE {filter_column} = ?1)"
        ))
        .map_err(|error| internal("prepare dependency list", error))?;
    let rows = statement
        .query_map(params![task_id], |row| row.get::<_, String>(0))
        .map_err(|error| internal("list dependencies", error))?;
    let mut result = Vec::new();
    for row in rows {
        let id = row.map_err(|error| internal("read dependency", error))?;
        if let Some(task) = tasks::get_task(conn, &id)? {
            result.push(task);
        }
    }
    Ok(result)
}

pub fn list_blockers(conn: &Connection, task_id: &str) -> Result<Vec<Task>> {
    dependency_tasks(conn, task_id, "blockers")
}

pub fn list_blocked(conn: &Connection, task_id: &str) -> Result<Vec<Task>> {
    dependency_tasks(conn, task_id, "blocked")
}

pub fn list_all_dependencies(conn: &Connection) -> Result<Vec<TaskDependency>> {
    let mut statement = conn
        .prepare("SELECT blocker_id, blocked_id, created_at FROM task_dependencies")
        .map_err(|error| internal("prepare dependencies", error))?;
    let rows = statement
        .query_map([], |row| {
            Ok(TaskDependency {
                blocker_id: row.get(0)?,
                blocked_id: row.get(1)?,
                created_at: row.get(2)?,
            })
        })
        .map_err(|error| internal("query dependencies", error))?;
    let mut result = Vec::new();
    for row in rows {
        result.push(row.map_err(|error| internal("read dependencies", error))?);
    }
    Ok(result)
}
