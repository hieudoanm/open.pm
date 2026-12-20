//! Workspace tenancy: workspaces own projects, members and labels; users join
//! workspaces through membership rows. All tenant-scoped listings filter by
//! workspace so teams cannot see each other's data.

use pm_core::{AppError, CreateWorkspaceRequest, Result, Workspace, WorkspaceMembership};
use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::{internal, now, write_error};

fn row_to_workspace(row: &rusqlite::Row) -> rusqlite::Result<Workspace> {
    Ok(Workspace {
        id: row.get(0)?,
        name: row.get(1)?,
        slug: row.get(2)?,
        created_at: row.get(3)?,
        updated_at: row.get(4)?,
    })
}

pub fn create_workspace(conn: &Connection, request: &CreateWorkspaceRequest) -> Result<Workspace> {
    if request.name.trim().is_empty() {
        return Err(AppError::BadRequest("workspace name is required".into()));
    }
    // The slug defaults to a slugified name so API clients can omit it.
    let slug_source = if request.slug.trim().is_empty() {
        request.name.trim()
    } else {
        request.slug.trim()
    };
    let slug = slug_source
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect::<String>();
    let timestamp = now();
    let workspace = Workspace {
        id: Uuid::new_v4().to_string(),
        name: request.name.trim().to_string(),
        slug,
        created_at: timestamp.clone(),
        updated_at: timestamp,
    };
    conn.execute(
        "INSERT INTO workspaces (id, name, slug, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            workspace.id,
            workspace.name,
            workspace.slug,
            workspace.created_at,
            workspace.updated_at
        ],
    )
    .map_err(|error| write_error("create workspace", error))?;
    Ok(workspace)
}

pub fn get_workspace(conn: &Connection, id: &str) -> Result<Option<Workspace>> {
    let mut statement = conn
        .prepare("SELECT id, name, slug, created_at, updated_at FROM workspaces WHERE id = ?1")
        .map_err(|error| internal("prepare workspace", error))?;
    let mut rows = statement
        .query_map(params![id], row_to_workspace)
        .map_err(|error| internal("query workspace", error))?;
    match rows.next() {
        Some(Ok(workspace)) => Ok(Some(workspace)),
        Some(Err(error)) => Err(internal("read workspace", error)),
        None => Ok(None),
    }
}

pub fn rename_workspace(conn: &Connection, id: &str, name: &str) -> Result<Option<Workspace>> {
    if name.trim().is_empty() {
        return Err(AppError::BadRequest(
            "workspace name cannot be empty".into(),
        ));
    }
    let count = conn
        .execute(
            "UPDATE workspaces SET name = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, name.trim(), now()],
        )
        .map_err(|error| write_error("rename workspace", error))?;
    if count == 0 {
        return Ok(None);
    }
    get_workspace(conn, id)
}

pub fn delete_workspace(conn: &Connection, id: &str) -> Result<bool> {
    let count = conn
        .execute("DELETE FROM workspaces WHERE id = ?1", params![id])
        .map_err(|error| write_error("delete workspace", error))?;
    Ok(count > 0)
}

/// Workspaces the user belongs to, in name order.
pub fn list_user_workspaces(conn: &Connection, user_id: &str) -> Result<Vec<Workspace>> {
    let mut statement = conn
        .prepare(
            "SELECT w.id, w.name, w.slug, w.created_at, w.updated_at
             FROM workspaces w
             JOIN workspace_members wm ON wm.workspace_id = w.id
             WHERE wm.user_id = ?1
             ORDER BY w.name COLLATE NOCASE",
        )
        .map_err(|error| internal("prepare user workspaces", error))?;
    let rows = statement
        .query_map(params![user_id], row_to_workspace)
        .map_err(|error| internal("query user workspaces", error))?;
    let mut workspaces = Vec::new();
    for row in rows {
        workspaces.push(row.map_err(|error| internal("read user workspaces", error))?);
    }
    Ok(workspaces)
}

pub fn add_member(conn: &Connection, workspace_id: &str, user_id: &str, role: &str) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO workspace_members (workspace_id, user_id, role, created_at)
         VALUES (?1, ?2, ?3, ?4)",
        params![workspace_id, user_id, role, now()],
    )
    .map_err(|error| write_error("add workspace member", error))?;
    Ok(())
}

pub fn remove_member(conn: &Connection, workspace_id: &str, user_id: &str) -> Result<bool> {
    let count = conn
        .execute(
            "DELETE FROM workspace_members WHERE workspace_id = ?1 AND user_id = ?2",
            params![workspace_id, user_id],
        )
        .map_err(|error| write_error("remove workspace member", error))?;
    Ok(count > 0)
}

/// The user's role inside a workspace, or None when they are not a member.
pub fn membership(conn: &Connection, workspace_id: &str, user_id: &str) -> Result<Option<String>> {
    let result = conn.query_row(
        "SELECT role FROM workspace_members WHERE workspace_id = ?1 AND user_id = ?2",
        params![workspace_id, user_id],
        |row| row.get::<_, String>(0),
    );
    match result {
        Ok(role) => Ok(Some(role)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(error) => Err(internal("read membership", error)),
    }
}

pub fn list_memberships(conn: &Connection, workspace_id: &str) -> Result<Vec<WorkspaceMembership>> {
    let mut statement = conn
        .prepare(
            "SELECT workspace_id, user_id, role, created_at
             FROM workspace_members WHERE workspace_id = ?1",
        )
        .map_err(|error| internal("prepare memberships", error))?;
    let rows = statement
        .query_map(params![workspace_id], |row| {
            Ok(WorkspaceMembership {
                workspace_id: row.get(0)?,
                user_id: row.get(1)?,
                role: row.get(2)?,
                created_at: row.get(3)?,
            })
        })
        .map_err(|error| internal("query memberships", error))?;
    let mut memberships = Vec::new();
    for row in rows {
        memberships.push(row.map_err(|error| internal("read memberships", error))?);
    }
    Ok(memberships)
}

/// The first workspace a user belongs to; used when no explicit workspace is
/// requested so single-workspace installs behave exactly as before.
pub fn default_workspace_for(conn: &Connection, user_id: &str) -> Result<Option<Workspace>> {
    Ok(list_user_workspaces(conn, user_id)?.into_iter().next())
}
