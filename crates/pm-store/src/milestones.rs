use pm_core::{CreateMilestoneRequest, Milestone, Result, UpdateMilestoneRequest};
use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::{internal, now, write_error};

const COLS: &str = "id, project_id, name, date, color, created_at, updated_at";

fn row_to_milestone(row: &rusqlite::Row) -> rusqlite::Result<Milestone> {
    Ok(Milestone {
        id: row.get(0)?,
        project_id: row.get(1)?,
        name: row.get(2)?,
        date: row.get(3)?,
        color: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
    })
}

pub fn create_milestone(conn: &Connection, request: &CreateMilestoneRequest) -> Result<Milestone> {
    if request.name.trim().is_empty() || request.date.trim().is_empty() {
        return Err(pm_core::AppError::BadRequest(
            "milestone name and date are required".into(),
        ));
    }
    let timestamp = now();
    let milestone = Milestone {
        id: Uuid::new_v4().to_string(),
        project_id: request.project_id.clone(),
        name: request.name.trim().to_string(),
        date: request.date.clone(),
        color: request.color.clone(),
        created_at: timestamp.clone(),
        updated_at: timestamp,
    };
    conn.execute(
        "INSERT INTO milestones (id, project_id, name, date, color, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            milestone.id,
            milestone.project_id,
            milestone.name,
            milestone.date,
            milestone.color,
            milestone.created_at,
            milestone.updated_at
        ],
    )
    .map_err(|error| write_error("create milestone", error))?;
    Ok(milestone)
}

pub fn list_milestones(conn: &Connection, project_id: Option<&str>) -> Result<Vec<Milestone>> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT {COLS} FROM milestones WHERE (?1 IS NULL OR project_id = ?1) ORDER BY date"
        ))
        .map_err(|error| internal("prepare milestones", error))?;
    let rows = statement
        .query_map(params![project_id], row_to_milestone)
        .map_err(|error| internal("query milestones", error))?;
    let mut result = Vec::new();
    for row in rows {
        result.push(row.map_err(|error| internal("read milestones", error))?);
    }
    Ok(result)
}

pub fn get_milestone(conn: &Connection, id: &str) -> Result<Option<Milestone>> {
    let mut statement = conn
        .prepare(&format!("SELECT {COLS} FROM milestones WHERE id = ?1"))
        .map_err(|error| internal("prepare milestone", error))?;
    let mut rows = statement
        .query_map(params![id], row_to_milestone)
        .map_err(|error| internal("query milestone", error))?;
    match rows.next() {
        Some(Ok(milestone)) => Ok(Some(milestone)),
        Some(Err(error)) => Err(internal("read milestone", error)),
        None => Ok(None),
    }
}

pub fn update_milestone(
    conn: &Connection,
    id: &str,
    request: &UpdateMilestoneRequest,
) -> Result<Option<Milestone>> {
    let Some(mut milestone) = get_milestone(conn, id)? else {
        return Ok(None);
    };
    if let Some(value) = &request.name {
        if value.trim().is_empty() {
            return Err(pm_core::AppError::BadRequest(
                "milestone name cannot be empty".into(),
            ));
        }
        milestone.name = value.trim().to_string();
    }
    if let Some(value) = &request.date {
        milestone.date = value.clone();
    }
    if let Some(value) = &request.color {
        milestone.color = value.clone();
    }
    milestone.updated_at = now();
    conn.execute(
        "UPDATE milestones SET name = ?2, date = ?3, color = ?4, updated_at = ?5 WHERE id = ?1",
        params![
            milestone.id,
            milestone.name,
            milestone.date,
            milestone.color,
            milestone.updated_at
        ],
    )
    .map_err(|error| write_error("update milestone", error))?;
    Ok(Some(milestone))
}

pub fn delete_milestone(conn: &Connection, id: &str) -> Result<bool> {
    let count = conn
        .execute("DELETE FROM milestones WHERE id = ?1", params![id])
        .map_err(|error| write_error("delete milestone", error))?;
    Ok(count > 0)
}
