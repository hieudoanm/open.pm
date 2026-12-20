use pm_core::{AppError, Result, Session, StoredUser, User};
use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::{internal, now, write_error};

const USER_COLS: &str = "id, email, name, role, member_id, created_at, updated_at";
const SESSION_DAYS: i64 = 30;

fn row_to_user(row: &rusqlite::Row) -> rusqlite::Result<User> {
    Ok(User {
        id: row.get(0)?,
        email: row.get(1)?,
        name: row.get(2)?,
        role: row.get(3)?,
        member_id: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
    })
}

fn row_to_stored_user(row: &rusqlite::Row) -> rusqlite::Result<StoredUser> {
    Ok(StoredUser {
        user: User {
            id: row.get(0)?,
            email: row.get(1)?,
            name: row.get(2)?,
            role: row.get(3)?,
            member_id: row.get(4)?,
            created_at: row.get(5)?,
            updated_at: row.get(6)?,
        },
        password_hash: row.get(7)?,
    })
}

fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

fn validate_identity(name: &str, email: &str, role: &str) -> Result<()> {
    if name.trim().is_empty() {
        return Err(AppError::BadRequest("user name is required".into()));
    }
    if !email.contains('@') || email.len() < 3 {
        return Err(AppError::BadRequest("a valid email is required".into()));
    }
    if !matches!(role, "admin" | "member" | "viewer") {
        return Err(AppError::BadRequest(
            "role must be admin, member or viewer".into(),
        ));
    }
    Ok(())
}

pub fn count_users(conn: &Connection) -> Result<i64> {
    conn.query_row("SELECT COUNT(*) FROM users", [], |row| row.get(0))
        .map_err(|error| internal("count users", error))
}

pub fn count_admins(conn: &Connection) -> Result<i64> {
    conn.query_row(
        "SELECT COUNT(*) FROM users WHERE role = 'admin'",
        [],
        |row| row.get(0),
    )
    .map_err(|error| internal("count admins", error))
}

pub fn create_user(
    conn: &Connection,
    name: &str,
    email: &str,
    password_hash: &str,
    role: &str,
    member_id: Option<&str>,
) -> Result<User> {
    let email = normalize_email(email);
    validate_identity(name, &email, role)?;
    let timestamp = now();
    let user = User {
        id: Uuid::new_v4().to_string(),
        email,
        name: name.trim().to_string(),
        role: role.to_string(),
        member_id: member_id.map(str::to_string),
        created_at: timestamp.clone(),
        updated_at: timestamp,
    };
    conn.execute(
        "INSERT INTO users (id, email, name, password_hash, role, member_id, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            user.id,
            user.email,
            user.name,
            password_hash,
            user.role,
            user.member_id,
            user.created_at,
            user.updated_at
        ],
    )
    .map_err(|error| write_error("create user", error))?;
    Ok(user)
}

fn stored_user_from_statement(
    conn: &Connection,
    sql: &str,
    value: &str,
) -> Result<Option<StoredUser>> {
    let mut statement = conn
        .prepare(sql)
        .map_err(|error| internal("prepare user", error))?;
    let mut rows = statement
        .query_map(params![value], row_to_stored_user)
        .map_err(|error| internal("query user", error))?;
    match rows.next() {
        Some(Ok(user)) => Ok(Some(user)),
        Some(Err(error)) => Err(internal("read user", error)),
        None => Ok(None),
    }
}

pub fn get_user(conn: &Connection, id: &str) -> Result<Option<User>> {
    Ok(get_stored_user(conn, id)?.map(|stored| stored.user))
}

pub fn get_stored_user(conn: &Connection, id: &str) -> Result<Option<StoredUser>> {
    stored_user_from_statement(
        conn,
        &format!("SELECT {USER_COLS}, password_hash FROM users WHERE id = ?1"),
        id,
    )
}

pub fn find_stored_user_by_email(conn: &Connection, email: &str) -> Result<Option<StoredUser>> {
    stored_user_from_statement(
        conn,
        &format!("SELECT {USER_COLS}, password_hash FROM users WHERE email = ?1"),
        &normalize_email(email),
    )
}

pub fn list_users(conn: &Connection) -> Result<Vec<User>> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT {USER_COLS} FROM users ORDER BY name COLLATE NOCASE"
        ))
        .map_err(|error| internal("prepare users", error))?;
    let rows = statement
        .query_map([], row_to_user)
        .map_err(|error| internal("query users", error))?;
    let mut users = Vec::new();
    for row in rows {
        users.push(row.map_err(|error| internal("read users", error))?);
    }
    Ok(users)
}

