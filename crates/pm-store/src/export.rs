use pm_core::{ActivityQuery, Comment, Result, TaskListQuery, WorkspaceExport};
use rusqlite::Connection;

use crate::{
    activity, attachments, auth, dependencies, internal, members, milestones, projects, tasks,
    taxonomy, watchers,
};

pub fn export_workspace(conn: &Connection, workspace_id: &str) -> Result<WorkspaceExport> {
    let mut statement = conn
        .prepare(
            "SELECT id, task_id, author_id, body, created_at, updated_at FROM comments ORDER BY created_at",
        )
        .map_err(|error| internal("prepare export comments", error))?;
    let rows = statement
        .query_map([], |row| {
            Ok(Comment {
                id: row.get(0)?,
                task_id: row.get(1)?,
                author_id: row.get(2)?,
                body: row.get(3)?,
                created_at: row.get(4)?,
                updated_at: row.get(5)?,
            })
        })
        .map_err(|error| internal("query export comments", error))?;
    let mut comments = Vec::new();
    for row in rows {
        comments.push(row.map_err(|error| internal("read export comments", error))?);
    }

    Ok(WorkspaceExport {
        schema_version: crate::import::SUPPORTED_SCHEMA_VERSION,
        exported_at: crate::now(),
        members: members::list_members(conn, workspace_id)?,
        projects: projects::list_projects(conn, workspace_id)?,
        sprints: taxonomy::list_sprints(conn, None)?,
        labels: taxonomy::list_labels(conn, workspace_id)?,
        tasks: tasks::list_tasks(
            conn,
            workspace_id,
            &TaskListQuery {
                project_id: None,
                status: None,
                assignee_id: None,
                sprint_id: None,
                search: None,
                cursor: None,
                limit: None,
            },
        )?,
        comments,
        attachments: attachments::list_all_attachments(conn)?,
        users: auth::list_users(conn)?,
        activity: activity::list_activity(
            conn,
            workspace_id,
            &ActivityQuery {
                project_id: None,
                limit: Some(500),
            },
        )?,
        task_dependencies: dependencies::list_all_dependencies(conn)?,
        task_watchers: watchers::list_all_watchers(conn)?,
        milestones: milestones::list_milestones(conn, None)?,
    })
}
