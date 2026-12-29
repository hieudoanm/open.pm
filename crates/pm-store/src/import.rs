use pm_core::{Result, WorkspaceExport};

use crate::{internal, now, write_error};

pub const SUPPORTED_SCHEMA_VERSION: i64 = 2;

/// Restores a workspace export into an empty database. User accounts are not
/// restored because exports never contain password verifiers; recreate them
/// through the normal setup flow after importing.
pub fn import_workspace(
    conn: &rusqlite::Connection,
    workspace_id: &str,
    export: &WorkspaceExport,
) -> Result<()> {
    if export.schema_version > SUPPORTED_SCHEMA_VERSION {
        return Err(pm_core::AppError::BadRequest(format!(
            "export schema version {} is newer than supported version {SUPPORTED_SCHEMA_VERSION}",
            export.schema_version
        )));
    }
    let existing: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM projects WHERE workspace_id = ?1",
            rusqlite::params![workspace_id],
            |row| row.get(0),
        )
        .map_err(|error| internal("check workspace empty", error))?;
    if existing > 0 {
        return Err(pm_core::AppError::Conflict(
            "import requires an empty workspace; export first or start with a fresh data directory"
                .into(),
        ));
    }

    conn.execute_batch("BEGIN")
        .map_err(|error| internal("begin import", error))?;
    let result = import_inner(conn, workspace_id, export);
    match result {
        Ok(()) => {
            conn.execute_batch("COMMIT")
                .map_err(|error| internal("commit import", error))?;
            Ok(())
        }
        Err(error) => {
            let _ = conn.execute_batch("ROLLBACK");
            Err(error)
        }
    }
}

fn import_inner(
    conn: &rusqlite::Connection,
    workspace_id: &str,
    export: &WorkspaceExport,
) -> Result<()> {
    for member in &export.members {
        conn.execute(
            "INSERT INTO members (id, workspace_id, name, email, role, avatar_color, weekly_capacity, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            rusqlite::params![
                member.id, workspace_id, member.name, member.email, member.role,
                member.avatar_color, member.weekly_capacity, member.created_at, member.updated_at
            ],
        )
        .map_err(|error| write_error("import member", error))?;
    }
    for project in &export.projects {
        conn.execute(
            "INSERT INTO projects (id, workspace_id, key, name, description, status, lead_id, color, start_date, due_date, created_at, updated_at, workflow_rules)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            rusqlite::params![
                project.id, workspace_id, project.key, project.name, project.description, project.status,
                project.lead_id, project.color, project.start_date, project.due_date,
                project.created_at, project.updated_at,
                serde_json::to_string(&project.workflow_rules).unwrap_or_else(|_| "{}".into())
            ],
        )
        .map_err(|error| write_error("import project", error))?;
    }
    for sprint in &export.sprints {
        conn.execute(
            "INSERT INTO sprints (id, project_id, name, goal, status, start_date, end_date, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            rusqlite::params![
                sprint.id, sprint.project_id, sprint.name, sprint.goal, sprint.status,
                sprint.start_date, sprint.end_date, sprint.created_at, sprint.updated_at
            ],
        )
        .map_err(|error| write_error("import sprint", error))?;
    }
    for label in &export.labels {
        conn.execute(
            "INSERT INTO labels (id, workspace_id, name, color, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![label.id, workspace_id, label.name, label.color, label.created_at, label.updated_at],
        )
        .map_err(|error| write_error("import label", error))?;
    }
    for task in &export.tasks {
        let status =
            crate::tasks::normalize_status(&task.status).unwrap_or_else(|_| "backlog".to_string());
        conn.execute(
            "INSERT INTO tasks (id, project_id, sprint_id, parent_id, title, description, status, priority, kind,
             assignee_id, reporter_id, estimate, position, start_date, due_date, recurrence, recurrence_of, created_at, updated_at, completed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)",
            rusqlite::params![
                task.id, task.project_id, task.sprint_id, task.parent_id, task.title, task.description,
                status, task.priority, task.kind, task.assignee_id, task.reporter_id, task.estimate,
                task.position, task.start_date, task.due_date, task.recurrence, task.recurrence_of,
                task.created_at, task.updated_at, task.completed_at
            ],
        )
        .map_err(|error| write_error("import task", error))?;
        for label_id in &task.labels {
            conn.execute(
                "INSERT OR IGNORE INTO task_labels (task_id, label_id) VALUES (?1, ?2)",
                rusqlite::params![task.id, label_id],
            )
            .map_err(|error| write_error("import task label", error))?;
        }
    }
    for comment in &export.comments {
        conn.execute(
            "INSERT INTO comments (id, task_id, author_id, body, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![
                comment.id, comment.task_id, comment.author_id, comment.body, comment.created_at, comment.updated_at
            ],
        )
        .map_err(|error| write_error("import comment", error))?;
    }
    for attachment in &export.attachments {
        conn.execute(
            "INSERT INTO attachments (id, task_id, filename, content_type, size_bytes, storage_path, uploaded_by, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            rusqlite::params![
                attachment.id, attachment.task_id, attachment.filename, attachment.content_type,
                attachment.size_bytes, attachment.storage_path, attachment.uploaded_by, attachment.created_at
            ],
        )
        .map_err(|error| write_error("import attachment", error))?;
    }
    for dependency in &export.task_dependencies {
        conn.execute(
            "INSERT OR IGNORE INTO task_dependencies (blocker_id, blocked_id, created_at) VALUES (?1, ?2, ?3)",
            rusqlite::params![dependency.blocker_id, dependency.blocked_id, dependency.created_at],
        )
        .map_err(|error| write_error("import dependency", error))?;
    }
    for watcher in &export.task_watchers {
        conn.execute(
            "INSERT OR IGNORE INTO task_watchers (task_id, member_id, created_at) VALUES (?1, ?2, ?3)",
            rusqlite::params![watcher.task_id, watcher.member_id, now()],
        )
        .map_err(|error| write_error("import watcher", error))?;
    }
    for milestone in &export.milestones {
        conn.execute(
            "INSERT INTO milestones (id, project_id, name, date, color, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![
                milestone.id,
                milestone.project_id,
                milestone.name,
                milestone.date,
                milestone.color,
                milestone.created_at,
                milestone.updated_at
            ],
        )
        .map_err(|error| write_error("import milestone", error))?;
    }
    for event in &export.activity {
        conn.execute(
            "INSERT INTO activity (id, project_id, task_id, actor_id, action, message, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![
                event.id,
                event.project_id,
                event.task_id,
                event.actor_id,
                event.action,
                event.message,
                event.created_at
            ],
        )
        .map_err(|error| write_error("import activity", error))?;
    }
    Ok(())
}
