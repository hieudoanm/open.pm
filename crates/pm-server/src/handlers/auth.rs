use std::sync::Arc;

use axum::Extension;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Json;
use bcrypt::{DEFAULT_COST, hash, verify};
use pm_core::{
    ApiToken, AppError, AuthStatus, ChangePasswordRequest, CreateApiTokenRequest,
    CreateMemberRequest, CreateUserRequest, LoginRequest, LoginResponse, Result, SetupRequest,
    UpdateUserRequest, User,
};
use pm_store::{auth as auth_store, members, tokens};

const LOGIN_WINDOW_MINUTES: i64 = 15;
const LOGIN_MAX_FAILURES: i64 = 5;

use super::{connection, not_found};
use crate::auth::{CurrentUser, SESSION_COOKIE, bearer_or_cookie_token};
use crate::state::AppState;

fn validate_password(password: &str) -> Result<()> {
    if password.len() < 8 {
        return Err(AppError::BadRequest(
            "password must be at least 8 characters".into(),
        ));
    }
    Ok(())
}

fn hash_password(password: &str) -> Result<String> {
    validate_password(password)?;
    hash(password, DEFAULT_COST).map_err(|error| AppError::Internal(format!("hash: {error}")))
}

fn session_cookie(token: &str, max_age: i64) -> Result<HeaderValue> {
    HeaderValue::from_str(&format!(
        "{SESSION_COOKIE}={token}; HttpOnly; Path=/; SameSite=Lax; Max-Age={max_age}"
    ))
    .map_err(|error| AppError::Internal(format!("session cookie: {error}")))
}

fn login_response(
    conn: &rusqlite::Connection,
    user: User,
) -> Result<(HeaderMap, Json<LoginResponse>)> {
    let session = auth_store::create_session(conn, &user.id)?;
    let mut headers = HeaderMap::new();
    headers.insert(
        header::SET_COOKIE,
        session_cookie(&session.token, 30 * 24 * 60 * 60)?,
    );
    Ok((
        headers,
        Json(LoginResponse {
            user,
            token: session.token,
            expires_at: session.expires_at,
        }),
    ))
}

