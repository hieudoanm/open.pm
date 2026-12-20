use pm_core::{
    CreateLabelRequest, CreateSprintRequest, Label, Result, Sprint, UpdateLabelRequest,
    UpdateSprintRequest,
};
use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::{internal, now, write_error};

const SPRINT_COLS: &str =
    "id, project_id, name, goal, status, start_date, end_date, created_at, updated_at";
const LABEL_COLS: &str = "id, workspace_id, name, color, created_at, updated_at";

fn row_to_sprint(row: &rusqlite::Row) -> rusqlite::Result<Sprint> {
    Ok(Sprint {
        id: row.get(0)?,
        project_id: row.get(1)?,
        name: row.get(2)?,
        goal: row.get(3)?,
        status: row.get(4)?,
        start_date: row.get(5)?,
        end_date: row.get(6)?,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
    })
}

fn row_to_label(row: &rusqlite::Row) -> rusqlite::Result<Label> {
    Ok(Label {
        id: row.get(0)?,
        workspace_id: row.get(1)?,
        name: row.get(2)?,
        color: row.get(3)?,
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
    })
}

pub fn create_sprint(conn: &Connection, request: &CreateSprintRequest) -> Result<Sprint> {
    if request.name.trim().is_empty() {
        return Err(pm_core::AppError::BadRequest(
            "sprint name is required".into(),
        ));
    }
    let timestamp = now();
    let sprint = Sprint {
        id: Uuid::new_v4().to_string(),
        project_id: request.project_id.clone(),
        name: request.name.trim().to_string(),
        goal: request.goal.trim().to_string(),
        status: request.status.clone(),
        start_date: request.start_date.clone(),
        end_date: request.end_date.clone(),
        created_at: timestamp.clone(),
        updated_at: timestamp,
    };
    conn.execute(
        "INSERT INTO sprints (id, project_id, name, goal, status, start_date, end_date, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            sprint.id,
            sprint.project_id,
            sprint.name,
            sprint.goal,
            sprint.status,
            sprint.start_date,
            sprint.end_date,
            sprint.created_at,
            sprint.updated_at
        ],
    )
    .map_err(|error| write_error("create sprint", error))?;
    Ok(sprint)
}

pub fn get_sprint(conn: &Connection, id: &str) -> Result<Option<Sprint>> {
    let mut statement = conn
        .prepare(&format!("SELECT {SPRINT_COLS} FROM sprints WHERE id = ?1"))
        .map_err(|error| internal("prepare sprint", error))?;
    let mut rows = statement
        .query_map(params![id], row_to_sprint)
        .map_err(|error| internal("query sprint", error))?;
    match rows.next() {
        Some(Ok(sprint)) => Ok(Some(sprint)),
        Some(Err(error)) => Err(internal("read sprint", error)),
        None => Ok(None),
    }
}

pub fn list_sprints(conn: &Connection, project_id: Option<&str>) -> Result<Vec<Sprint>> {
    let sql = if project_id.is_some() {
        format!("SELECT {SPRINT_COLS} FROM sprints WHERE project_id = ?1 ORDER BY start_date, name")
    } else {
        format!("SELECT {SPRINT_COLS} FROM sprints ORDER BY start_date, name")
    };
    let mut statement = conn
        .prepare(&sql)
        .map_err(|error| internal("prepare sprints", error))?;
    let rows = if let Some(project_id) = project_id {
        statement
            .query_map(params![project_id], row_to_sprint)
            .map_err(|error| internal("query sprints", error))?
    } else {
        statement
            .query_map([], row_to_sprint)
            .map_err(|error| internal("query sprints", error))?
    };
    let mut sprints = Vec::new();
    for row in rows {
        sprints.push(row.map_err(|error| internal("read sprints", error))?);
    }
    Ok(sprints)
}

