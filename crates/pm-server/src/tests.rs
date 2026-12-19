use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use pm_store::{ConnectionManager, migrate_db};
use tower::ServiceExt;

use crate::app::app;
use crate::state::AppState;

async fn state() -> (tempfile::TempDir, Arc<AppState>) {
    let directory = tempfile::tempdir().expect("temporary directory");
    let pool: deadpool::managed::Pool<ConnectionManager> =
        deadpool::managed::Pool::builder(ConnectionManager {
            path: directory.path().join("test.db"),
        })
        .max_size(1)
        .build()
        .expect("pool");
    let conn = pool.get().await.expect("connection");
    migrate_db(&conn).expect("migrate");
    (directory, Arc::new(AppState { db: pool }))
}

#[tokio::test]
async fn health_and_unknown_api_routes_use_the_api_contract() {
    let (_directory, state) = state().await;

    let health = app(state.clone())
        .oneshot(
            Request::builder()
                .uri("/api/health")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("health response");
    assert_eq!(health.status(), StatusCode::OK);

    let missing = app(state)
        .oneshot(
            Request::builder()
                .uri("/api/definitely-missing")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("missing response");
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        missing
            .headers()
            .get(axum::http::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok()),
        Some("application/json")
    );
}

#[tokio::test]
async fn project_create_and_list_routes_are_wired() {
    let (_directory, state) = state().await;
    let created = app(state.clone())
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/projects")
                .header(axum::http::header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r##"{"key":"API","name":"API Test","description":"","status":"active","lead_id":null,"color":"#000000","start_date":null,"due_date":null}"##,
                ))
                .expect("request"),
        )
        .await
        .expect("create response");
    assert_eq!(created.status(), StatusCode::OK);

    let list = app(state)
        .oneshot(
            Request::builder()
                .uri("/api/projects")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("list response");
    assert_eq!(list.status(), StatusCode::OK);
}
