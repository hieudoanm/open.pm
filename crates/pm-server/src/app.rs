use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use axum::body::Body;
use axum::http::{HeaderMap, HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Json, Response};
use axum::{Router, routing::get, routing::post};
use pm_store::{ConnectionManager, data_dir, migrate_db, seed::seed_if_empty};
use tower_http::cors::CorsLayer;
use tower_http::limit::RequestBodyLimitLayer;

use crate::handlers;
use crate::state::AppState;

pub fn app(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/health", get(handlers::health))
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
            "/api/tasks/{id}/comments",
            get(handlers::comments::list).post(handlers::comments::create),
        )
        .route(
            "/api/comments/{id}",
            axum::routing::delete(handlers::comments::remove),
        )
        .route("/api/activity", get(handlers::activity))
        .layer(RequestBodyLimitLayer::new(2 * 1024 * 1024))
        .layer(CorsLayer::permissive())
        .with_state(state)
        .fallback(static_or_not_found)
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
        .unwrap_or_else(|_| PathBuf::from("packages/app/out"))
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
    let state = Arc::new(AppState { db: pool });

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