pub fn update_sprint(
    conn: &Connection,
    id: &str,
    request: &UpdateSprintRequest,
) -> Result<Option<Sprint>> {
    let Some(mut sprint) = get_sprint(conn, id)? else {
        return Ok(None);
    };
    if let Some(value) = &request.project_id {
        sprint.project_id = value.clone();
    }
    if let Some(value) = &request.name {
        sprint.name = value.trim().to_string();
    }
    if let Some(value) = &request.goal {
        sprint.goal = value.trim().to_string();
    }
    if let Some(value) = &request.status {
        sprint.status = value.clone();
    }
    if let Some(value) = &request.start_date {
        sprint.start_date = value.clone();
    }
    if let Some(value) = &request.end_date {
        sprint.end_date = value.clone();
    }
    sprint.updated_at = now();
    conn.execute(
        "UPDATE sprints SET project_id = ?2, name = ?3, goal = ?4, status = ?5,
         start_date = ?6, end_date = ?7, updated_at = ?8 WHERE id = ?1",
        params![
            sprint.id,
            sprint.project_id,
            sprint.name,
            sprint.goal,
            sprint.status,
            sprint.start_date,
            sprint.end_date,
            sprint.updated_at
        ],
    )
    .map_err(|error| write_error("update sprint", error))?;
    Ok(Some(sprint))
}

pub fn delete_sprint(conn: &Connection, id: &str) -> Result<bool> {
    let count = conn
        .execute("DELETE FROM sprints WHERE id = ?1", params![id])
        .map_err(|error| write_error("delete sprint", error))?;
    Ok(count > 0)
}

pub fn create_label(
    conn: &Connection,
    workspace_id: &str,
    request: &CreateLabelRequest,
) -> Result<Label> {
    if request.name.trim().is_empty() {
        return Err(pm_core::AppError::BadRequest(
            "label name is required".into(),
        ));
    }
    let timestamp = now();
    let label = Label {
        id: Uuid::new_v4().to_string(),
        workspace_id: workspace_id.to_string(),
        name: request.name.trim().to_string(),
        color: request.color.clone(),
        created_at: timestamp.clone(),
        updated_at: timestamp,
    };
    conn.execute(
        "INSERT INTO labels (id, workspace_id, name, color, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            label.id,
            label.workspace_id,
            label.name,
            label.color,
            label.created_at,
            label.updated_at
        ],
    )
    .map_err(|error| write_error("create label", error))?;
    Ok(label)
}

pub fn list_labels(conn: &Connection, workspace_id: &str) -> Result<Vec<Label>> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT {LABEL_COLS} FROM labels WHERE workspace_id = ?1 ORDER BY name COLLATE NOCASE"
        ))
        .map_err(|error| internal("prepare labels", error))?;
    let rows = statement
        .query_map(params![workspace_id], row_to_label)
        .map_err(|error| internal("query labels", error))?;
    let mut labels = Vec::new();
    for row in rows {
        labels.push(row.map_err(|error| internal("read labels", error))?);
    }
    Ok(labels)
}

pub fn update_label(
    conn: &Connection,
    id: &str,
    request: &UpdateLabelRequest,
) -> Result<Option<Label>> {
    let existing = {
        let mut statement = conn
            .prepare(&format!("SELECT {LABEL_COLS} FROM labels WHERE id = ?1"))
            .map_err(|error| internal("prepare label", error))?;
        let mut rows = statement
            .query_map(params![id], row_to_label)
            .map_err(|error| internal("query label", error))?;
        match rows.next() {
            Some(Ok(label)) => label,
            Some(Err(error)) => return Err(internal("read label", error)),
            None => return Ok(None),
        }
    };
    let mut label = existing;
    if let Some(value) = &request.name {
        label.name = value.trim().to_string();
    }
    if let Some(value) = &request.color {
        label.color = value.clone();
    }
    label.updated_at = now();
    conn.execute(
        "UPDATE labels SET name = ?2, color = ?3, updated_at = ?4 WHERE id = ?1",
        params![label.id, label.name, label.color, label.updated_at],
    )
    .map_err(|error| write_error("update label", error))?;
    Ok(Some(label))
}

pub fn delete_label(conn: &Connection, id: &str) -> Result<bool> {
    let count = conn
        .execute("DELETE FROM labels WHERE id = ?1", params![id])
        .map_err(|error| write_error("delete label", error))?;
    Ok(count > 0)
}
