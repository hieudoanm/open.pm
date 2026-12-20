//! Card voting: one vote per member per task.

use pm_core::Result;
use rusqlite::{Connection, params};

use crate::{internal, now, write_error};

pub fn add_vote(conn: &Connection, task_id: &str, member_id: &str) -> Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO votes (task_id, member_id, created_at) VALUES (?1, ?2, ?3)",
        params![task_id, member_id, now()],
    )
    .map_err(|error| write_error("add vote", error))?;
    Ok(())
}

pub fn remove_vote(conn: &Connection, task_id: &str, member_id: &str) -> Result<bool> {
    let count = conn
        .execute(
            "DELETE FROM votes WHERE task_id = ?1 AND member_id = ?2",
            params![task_id, member_id],
        )
        .map_err(|error| write_error("remove vote", error))?;
    Ok(count > 0)
}

pub fn voters_for_task(conn: &Connection, task_id: &str) -> Result<Vec<String>> {
    let mut statement = conn
        .prepare("SELECT member_id FROM votes WHERE task_id = ?1 ORDER BY created_at")
        .map_err(|error| internal("prepare voters", error))?;
    let rows = statement
        .query_map(params![task_id], |row| row.get::<_, String>(0))
        .map_err(|error| internal("query voters", error))?;
    let mut voters = Vec::new();
    for row in rows {
        voters.push(row.map_err(|error| internal("read voters", error))?);
    }
    Ok(voters)
}

/// Vote tallies for many tasks at once, for board decoration.
pub fn counts_for_tasks(
    conn: &Connection,
    task_ids: &[String],
) -> Result<std::collections::HashMap<String, (i64, Vec<String>)>> {
    let mut map = std::collections::HashMap::new();
    for task_id in task_ids {
        let voters = voters_for_task(conn, task_id)?;
        if !voters.is_empty() {
            let count = voters.len() as i64;
            map.insert(task_id.clone(), (count, voters));
        }
    }
    Ok(map)
}
