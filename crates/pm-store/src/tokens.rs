use pm_core::{ApiToken, CreatedApiToken, Result, User};
use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::{internal, now, write_error};

const COLS: &str = "id, user_id, name, token_prefix, created_at, last_used_at, revoked_at";

fn row_to_token(row: &rusqlite::Row) -> rusqlite::Result<ApiToken> {
    Ok(ApiToken {
        id: row.get(0)?,
        user_id: row.get(1)?,
        name: row.get(2)?,
        token_prefix: row.get(3)?,
        created_at: row.get(4)?,
        last_used_at: row.get(5)?,
        revoked_at: row.get(6)?,
    })
}

/// API tokens are high-entropy random secrets, so a plain SHA-256 digest is a
/// sufficient at-rest verifier (unlike low-entropy passwords).
pub fn hash_token(secret: &str) -> String {
    use sha2::Digest;
    let mut hasher = sha2::Sha256::new();
    hasher.update(secret.as_bytes());
    crate::hex_encode(&hasher.finalize())
}

pub fn create_token(conn: &Connection, user_id: &str, name: &str) -> Result<CreatedApiToken> {
    if name.trim().is_empty() {
        return Err(pm_core::AppError::BadRequest(
            "token name is required".into(),
        ));
    }
    let secret = format!("opm_{}", Uuid::new_v4().simple());
    let token = ApiToken {
        id: Uuid::new_v4().to_string(),
        user_id: user_id.to_string(),
        name: name.trim().to_string(),
        token_prefix: secret.chars().take(12).collect(),
        created_at: now(),
        last_used_at: None,
        revoked_at: None,
    };
    conn.execute(
        "INSERT INTO api_tokens (id, user_id, name, token_prefix, token_hash, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            token.id,
            token.user_id,
            token.name,
            token.token_prefix,
            hash_token(&secret),
            token.created_at
        ],
    )
    .map_err(|error| write_error("create api token", error))?;
    Ok(CreatedApiToken { token, secret })
}

pub fn user_for_token(conn: &Connection, secret: &str) -> Result<Option<User>> {
    if !secret.starts_with("opm_") {
        return Ok(None);
    }
    let hash = hash_token(secret);
    let mut statement = conn
        .prepare(
            "SELECT users.id, users.email, users.name, users.role, users.member_id, users.created_at, users.updated_at,
                    api_tokens.id
             FROM api_tokens
             JOIN users ON users.id = api_tokens.user_id
             WHERE api_tokens.token_hash = ?1 AND api_tokens.revoked_at IS NULL",
        )
        .map_err(|error| internal("prepare token lookup", error))?;
    let mut rows = statement
        .query_map(params![hash], |row| {
            Ok((
                User {
                    id: row.get(0)?,
                    email: row.get(1)?,
                    name: row.get(2)?,
                    role: row.get(3)?,
                    member_id: row.get(4)?,
                    created_at: row.get(5)?,
                    updated_at: row.get(6)?,
                },
                row.get::<_, String>(7)?,
            ))
        })
        .map_err(|error| internal("query token", error))?;
    let Some(row) = rows.next() else {
        return Ok(None);
    };
    let (user, token_id) = row.map_err(|error| internal("read token", error))?;
    conn.execute(
        "UPDATE api_tokens SET last_used_at = ?2 WHERE id = ?1",
        params![token_id, now()],
    )
    .map_err(|error| write_error("touch api token", error))?;
    Ok(Some(user))
}

pub fn list_tokens(conn: &Connection, user_id: &str) -> Result<Vec<ApiToken>> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT {COLS} FROM api_tokens WHERE user_id = ?1 ORDER BY created_at DESC"
        ))
        .map_err(|error| internal("prepare tokens", error))?;
    let rows = statement
        .query_map(params![user_id], row_to_token)
        .map_err(|error| internal("query tokens", error))?;
    let mut result = Vec::new();
    for row in rows {
        result.push(row.map_err(|error| internal("read tokens", error))?);
    }
    Ok(result)
}

pub fn revoke_token(conn: &Connection, id: &str, user_id: &str) -> Result<bool> {
    let count = conn
        .execute(
            "UPDATE api_tokens SET revoked_at = ?3 WHERE id = ?1 AND user_id = ?2 AND revoked_at IS NULL",
            params![id, user_id, now()],
        )
        .map_err(|error| write_error("revoke api token", error))?;
    Ok(count > 0)
}
