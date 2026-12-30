use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use axum::body::Body;
use axum::http::{HeaderMap, HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Json, Response};
use axum::{Router, middleware, routing::get, routing::post};
use pm_store::{ConnectionManager, data_dir, migrate_db, seed::seed_if_empty};
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::limit::RequestBodyLimitLayer;

use crate::handlers;
use crate::state::AppState;

pub fn app(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/health", get(handlers::health))
        .route("/api/events", get(handlers::realtime::events))
        .route("/api/auth/status", get(handlers::auth::status))
        .route("/api/auth/oidc/config", get(crate::oidc::config))
        .route("/api/auth/oidc/login", get(crate::oidc::login))
        .route("/api/auth/oidc/callback", get(crate::oidc::callback))
        .route("/api/auth/setup", post(handlers::auth::setup))
        .route("/api/auth/login", post(handlers::auth::login))
        .route("/api/auth/logout", post(handlers::auth::logout))
        .route("/api/auth/me", get(handlers::auth::me))
        .route("/api/auth/password", post(handlers::auth::change_password))
        .route(
            "/api/auth/users",
            get(handlers::auth::list_users).post(handlers::auth::create_user),
        )
        .route(
            "/api/auth/users/{id}",
            axum::routing::patch(handlers::auth::update_user).delete(handlers::auth::delete_user),
        )
        .route(
            "/api/auth/tokens",
            get(handlers::auth::list_tokens).post(handlers::auth::create_token),
        )
        .route(
            "/api/auth/tokens/{id}",
            axum::routing::delete(handlers::auth::revoke_token),
        )
        .route("/api/auth/events", get(handlers::auth::auth_events))
        .route("/api/dashboard", get(handlers::dashboard))
        .route("/api/export", get(handlers::export_workspace))
        .route("/api/seed", post(handlers::seed_workspace))
        .route(
            "/api/members",
            get(handlers::members::list).post(handlers::members::create),
        )
        .route(
            "/api/members/{id}",
            get(handlers::members::get)
                .patch(handlers::members::update)
                .delete(handlers::members::remove),
        )
        .route(
            "/api/projects",
            get(handlers::projects::list).post(handlers::projects::create),
        )
        .route(
            "/api/projects/{id}",
            get(handlers::projects::get)
                .patch(handlers::projects::update)
                .delete(handlers::projects::remove),
        )
        .route(
            "/api/sprints",
            get(handlers::sprints::list).post(handlers::sprints::create),
        )
        .route(
            "/api/sprints/{id}",
            get(handlers::sprints::get)
                .patch(handlers::sprints::update)
                .delete(handlers::sprints::remove),
        )
        .route(
            "/api/labels",
            get(handlers::labels::list).post(handlers::labels::create),
        )
        .route(
            "/api/labels/{id}",
            axum::routing::patch(handlers::labels::update).delete(handlers::labels::remove),
        )
        .route(
            "/api/tasks",
            get(handlers::tasks::list).post(handlers::tasks::create),
        )
        .route(
            "/api/tasks/{id}",
            get(handlers::tasks::get)
                .patch(handlers::tasks::update)
                .delete(handlers::tasks::remove),
        )
        .route("/api/tasks/{id}/move", post(handlers::tasks::move_task))
        .route(
            "/api/tasks/{id}/attachments",
            get(handlers::attachments::list).post(handlers::attachments::upload),
        )
        .route(
            "/api/attachments/{id}/download",
            get(handlers::attachments::download),
        )
        .route(
            "/api/attachments/{id}",
            axum::routing::delete(handlers::attachments::remove),
        )
        .route(
            "/api/tasks/{id}/comments",
            get(handlers::comments::list).post(handlers::comments::create),
        )
        .route(
            "/api/tasks/{id}/dependencies",
            get(handlers::tasks::dependencies).post(handlers::tasks::add_dependency),
        )
        .route(
            "/api/tasks/{id}/dependencies/{blocker_id}",
            axum::routing::delete(handlers::tasks::remove_dependency),
        )
        .route(
            "/api/tasks/{id}/watchers",
            get(handlers::tasks::watchers_endpoint)
                .post(handlers::tasks::watch)
                .delete(handlers::tasks::unwatch),
        )
        .route("/api/notifications", get(handlers::notifications::list))
        .route(
            "/api/notifications/read-all",
            post(handlers::notifications::mark_all_read),
        )
        .route(
            "/api/notifications/{id}/read",
            post(handlers::notifications::mark_read),
        )
        .route(
            "/api/milestones",
            get(handlers::milestones::list).post(handlers::milestones::create),
        )
        .route(
            "/api/milestones/{id}",
            axum::routing::patch(handlers::milestones::update).delete(handlers::milestones::remove),
        )
        .route(
            "/api/views",
            get(handlers::saved_views::list).post(handlers::saved_views::create),
        )
        .route(
            "/api/views/{id}",
            axum::routing::patch(handlers::saved_views::update)
                .delete(handlers::saved_views::remove),
        )
        .route(
            "/api/webhooks",
            get(handlers::webhooks::list).post(handlers::webhooks::create),
        )
        .route(
            "/api/webhooks/{id}",
            axum::routing::patch(handlers::webhooks::update).delete(handlers::webhooks::remove),
        )
        .route(
            "/api/webhooks/{id}/deliveries",
            get(handlers::webhooks::deliveries),
        )
        .route("/api/webhooks/{id}/test", post(handlers::webhooks::test))
        .route(
            "/api/import",
            post(handlers::import_export::import_workspace),
        )
        .route(
            "/api/comments/{id}",
            axum::routing::patch(handlers::comments::update).delete(handlers::comments::remove),
        )
        .route("/api/activity", get(handlers::activity))
        .route(
            "/api/workspaces",
            get(handlers::workspaces::list).post(handlers::workspaces::create),
        )
        .route(
            "/api/workspaces/{id}",
            axum::routing::patch(handlers::workspaces::update).delete(handlers::workspaces::remove),
        )
        .route(
            "/api/workspaces/{id}/members",
            get(handlers::workspaces::members).post(handlers::workspaces::add_member_endpoint),
        )
        .route(
            "/api/workspaces/{id}/members/{user_id}",
            axum::routing::delete(handlers::workspaces::remove_member_endpoint),
        )
        .route("/api/search", get(handlers::search::search))
        .route(
            "/api/projects/{id}/health",
            get(handlers::health_reports::project_health),
        )
        .route(
            "/api/projects/{id}/health.csv",
            get(handlers::health_reports::project_health_csv),
        )
        .route(
            "/api/dashboard/layout",
            get(handlers::layouts::get).put(handlers::layouts::put),
        )
        .route("/api/tasks/bulk", post(handlers::bulk::bulk_update))
        .route("/api/gallery", get(handlers::attachments::gallery))
        .route("/api/factory/projects/{id}", get(handlers::factory::board))
        .route(
            "/api/factory/projects/{id}/board",
            get(handlers::factory::board),
        )
        .route(
            "/api/factory/projects/{id}/claim",
            post(handlers::factory::claim),
        )
        .route(
            "/api/factory/projects/{id}/metrics",
            get(handlers::factory::metrics),
        )
        .route(
            "/api/factory/tasks/{id}/brief",
            get(handlers::factory::brief),
        )
        .route(
            "/api/factory/tasks/{id}/events",
            get(handlers::factory::events),
        )
        .route(
            "/api/factory/tasks/{id}/heartbeat",
            post(handlers::factory::heartbeat),
        )
        .route(
            "/api/factory/tasks/{id}/fail",
            post(handlers::factory::fail),
        )
        .route(
            "/api/factory/tasks/{id}/requeue",
            post(handlers::factory::requeue),
        )
        .route(
            "/api/factory/tasks/{id}/advance",
            post(handlers::factory::advance),
        )
        .route("/api/openapi.json", get(openapi_spec))
        .route(
            "/api/inbound-email",
            post(handlers::templates::inbound_email),
        )
        .route(
            "/api/tasks/{id}/checklists",
            get(handlers::collaboration::list_checklists)
                .post(handlers::collaboration::create_checklist),
        )
        .route(
            "/api/checklists/{id}",
            axum::routing::delete(handlers::collaboration::delete_checklist),
        )
        .route(
            "/api/checklists/{id}/items",
            post(handlers::collaboration::add_checklist_item),
        )
        .route(
            "/api/checklist-items/{id}",
            axum::routing::patch(handlers::collaboration::update_checklist_item)
                .delete(handlers::collaboration::delete_checklist_item),
        )
        .route("/api/tasks/{id}/vote", post(handlers::collaboration::vote))
        .route(
            "/api/tasks/{task_id}/vote/{member_id}",
            axum::routing::delete(handlers::collaboration::unvote),
        )
        .route(
            "/api/tasks/{id}/duplicate",
            post(handlers::collaboration::duplicate_task),
        )
        .route(
            "/api/tasks/{id}/link-attachment",
            post(handlers::collaboration::attach_link),
        )
        .route(
            "/api/projects/{id}/duplicate",
            post(handlers::collaboration::duplicate_project),
        )
        .route(
            "/api/projects/{id}/automation",
            get(handlers::automation::list_rules),
        )
        .route(
            "/api/projects/{id}/automation/log",
            get(handlers::automation::rule_log),
        )
        .route("/api/automation", post(handlers::automation::create_rule))
        .route(
            "/api/automation/{id}",
            axum::routing::patch(handlers::automation::update_rule)
                .delete(handlers::automation::delete_rule),
        )
        .route("/api/templates", get(handlers::templates::list_templates))
        .route(
            "/api/templates/instantiate",
            post(handlers::templates::instantiate),
        )
        .route(
            "/api/presence",
            get(handlers::presence::list).post(handlers::presence::heartbeat),
        )
        .layer(RequestBodyLimitLayer::new(25 * 1024 * 1024))
        .layer(axum::extract::DefaultBodyLimit::max(25 * 1024 * 1024))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            crate::auth::authenticate,
        ))
        .layer(cors_layer())
        .with_state(state)
        .fallback(static_or_not_found)
}

