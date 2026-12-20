use pm_core::{CreateProjectRequest, Project, Result, UpdateProjectRequest};
use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::{internal, now, write_error};

const COLS: &str = "id, workspace_id, key, name, description, status, lead_id, color, start_date, due_date, created_at, updated_at, workflow_rules";

fn row_to_project(row: &rusqlite::Row) -> rusqlite::Result<Project> {
    Ok(Project {
        id: row.get(0)?,
        workspace_id: row.get(1)?,
        key: row.get(2)?,
        name: row.get(3)?,
        description: row.get(4)?,
        status: row.get(5)?,
        lead_id: row.get(6)?,
        color: row.get(7)?,
        start_date: row.get(8)?,
        due_date: row.get(9)?,
        created_at: row.get(10)?,
        updated_at: row.get(11)?,
        workflow_rules: row
            .get::<_, String>(12)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or(serde_json::Value::Null),
    })
}

pub fn create_project(
    conn: &Connection,
    workspace_id: &str,
    request: &CreateProjectRequest,
) -> Result<Project> {
    if request.key.trim().is_empty() || request.name.trim().is_empty() {
        return Err(pm_core::AppError::BadRequest(
            "project key and name are required".into(),
        ));
    }
    let timestamp = now();
    let project = Project {
        id: Uuid::new_v4().to_string(),
        workspace_id: workspace_id.to_string(),
        key: request.key.trim().to_uppercase(),
        name: request.name.trim().to_string(),
        description: request.description.trim().to_string(),
        status: request.status.clone(),
        lead_id: request.lead_id.clone(),
        color: request.color.clone(),
        start_date: request.start_date.clone(),
        due_date: request.due_date.clone(),
        created_at: timestamp.clone(),
        updated_at: timestamp,
        workflow_rules: serde_json::json!({}),
    };
    conn.execute(
        "INSERT INTO projects (id, workspace_id, key, name, description, status, lead_id, color, start_date, due_date, created_at, updated_at, workflow_rules)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            project.id,
            project.workspace_id,
            project.key,
            project.name,
            project.description,
            project.status,
            project.lead_id,
            project.color,
            project.start_date,
            project.due_date,
            project.created_at,
            project.updated_at,
            serde_json::to_string(&project.workflow_rules).unwrap_or_else(|_| "{}".into())
        ],
    )
    .map_err(|error| write_error("create project", error))?;
    Ok(project)
}

pub fn get_project(conn: &Connection, id: &str) -> Result<Option<Project>> {
    let mut statement = conn
        .prepare(&format!("SELECT {COLS} FROM projects WHERE id = ?1"))
        .map_err(|error| internal("prepare project", error))?;
    let mut rows = statement
        .query_map(params![id], row_to_project)
        .map_err(|error| internal("query project", error))?;
    match rows.next() {
        Some(Ok(project)) => Ok(Some(project)),
        Some(Err(error)) => Err(internal("read project", error)),
        None => Ok(None),
    }
}

pub fn list_projects(conn: &Connection, workspace_id: &str) -> Result<Vec<Project>> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT {COLS} FROM projects WHERE workspace_id = ?1 ORDER BY status = 'archived', name COLLATE NOCASE"
        ))
        .map_err(|error| internal("prepare projects", error))?;
    let rows = statement
        .query_map(params![workspace_id], row_to_project)
        .map_err(|error| internal("query projects", error))?;
    let mut projects = Vec::new();
    for row in rows {
        projects.push(row.map_err(|error| internal("read projects", error))?);
    }
    Ok(projects)
}

pub fn update_project(
    conn: &Connection,
    id: &str,
    request: &UpdateProjectRequest,
) -> Result<Option<Project>> {
    let Some(mut project) = get_project(conn, id)? else {
        return Ok(None);
    };
    if let Some(value) = &request.key {
        if value.trim().is_empty() {
            return Err(pm_core::AppError::BadRequest(
                "project key cannot be empty".into(),
            ));
        }
        project.key = value.trim().to_uppercase();
    }
    if let Some(value) = &request.name {
        if value.trim().is_empty() {
            return Err(pm_core::AppError::BadRequest(
                "project name cannot be empty".into(),
            ));
        }
        project.name = value.trim().to_string();
    }
    if let Some(value) = &request.description {
        project.description = value.trim().to_string();
    }
    if let Some(value) = &request.status {
        project.status = value.clone();
    }
    if let Some(value) = &request.lead_id {
        project.lead_id = value.clone();
    }
    if let Some(value) = &request.color {
        project.color = value.clone();
    }
    if let Some(value) = &request.start_date {
        project.start_date = value.clone();
    }
    if let Some(value) = &request.due_date {
        project.due_date = value.clone();
    }
    if let Some(value) = &request.workflow_rules {
        project.workflow_rules = value.clone();
    }
    project.updated_at = now();
    conn.execute(
        "UPDATE projects SET key = ?2, name = ?3, description = ?4, status = ?5, lead_id = ?6,
         color = ?7, start_date = ?8, due_date = ?9, updated_at = ?10, workflow_rules = ?11 WHERE id = ?1",
        params![
            project.id,
            project.key,
            project.name,
            project.description,
            project.status,
            project.lead_id,
            project.color,
            project.start_date,
            project.due_date,
            project.updated_at,
            serde_json::to_string(&project.workflow_rules).unwrap_or_else(|_| "{}".into())
        ],
    )
    .map_err(|error| write_error("update project", error))?;
    Ok(Some(project))
}

pub fn delete_project(conn: &Connection, id: &str) -> Result<bool> {
    let count = conn
        .execute("DELETE FROM projects WHERE id = ?1", params![id])
        .map_err(|error| write_error("delete project", error))?;
    Ok(count > 0)
}
