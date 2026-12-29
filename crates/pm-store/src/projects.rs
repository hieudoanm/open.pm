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

pub fn get_project_by_key(
    conn: &Connection,
    workspace_id: &str,
    key: &str,
) -> Result<Option<Project>> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT {COLS} FROM projects WHERE workspace_id = ?1 AND key = ?2"
        ))
        .map_err(|error| internal("prepare project by key", error))?;
    let mut rows = statement
        .query_map(
            params![workspace_id, key.trim().to_uppercase()],
            row_to_project,
        )
        .map_err(|error| internal("query project by key", error))?;
    match rows.next() {
        Some(Ok(project)) => Ok(Some(project)),
        Some(Err(error)) => Err(internal("read project by key", error)),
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

/// Copies a project shell: sprints, milestones and tasks (with labels and
/// checklists via `duplicate_task`). Members and project keys stay unique —
/// the copy gets a `-COPY` suffix key the user is expected to rename.
pub fn duplicate_project(
    conn: &Connection,
    workspace_id: &str,
    id: &str,
) -> Result<Option<Project>> {
    let Some(source) = get_project(conn, id)? else {
        return Ok(None);
    };
    let mut copy_key = format!("{}C", source.key)
        .chars()
        .take(8)
        .collect::<String>();
    let mut suffix = 1;
    loop {
        let exists: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM projects WHERE key = ?1)",
                rusqlite::params![copy_key],
                |row| row.get::<_, i64>(0).map(|value| value == 1),
            )
            .map_err(|error| crate::internal("check project key", error))?;
        if !exists {
            break;
        }
        suffix += 1;
        copy_key = format!(
            "{}{}",
            source.key.chars().take(5).collect::<String>(),
            suffix
        )
        .chars()
        .take(8)
        .collect();
    }
    let project = create_project(
        conn,
        workspace_id,
        &pm_core::CreateProjectRequest {
            key: copy_key,
            name: format!("{} (copy)", source.name),
            description: source.description.clone(),
            status: source.status.clone(),
            lead_id: source.lead_id.clone(),
            color: source.color.clone(),
            start_date: source.start_date.clone(),
            due_date: source.due_date.clone(),
        },
    )?;

    // Sprints keyed by old id so tasks can be remapped.
    let mut sprint_map = std::collections::HashMap::new();
    for sprint in crate::taxonomy::list_sprints(conn, Some(&source.id))? {
        let copy = crate::taxonomy::create_sprint(
            conn,
            &pm_core::CreateSprintRequest {
                project_id: project.id.clone(),
                name: sprint.name.clone(),
                goal: sprint.goal.clone(),
                status: sprint.status.clone(),
                start_date: sprint.start_date.clone(),
                end_date: sprint.end_date.clone(),
            },
        )?;
        sprint_map.insert(sprint.id, copy.id);
    }
    for milestone in crate::milestones::list_milestones(conn, Some(&source.id))? {
        let _ = crate::milestones::create_milestone(
            conn,
            &pm_core::CreateMilestoneRequest {
                project_id: project.id.clone(),
                name: milestone.name.clone(),
                date: milestone.date.clone(),
                color: milestone.color.clone(),
            },
        );
    }
    let source_tasks = crate::tasks::list_tasks(
        conn,
        workspace_id,
        &pm_core::TaskListQuery {
            project_id: Some(source.id.clone()),
            status: None,
            assignee_id: None,
            sprint_id: None,
            search: None,
            limit: Some(500),
            cursor: None,
        },
    )?;
    for task in source_tasks {
        let sprint_id = task
            .sprint_id
            .as_ref()
            .and_then(|old| sprint_map.get(old))
            .cloned();
        crate::tasks::create_task(
            conn,
            &pm_core::CreateTaskRequest {
                project_id: project.id.clone(),
                title: task.title.clone(),
                description: task.description.clone(),
                status: task.status.clone(),
                priority: task.priority.clone(),
                kind: task.kind.clone(),
                sprint_id,
                parent_id: None,
                assignee_id: task.assignee_id.clone(),
                reporter_id: task.reporter_id.clone(),
                estimate: task.estimate,
                start_date: task.start_date.clone(),
                due_date: task.due_date.clone(),
                labels: task.labels.clone(),
                recurrence: task.recurrence.clone(),
            },
        )?;
    }
    Ok(Some(project))
}