/// Serves the static OpenAPI description of the REST API. The document is
/// maintained in `docs/openapi.json` inside the binary via include_str.
async fn openapi_spec() -> impl axum::response::IntoResponse {
    (
        [(axum::http::header::CONTENT_TYPE, "application/json")],
        include_str!("../openapi.json"),
    )
}

fn cors_layer() -> CorsLayer {
    CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(|origin, _| {
            origin.to_str().is_ok_and(|value| {
                value.starts_with("http://localhost:")
                    || value.starts_with("https://localhost:")
                    || value.starts_with("http://127.0.0.1:")
                    || value.starts_with("https://127.0.0.1:")
            })
        }))
        .allow_methods([
            axum::http::Method::GET,
            axum::http::Method::POST,
            axum::http::Method::PATCH,
            axum::http::Method::DELETE,
            axum::http::Method::OPTIONS,
        ])
        .allow_headers([
            axum::http::header::CONTENT_TYPE,
            axum::http::header::AUTHORIZATION,
        ])
        .allow_credentials(true)
}

fn api_not_found() -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(serde_json::json!({ "error": "route not found" })),
    )
        .into_response()
}

/// Returns the directory containing the static Next.js export. It can be
/// overridden when the binary and web assets are installed in separate paths.
pub fn web_dist_dir() -> PathBuf {
    std::env::var("PM_WEB_DIST")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("packages/apps/cross/tauri/out"))
}

