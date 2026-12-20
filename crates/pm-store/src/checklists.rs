//! Lightweight checklists nested inside tasks, Trello-style.

use pm_core::{Checklist, ChecklistItem, Result};
use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::{internal, now, write_error};

fn row_to_item(row: &rusqlite::Row) -> rusqlite::Result<ChecklistItem> {
    Ok(ChecklistItem {
        id: row.get(0)?,
        checklist_id: row.get(1)?,
        title: row.get(2)?,
        done: row.get::<_, i64>(3)? != 0,
        position: row.get(4)?,
        created_at: row.get(5)?,
    })
}

pub fn create_checklist(conn: &Connection, task_id: &str, title: &str) -> Result<Checklist> {
    if title.trim().is_empty() {
        return Err(pm_core::AppError::BadRequest(
            "checklist title is required".into(),
        ));
    }
    let checklist = Checklist {
        id: Uuid::new_v4().to_string(),
        task_id: task_id.to_string(),
        title: title.trim().to_string(),
        position: 0,
        created_at: now(),
        items: Vec::new(),
    };
    conn.execute(
        "INSERT INTO checklists (id, task_id, title, position, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![checklist.id, checklist.task_id, checklist.title, checklist.position, checklist.created_at],
    )
    .map_err(|error| write_error("create checklist", error))?;
    Ok(checklist)
}

pub fn list_checklists(conn: &Connection, task_id: &str) -> Result<Vec<Checklist>> {
    let mut statement = conn
        .prepare("SELECT id, task_id, title, position, created_at FROM checklists WHERE task_id = ?1 ORDER BY position, created_at")
        .map_err(|error| internal("prepare checklists", error))?;
    let rows = statement
        .query_map(params![task_id], |row| {
            Ok(Checklist {
                id: row.get(0)?,
                task_id: row.get(1)?,
                title: row.get(2)?,
                position: row.get(3)?,
                created_at: row.get(4)?,
                items: Vec::new(),
            })
        })
        .map_err(|error| internal("query checklists", error))?;
    let mut checklists = Vec::new();
    for row in rows {
        checklists.push(row.map_err(|error| internal("read checklists", error))?);
    }
    for checklist in &mut checklists {
        checklist.items = list_items(conn, &checklist.id)?;
    }
    Ok(checklists)
}

fn list_items(conn: &Connection, checklist_id: &str) -> Result<Vec<ChecklistItem>> {
    let mut statement = conn
        .prepare("SELECT id, checklist_id, title, done, position, created_at FROM checklist_items WHERE checklist_id = ?1 ORDER BY position, created_at")
        .map_err(|error| internal("prepare checklist items", error))?;
    let rows = statement
        .query_map(params![checklist_id], row_to_item)
        .map_err(|error| internal("query checklist items", error))?;
    let mut items = Vec::new();
    for row in rows {
        items.push(row.map_err(|error| internal("read checklist items", error))?);
    }
    Ok(items)
}

pub fn add_item(conn: &Connection, checklist_id: &str, title: &str) -> Result<ChecklistItem> {
    if title.trim().is_empty() {
        return Err(pm_core::AppError::BadRequest(
            "item title is required".into(),
        ));
    }
    let position: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM checklist_items WHERE checklist_id = ?1",
            params![checklist_id],
            |row| row.get(0),
        )
        .map_err(|error| internal("next item position", error))?;
    let item = ChecklistItem {
        id: Uuid::new_v4().to_string(),
        checklist_id: checklist_id.to_string(),
        title: title.trim().to_string(),
        done: false,
        position,
        created_at: now(),
    };
    conn.execute(
        "INSERT INTO checklist_items (id, checklist_id, title, done, position, created_at) VALUES (?1, ?2, ?3, 0, ?4, ?5)",
        params![item.id, item.checklist_id, item.title, item.position, item.created_at],
    )
    .map_err(|error| write_error("add checklist item", error))?;
    Ok(item)
}

pub fn update_item(
    conn: &Connection,
    id: &str,
    title: Option<&str>,
    done: Option<bool>,
) -> Result<Option<ChecklistItem>> {
    let Some(item) = get_item(conn, id)? else {
        return Ok(None);
    };
    let title = title
        .map(str::to_string)
        .unwrap_or_else(|| item.title.clone());
    let done = done.unwrap_or(item.done);
    conn.execute(
        "UPDATE checklist_items SET title = ?2, done = ?3 WHERE id = ?1",
        params![id, title, i64::from(done)],
    )
    .map_err(|error| write_error("update checklist item", error))?;
    get_item(conn, id)
}

fn get_item(conn: &Connection, id: &str) -> Result<Option<ChecklistItem>> {
    let mut statement = conn
        .prepare("SELECT id, checklist_id, title, done, position, created_at FROM checklist_items WHERE id = ?1")
        .map_err(|error| internal("prepare item", error))?;
    let mut rows = statement
        .query_map(params![id], row_to_item)
        .map_err(|error| internal("query item", error))?;
    match rows.next() {
        Some(Ok(item)) => Ok(Some(item)),
        Some(Err(error)) => Err(internal("read item", error)),
        None => Ok(None),
    }
}

pub fn delete_item(conn: &Connection, id: &str) -> Result<bool> {
    let count = conn
        .execute("DELETE FROM checklist_items WHERE id = ?1", params![id])
        .map_err(|error| write_error("delete checklist item", error))?;
    Ok(count > 0)
}

pub fn delete_checklist(conn: &Connection, id: &str) -> Result<bool> {
    let count = conn
        .execute("DELETE FROM checklists WHERE id = ?1", params![id])
        .map_err(|error| write_error("delete checklist", error))?;
    Ok(count > 0)
}

/// Aggregate progress per task: (done, total). Used to decorate task listings
/// so board cards can render checklist badges without N+1 queries.
pub fn progress_for_tasks(
    conn: &Connection,
    task_ids: &[String],
) -> Result<std::collections::HashMap<String, (i64, i64)>> {
    let mut map = std::collections::HashMap::new();
    for task_id in task_ids {
        let (done, total): (i64, i64) = conn
            .query_row(
                "SELECT COALESCE(SUM(i.done), 0), COUNT(i.id)
                 FROM checklist_items i
                 JOIN checklists c ON c.id = i.checklist_id
                 WHERE c.task_id = ?1",
                params![task_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(|error| internal("checklist progress", error))?;
        if total > 0 {
            map.insert(task_id.clone(), (done, total));
        }
    }
    Ok(map)
}