pub fn save_user(conn: &Connection, stored: &StoredUser) -> Result<User> {
    validate_identity(&stored.user.name, &stored.user.email, &stored.user.role)?;
    conn.execute(
        "UPDATE users SET email = ?2, name = ?3, password_hash = ?4, role = ?5,
         member_id = ?6, updated_at = ?7 WHERE id = ?1",
        params![
            stored.user.id,
            normalize_email(&stored.user.email),
            stored.user.name.trim(),
            stored.password_hash,
            stored.user.role,
            stored.user.member_id,
            now()
        ],
    )
    .map_err(|error| write_error("update user", error))?;
    get_user(conn, &stored.user.id)?.ok_or_else(|| AppError::NotFound("user not found".into()))
}

pub fn delete_user(conn: &Connection, id: &str) -> Result<bool> {
    let count = conn
        .execute("DELETE FROM users WHERE id = ?1", params![id])
        .map_err(|error| write_error("delete user", error))?;
    Ok(count > 0)
}

pub fn create_session(conn: &Connection, user_id: &str) -> Result<Session> {
    let session = Session {
        token: format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple()),
        user_id: user_id.to_string(),
        created_at: now(),
        expires_at: (chrono::Utc::now() + chrono::Duration::days(SESSION_DAYS))
            .to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
    };
    conn.execute(
        "INSERT INTO sessions (token, user_id, created_at, expires_at)
         VALUES (?1, ?2, ?3, ?4)",
        params![
            session.token,
            session.user_id,
            session.created_at,
            session.expires_at
        ],
    )
    .map_err(|error| internal("create session", error))?;
    Ok(session)
}

pub fn user_for_session(conn: &Connection, token: &str) -> Result<Option<User>> {
    let mut statement = conn
        .prepare(
            "SELECT users.id, users.email, users.name, users.role, users.member_id, users.created_at, users.updated_at
             FROM users
             JOIN sessions ON sessions.user_id = users.id
             WHERE sessions.token = ?1",
        )
        .map_err(|error| internal("prepare session user", error))?;
    let mut rows = statement
        .query_map(params![token], row_to_user)
        .map_err(|error| internal("query session user", error))?;
    let user = match rows.next() {
        Some(Ok(user)) => user,
        Some(Err(error)) => return Err(internal("read session user", error)),
        None => return Ok(None),
    };
    let expires_at: String = conn
        .query_row(
            "SELECT expires_at FROM sessions WHERE token = ?1",
            params![token],
            |row| row.get(0),
        )
        .map_err(|error| internal("read session expiry", error))?;
    if expires_at <= now() {
        delete_session(conn, token)?;
        return Ok(None);
    }
    Ok(Some(user))
}

pub fn delete_session(conn: &Connection, token: &str) -> Result<bool> {
    let count = conn
        .execute("DELETE FROM sessions WHERE token = ?1", params![token])
        .map_err(|error| internal("delete session", error))?;
    Ok(count > 0)
}

pub fn delete_sessions_for_user(conn: &Connection, user_id: &str) -> Result<()> {
    conn.execute("DELETE FROM sessions WHERE user_id = ?1", params![user_id])
        .map_err(|error| internal("delete user sessions", error))?;
    Ok(())
}

pub fn record_auth_event(conn: &Connection, email: &str, kind: &str, detail: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO auth_events (id, email, kind, detail, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![
            uuid::Uuid::new_v4().to_string(),
            email,
            kind,
            detail,
            crate::now()
        ],
    )
    .map_err(|error| crate::write_error("record auth event", error))?;
    Ok(())
}

/// Counts failed sign-in attempts for throttling. A small fixed window keeps
/// the implementation simple while stopping password-spraying scripts.
pub fn recent_login_failures(conn: &Connection, email: &str, minutes: i64) -> Result<i64> {
    let cutoff = (chrono::Utc::now() - chrono::Duration::minutes(minutes))
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    conn.query_row(
        "SELECT COUNT(*) FROM auth_events WHERE email = ?1 AND kind = 'login.failed' AND created_at > ?2",
        rusqlite::params![email, cutoff],
        |row| row.get(0),
    )
    .map_err(|error| crate::internal("count login failures", error))
}

pub fn list_auth_events(conn: &Connection, limit: i64) -> Result<Vec<pm_core::AuthEvent>> {
    let mut statement = conn
        .prepare(
            "SELECT id, email, kind, detail, created_at FROM auth_events
             ORDER BY created_at DESC LIMIT ?1",
        )
        .map_err(|error| crate::internal("prepare auth events", error))?;
    let rows = statement
        .query_map(rusqlite::params![limit.clamp(1, 500)], |row| {
            Ok(pm_core::AuthEvent {
                id: row.get(0)?,
                email: row.get(1)?,
                kind: row.get(2)?,
                detail: row.get(3)?,
                created_at: row.get(4)?,
            })
        })
        .map_err(|error| crate::internal("query auth events", error))?;
    let mut result = Vec::new();
    for row in rows {
        result.push(row.map_err(|error| crate::internal("read auth events", error))?);
    }
    Ok(result)
}