pub async fn status(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<AuthStatus>> {
    let conn = connection(&state).await?;
    let initialized = auth_store::count_users(&conn)? > 0;
    let user = match bearer_or_cookie_token(&headers) {
        Some(token) => auth_store::user_for_session(&conn, &token)?,
        None => None,
    };
    Ok(Json(AuthStatus {
        initialized,
        authenticated: user.is_some(),
        user,
    }))
}

pub async fn setup(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SetupRequest>,
) -> Result<(HeaderMap, Json<LoginResponse>)> {
    let conn = connection(&state).await?;
    if auth_store::count_users(&conn)? > 0 {
        return Err(AppError::Conflict(
            "workspace authentication is already set up".into(),
        ));
    }
    let password_hash = hash_password(&request.password)?;
    let member = members::create_member(
        &conn,
        "ws-default",
        &CreateMemberRequest {
            name: request.name.clone(),
            email: request.email.clone(),
            role: "Administrator".into(),
            avatar_color: "#2563eb".into(),
            weekly_capacity: 40.0,
        },
    )?;
    let user = auth_store::create_user(
        &conn,
        &request.name,
        &request.email,
        &password_hash,
        "admin",
        Some(&member.id),
    )?;
    pm_store::workspaces::add_member(&conn, "ws-default", &user.id, "admin")?;
    login_response(&conn, user)
}

pub async fn login(
    State(state): State<Arc<AppState>>,
    Json(request): Json<LoginRequest>,
) -> Result<(HeaderMap, Json<LoginResponse>)> {
    let conn = connection(&state).await?;
    let email = request.email.trim().to_lowercase();
    if auth_store::recent_login_failures(&conn, &email, LOGIN_WINDOW_MINUTES)? >= LOGIN_MAX_FAILURES
    {
        auth_store::record_auth_event(&conn, &email, "login.throttled", "rate limited")?;
        return Err(AppError::TooManyRequests(
            "too many failed sign-in attempts; try again later".into(),
        ));
    }
    let Some(stored) = auth_store::find_stored_user_by_email(&conn, &request.email)? else {
        auth_store::record_auth_event(&conn, &email, "login.failed", "unknown email")?;
        return Err(AppError::Unauthorized("invalid credentials".into()));
    };
    if !verify(&request.password, &stored.password_hash).unwrap_or(false) {
        auth_store::record_auth_event(&conn, &email, "login.failed", "wrong password")?;
        return Err(AppError::Unauthorized("invalid credentials".into()));
    }
    auth_store::record_auth_event(&conn, &email, "login.success", "")?;
    login_response(&conn, stored.user)
}

pub async fn logout(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<(HeaderMap, StatusCode)> {
    if let Some(token) = bearer_or_cookie_token(&headers) {
        let conn = connection(&state).await?;
        auth_store::delete_session(&conn, &token)?;
    }
    let mut response_headers = HeaderMap::new();
    response_headers.insert(header::SET_COOKIE, session_cookie("", 0)?);
    Ok((response_headers, StatusCode::NO_CONTENT))
}

pub async fn me(Extension(current): Extension<CurrentUser>) -> Json<User> {
    Json(current.0)
}

pub async fn list_users(State(state): State<Arc<AppState>>) -> Result<Json<Vec<User>>> {
    let conn = connection(&state).await?;
    Ok(Json(auth_store::list_users(&conn)?))
}

pub async fn create_user(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateUserRequest>,
) -> Result<Json<User>> {
    let conn = connection(&state).await?;
    let password_hash = hash_password(&request.password)?;
    let user = auth_store::create_user(
        &conn,
        &request.name,
        &request.email,
        &password_hash,
        &request.role,
        request.member_id.as_deref(),
    )?;
    // New users join the default workspace so they can sign in immediately;
    // workspace admins grant access to additional tenants explicitly.
    pm_store::workspaces::add_member(&conn, "ws-default", &user.id, &request.role)?;
    Ok(Json(user))
}

pub async fn update_user(
    State(state): State<Arc<AppState>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    Json(request): Json<UpdateUserRequest>,
) -> Result<Json<User>> {
    let conn = connection(&state).await?;
    let Some(mut stored) = auth_store::get_stored_user(&conn, &id)? else {
        return Err(not_found("user"));
    };
    if stored.user.role == "admin"
        && request.role.as_deref().is_some_and(|role| role != "admin")
        && auth_store::count_admins(&conn)? <= 1
    {
        return Err(AppError::Conflict(
            "at least one administrator is required".into(),
        ));
    }
    if let Some(name) = request.name {
        stored.user.name = name;
    }
    if let Some(email) = request.email {
        stored.user.email = email;
    }
    if let Some(role) = request.role {
        stored.user.role = role;
    }
    if let Some(member_id) = request.member_id {
        stored.user.member_id = member_id;
    }
    if let Some(password) = request.password {
        stored.password_hash = hash_password(&password)?;
        auth_store::delete_sessions_for_user(&conn, &stored.user.id)?;
    }
    Ok(Json(auth_store::save_user(&conn, &stored)?))
}

pub async fn delete_user(
    State(state): State<Arc<AppState>>,
    Extension(current): Extension<CurrentUser>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<StatusCode> {
    if current.0.id == id {
        return Err(AppError::BadRequest(
            "you cannot delete your own active account".into(),
        ));
    }
    let conn = connection(&state).await?;
    let Some(user) = auth_store::get_user(&conn, &id)? else {
        return Err(not_found("user"));
    };
    if user.role == "admin" && auth_store::count_admins(&conn)? <= 1 {
        return Err(AppError::Conflict(
            "at least one administrator is required".into(),
        ));
    }
    auth_store::delete_sessions_for_user(&conn, &id)?;
    if !auth_store::delete_user(&conn, &id)? {
        return Err(not_found("user"));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn change_password(
    State(state): State<Arc<AppState>>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<ChangePasswordRequest>,
) -> Result<StatusCode> {
    let conn = connection(&state).await?;
    let Some(mut stored) = auth_store::get_stored_user(&conn, &current.0.id)? else {
        return Err(not_found("user"));
    };
    if !verify(&request.current_password, &stored.password_hash).unwrap_or(false) {
        return Err(AppError::Unauthorized(
            "current password is incorrect".into(),
        ));
    }
    stored.password_hash = hash_password(&request.new_password)?;
    auth_store::save_user(&conn, &stored)?;
    auth_store::delete_sessions_for_user(&conn, &current.0.id)?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_tokens(
    State(state): State<Arc<AppState>>,
    Extension(current): Extension<CurrentUser>,
) -> Result<Json<Vec<ApiToken>>> {
    let conn = connection(&state).await?;
    Ok(Json(tokens::list_tokens(&conn, &current.0.id)?))
}

pub async fn create_token(
    State(state): State<Arc<AppState>>,
    Extension(current): Extension<CurrentUser>,
    Json(request): Json<CreateApiTokenRequest>,
) -> Result<Json<serde_json::Value>> {
    let conn = connection(&state).await?;
    let created = tokens::create_token(&conn, &current.0.id, &request.name)?;
    Ok(Json(serde_json::json!({
        "id": created.token.id,
        "user_id": created.token.user_id,
        "name": created.token.name,
        "token_prefix": created.token.token_prefix,
        "created_at": created.token.created_at,
        "last_used_at": created.token.last_used_at,
        "revoked_at": created.token.revoked_at,
        "secret": created.secret,
    })))
}

pub async fn revoke_token(
    State(state): State<Arc<AppState>>,
    Extension(current): Extension<CurrentUser>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<StatusCode> {
    let conn = connection(&state).await?;
    if !tokens::revoke_token(&conn, &id, &current.0.id)? {
        return Err(not_found("token"));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn auth_events(State(state): State<Arc<AppState>>) -> Result<Json<serde_json::Value>> {
    let conn = connection(&state).await?;
    Ok(Json(serde_json::json!(auth_store::list_auth_events(
        &conn, 100
    )?)))
}
