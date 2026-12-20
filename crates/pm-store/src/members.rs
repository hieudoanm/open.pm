use pm_core::{CreateMemberRequest, Member, Result, UpdateMemberRequest};
use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::{internal, now, write_error};

const COLS: &str =
    "id, workspace_id, name, email, role, avatar_color, weekly_capacity, created_at, updated_at";

fn row_to_member(row: &rusqlite::Row) -> rusqlite::Result<Member> {
    Ok(Member {
        id: row.get(0)?,
        workspace_id: row.get(1)?,
        name: row.get(2)?,
        email: row.get(3)?,
        role: row.get(4)?,
        avatar_color: row.get(5)?,
        weekly_capacity: row.get(6)?,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
    })
}

pub fn create_member(
    conn: &Connection,
    workspace_id: &str,
    request: &CreateMemberRequest,
) -> Result<Member> {
    if request.name.trim().is_empty() {
        return Err(pm_core::AppError::BadRequest(
            "member name is required".into(),
        ));
    }
    let timestamp = now();
    let member = Member {
        id: Uuid::new_v4().to_string(),
        workspace_id: workspace_id.to_string(),
        name: request.name.trim().to_string(),
        email: request.email.trim().to_string(),
        role: request.role.trim().to_string(),
        avatar_color: request.avatar_color.clone(),
        weekly_capacity: if request.weekly_capacity > 0.0 {
            request.weekly_capacity
        } else {
            40.0
        },
        created_at: timestamp.clone(),
        updated_at: timestamp,
    };
    conn.execute(
        "INSERT INTO members (id, workspace_id, name, email, role, avatar_color, weekly_capacity, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            member.id,
            member.workspace_id,
            member.name,
            member.email,
            member.role,
            member.avatar_color,
            member.weekly_capacity,
            member.created_at,
            member.updated_at
        ],
    )
    .map_err(|error| write_error("create member", error))?;
    Ok(member)
}

pub fn get_member(conn: &Connection, id: &str) -> Result<Option<Member>> {
    let mut statement = conn
        .prepare(&format!("SELECT {COLS} FROM members WHERE id = ?1"))
        .map_err(|error| internal("prepare member", error))?;
    let mut rows = statement
        .query_map(params![id], row_to_member)
        .map_err(|error| internal("query member", error))?;
    match rows.next() {
        Some(Ok(member)) => Ok(Some(member)),
        Some(Err(error)) => Err(internal("read member", error)),
        None => Ok(None),
    }
}

pub fn list_members(conn: &Connection, workspace_id: &str) -> Result<Vec<Member>> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT {COLS} FROM members WHERE workspace_id = ?1 ORDER BY name COLLATE NOCASE"
        ))
        .map_err(|error| internal("prepare members", error))?;
    let rows = statement
        .query_map(params![workspace_id], row_to_member)
        .map_err(|error| internal("query members", error))?;
    let mut members = Vec::new();
    for row in rows {
        members.push(row.map_err(|error| internal("read members", error))?);
    }
    Ok(members)
}

pub fn update_member(
    conn: &Connection,
    id: &str,
    request: &UpdateMemberRequest,
) -> Result<Option<Member>> {
    let Some(mut member) = get_member(conn, id)? else {
        return Ok(None);
    };
    if let Some(value) = &request.name {
        if value.trim().is_empty() {
            return Err(pm_core::AppError::BadRequest(
                "member name cannot be empty".into(),
            ));
        }
        member.name = value.trim().to_string();
    }
    if let Some(value) = &request.email {
        member.email = value.trim().to_string();
    }
    if let Some(value) = &request.role {
        member.role = value.trim().to_string();
    }
    if let Some(value) = &request.avatar_color {
        member.avatar_color = value.clone();
    }
    if let Some(value) = request.weekly_capacity {
        member.weekly_capacity = value.max(0.0);
    }
    member.updated_at = now();
    conn.execute(
        "UPDATE members SET name = ?2, email = ?3, role = ?4, avatar_color = ?5,
         weekly_capacity = ?6, updated_at = ?7 WHERE id = ?1",
        params![
            member.id,
            member.name,
            member.email,
            member.role,
            member.avatar_color,
            member.weekly_capacity,
            member.updated_at
        ],
    )
    .map_err(|error| write_error("update member", error))?;
    Ok(Some(member))
}

pub fn delete_member(conn: &Connection, id: &str) -> Result<bool> {
    let count = conn
        .execute("DELETE FROM members WHERE id = ?1", params![id])
        .map_err(|error| write_error("delete member", error))?;
    Ok(count > 0)
}
