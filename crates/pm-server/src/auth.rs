use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::header;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use pm_core::{AppError, User};

use crate::state::AppState;

pub const SESSION_COOKIE: &str = "pm_session";

#[derive(Debug, Clone)]
pub struct CurrentUser(pub User);

/// The tenant scope of the request, resolved from the `X-Workspace-Id` header
/// or the user's first workspace. Every tenant-scoped handler requires it.
#[derive(Debug, Clone)]
pub struct CurrentWorkspace(pub String);

pub const WORKSPACE_HEADER: &str = "x-workspace-id";

pub fn bearer_or_cookie_token(headers: &axum::http::HeaderMap) -> Option<String> {
    if let Some(token) = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        return Some(token.to_string());
    }
    headers
        .get(header::COOKIE)
        .and_then(|value| value.to_str().ok())
        .and_then(|cookies| {
            cookies.split(';').find_map(|cookie| {
                let (name, value) = cookie.trim().split_once('=')?;
                (name == SESSION_COOKIE && !value.is_empty()).then(|| value.to_string())
            })
        })
}

fn is_public_api(method: &axum::http::Method, path: &str) -> bool {
    path == "/api/health"
        || path == "/api/openapi.json"
        || path == "/api/auth/status"
        || path.starts_with("/api/auth/oidc/")
        || path == "/api/inbound-email"
        || (method == axum::http::Method::POST
            && (path == "/api/auth/setup"
                || path == "/api/auth/login"
                || path == "/api/auth/logout"))
}

fn can_access(user: &User, method: &axum::http::Method, path: &str) -> bool {
    if path.starts_with("/api/auth/users")
        || path == "/api/auth/events"
        || path == "/api/export"
        || path == "/api/seed"
        || path == "/api/import"
        || path.starts_with("/api/webhooks")
    {
        return user.role == "admin";
    }
    if method == axum::http::Method::GET
        || method == axum::http::Method::HEAD
        || method == axum::http::Method::OPTIONS
        || path == "/api/auth/password"
        || path.starts_with("/api/auth/tokens")
        || path.starts_with("/api/notifications")
        || path.starts_with("/api/views")
    {
        return true;
    }
    match user.role.as_str() {
        "admin" => true,
        "viewer" => false,
        "member" => {
            path == "/api/auth/logout"
                || path == "/api/auth/password"
                || path == "/api/tasks"
                || path.starts_with("/api/tasks/")
                || path.starts_with("/api/factory")
                || path == "/api/milestones"
                || path.starts_with("/api/milestones/")
                || path == "/api/comments"
                || path.starts_with("/api/comments/")
                || path == "/api/attachments"
                || path.starts_with("/api/attachments/")
                || path.starts_with("/api/checklists")
                || path.starts_with("/api/checklist-items")
        }
        _ => false,
    }
}

pub async fn authenticate(
    State(state): State<Arc<AppState>>,
    mut request: Request,
    next: Next,
) -> Response {
    let path = request.uri().path().to_string();
    let method = request.method().clone();
    if !path.starts_with("/api/") || method == axum::http::Method::OPTIONS {
        return next.run(request).await;
    }
    if is_public_api(&method, &path) {
        let response = next.run(request).await;
        if method != axum::http::Method::GET && response.status().is_success() {
            state.publish_workspace_change();
        }
        return response;
    }

    let Some(token) = bearer_or_cookie_token(request.headers()) else {
        return AppError::Unauthorized("authentication required".into()).into_response();
    };
    let user = match state.db.get().await {
        Ok(conn) => {
            let session_user = pm_store::auth::user_for_session(&conn, &token);
            match session_user {
                Ok(Some(user)) => user,
                Ok(None) => match pm_store::tokens::user_for_token(&conn, &token) {
                    Ok(Some(user)) => user,
                    Ok(None) => {
                        return AppError::Unauthorized("session expired or invalid".into())
                            .into_response();
                    }
                    Err(error) => return error.into_response(),
                },
                Err(error) => return error.into_response(),
            }
        }
        Err(error) => {
            return AppError::Internal(format!("database connection: {error}")).into_response();
        }
    };
    if !can_access(&user, &method, &path) {
        return AppError::Forbidden("insufficient permissions".into()).into_response();
    }

    // Resolve the tenant scope. Single-workspace installations never send the
    // header and transparently operate in the user's first workspace.
    let workspace_id = match state.db.get().await {
        Ok(conn) => {
            let requested = request
                .headers()
                .get(WORKSPACE_HEADER)
                .and_then(|value| value.to_str().ok())
                .map(str::to_string);
            match requested {
                Some(id) => match pm_store::workspaces::membership(&conn, &id, &user.id) {
                    Ok(Some(_)) => id,
                    Ok(None) => {
                        return AppError::Forbidden("not a member of this workspace".into())
                            .into_response();
                    }
                    Err(error) => return error.into_response(),
                },
                None => match pm_store::workspaces::default_workspace_for(&conn, &user.id) {
                    Ok(Some(workspace)) => workspace.id,
                    Ok(None) => {
                        return AppError::Forbidden("user belongs to no workspace".into())
                            .into_response();
                    }
                    Err(error) => return error.into_response(),
                },
            }
        }
        Err(error) => {
            return AppError::Internal(format!("database connection: {error}")).into_response();
        }
    };

    request.extensions_mut().insert(CurrentUser(user));
    request
        .extensions_mut()
        .insert(CurrentWorkspace(workspace_id));
    let response = next.run(request).await;
    if method != axum::http::Method::GET
        && method != axum::http::Method::HEAD
        && response.status().is_success()
    {
        state.publish_mutation(method.as_str(), &path);
    }
    response
}