fn safe_static_path(root: &Path, request_path: &str) -> Option<PathBuf> {
    let relative = request_path.trim_start_matches('/');
    if relative.is_empty() {
        return Some(root.join("index.html"));
    }
    let mut path = root.to_path_buf();
    for component in Path::new(relative).components() {
        match component {
            Component::Normal(part) => path.push(part),
            Component::CurDir => {}
            _ => return None,
        }
    }
    if request_path.ends_with('/') || path.is_dir() {
        path = path.join("index.html");
    }
    Some(path)
}

fn file_response(path: &Path, bytes: Vec<u8>) -> Response {
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(mime.as_ref())
            .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
    );
    (StatusCode::OK, headers, Body::from(bytes)).into_response()
}

/// Serves the exported UI for non-API paths while preserving the JSON error
/// contract for unknown API routes. Client-side routes fall back to index.html.
async fn static_or_not_found(uri: Uri) -> Response {
    let request_path = uri.path();
    if request_path.starts_with("/api/") {
        return api_not_found();
    }
    let root = web_dist_dir();
    let Some(path) = safe_static_path(&root, request_path) else {
        return (StatusCode::BAD_REQUEST, "invalid static path").into_response();
    };
    if let Ok(bytes) = tokio::fs::read(&path).await {
        return file_response(&path, bytes);
    }

    let looks_like_asset = Path::new(request_path)
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.contains('.'));
    if !looks_like_asset {
        let index = root.join("index.html");
        if let Ok(bytes) = tokio::fs::read(&index).await {
            return file_response(&index, bytes);
        }
    }
    (
        StatusCode::NOT_FOUND,
        Json(serde_json::json!({
            "error": "static asset not found; build the UI with `pnpm build` or set PM_WEB_DIST"
        })),
    )
        .into_response()
}

pub async fn serve_http() {
    let data_dir = data_dir();
    std::fs::create_dir_all(&data_dir).expect("create data dir");
    let db_path = data_dir.join("open-pm.db");
    let pool: deadpool::managed::Pool<ConnectionManager> =
        deadpool::managed::Pool::builder(ConnectionManager { path: db_path })
            .max_size(8)
            .build()
            .expect("create database pool");

    {
        let conn = pool.get().await.expect("get db connection for migration");
        migrate_db(&conn).expect("migrate db");
        if std::env::var("PM_SEED_DEMO").unwrap_or_else(|_| "true".into()) != "false" {
            seed_if_empty(&conn).expect("seed demo workspace");
        }
    }

    let host = std::env::var("HOST").unwrap_or_else(|_| "0.0.0.0".into());
    let port = std::env::var("PORT").unwrap_or_else(|_| "8080".into());
    let address = format!("{host}:{port}");
    let listener = tokio::net::TcpListener::bind(&address)
        .await
        .expect("bind HTTP listener");
    crate::escalation::spawn_escalation_loop(pool.clone());
    let automation_pool = pool.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(300));
        loop {
            interval.tick().await;
            crate::automation_hooks::automation_pass(&automation_pool).await;
        }
    });
    let state = Arc::new(AppState::new(pool, data_dir.clone()));

    println!();
    println!("  OpenPM running at http://localhost:{port}");
    println!("  Data directory: {}", data_dir.display());
    let web_dist = web_dist_dir();
    if web_dist.join("index.html").exists() {
        println!("  Web assets: {}", web_dist.display());
    } else {
        println!(
            "  Web assets not found at {} (run `pnpm build`)",
            web_dist.display()
        );
    }
    println!();

    axum::serve(listener, app(state))
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("server error");
}

#[cfg(unix)]
async fn shutdown_signal() {
    let sigint = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())
            .expect("install sigint handler")
            .recv()
            .await;
    };
    let sigterm = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("install sigterm handler")
            .recv()
            .await;
    };
    tokio::select! {
        _ = sigint => {},
        _ = sigterm => {},
    }
}

#[cfg(not(unix))]
async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}
