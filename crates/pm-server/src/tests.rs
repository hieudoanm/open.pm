use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use pm_store::{ConnectionManager, migrate_db};
use serde_json::{Value, json};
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

async fn json_request(
    state: &Arc<AppState>,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut request = Request::builder().method(method).uri(uri);
    let body = if let Some(payload) = body {
        request = request.header(axum::http::header::CONTENT_TYPE, "application/json");
        Body::from(payload.to_string())
    } else {
        Body::empty()
    };
    let response = app(state.clone())
        .oneshot(request.body(body).expect("request"))
        .await
        .expect("response");
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("response body");
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("json response")
    };
    (status, value)
}

async fn raw_request(state: &Arc<AppState>, uri: &str) -> (StatusCode, String, String) {
    let response = app(state.clone())
        .oneshot(
            Request::builder()
                .uri(uri)
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    let status = response.status();
    let content_type = response
        .headers()
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_string();
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");
    (
        status,
        content_type,
        String::from_utf8_lossy(&bytes).into_owned(),
    )
}

#[tokio::test]
async fn complete_api_crud_workflow_is_wired() {
    let (_directory, state) = state().await;

    let (status, health) = json_request(&state, "GET", "/api/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(health["status"], "ok");

    let member_payload = json!({
        "name": "Ada Lovelace",
        "email": "ada@example.com",
        "role": "Engineer",
        "avatar_color": "#111111",
        "weekly_capacity": 32.0
    });
    let (status, member) = json_request(&state, "POST", "/api/members", Some(member_payload)).await;
    assert_eq!(status, StatusCode::OK);
    let member_id = member["id"].as_str().expect("member id").to_string();

    let project_payload = json!({
        "key": "core",
        "name": "Core Platform",
        "description": "Build the core",
        "status": "active",
        "lead_id": member_id,
        "color": "#222222",
        "start_date": "2026-01-01",
        "due_date": "2026-12-31"
    });
    let (status, project) =
        json_request(&state, "POST", "/api/projects", Some(project_payload)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(project["key"], "CORE");
    let project_id = project["id"].as_str().expect("project id").to_string();

    let sprint_payload = json!({
        "project_id": project_id,
        "name": "Sprint 1",
        "goal": "Ship the first increment",
        "status": "active",
        "start_date": "2026-01-01",
        "end_date": "2026-01-14"
    });
    let (status, sprint) = json_request(&state, "POST", "/api/sprints", Some(sprint_payload)).await;
    assert_eq!(status, StatusCode::OK);
    let sprint_id = sprint["id"].as_str().expect("sprint id").to_string();

    let (status, label) = json_request(
        &state,
        "POST",
        "/api/labels",
        Some(json!({ "name": "Backend", "color": "#ff0000" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let label_id = label["id"].as_str().expect("label id").to_string();

    let task_payload = json!({
        "project_id": project_id,
        "title": "Implement API coverage",
        "description": "Cover the REST contract",
        "status": "todo",
        "priority": "high",
        "kind": "story",
        "sprint_id": sprint_id,
        "parent_id": null,
        "assignee_id": member_id,
        "reporter_id": member_id,
        "estimate": 5.0,
        "start_date": "2026-01-02",
        "due_date": "2999-01-10",
        "labels": [label_id]
    });
    let (status, task) = json_request(&state, "POST", "/api/tasks", Some(task_payload)).await;
    assert_eq!(status, StatusCode::OK);
    let task_id = task["id"].as_str().expect("task id").to_string();

    for (uri, expected_len) in [
        ("/api/members", 1),
        ("/api/projects", 1),
        ("/api/sprints", 1),
        ("/api/labels", 1),
        ("/api/tasks", 1),
    ] {
        let (status, list) = json_request(&state, "GET", uri, None).await;
        assert_eq!(status, StatusCode::OK, "{uri}");
        assert_eq!(list.as_array().expect("array").len(), expected_len, "{uri}");
    }

    let task_filter = format!(
        "/api/tasks?project_id={project_id}&status=todo&assignee_id={member_id}&sprint_id={sprint_id}&search=coverage"
    );
    let (status, filtered) = json_request(&state, "GET", &task_filter, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(filtered.as_array().expect("filtered array").len(), 1);
    let sprint_filter = format!("/api/sprints?project_id={project_id}");
    let (status, filtered_sprints) = json_request(&state, "GET", &sprint_filter, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(filtered_sprints.as_array().expect("sprints array").len(), 1);

    for uri in [
        format!("/api/members/{member_id}"),
        format!("/api/projects/{project_id}"),
        format!("/api/sprints/{sprint_id}"),
        format!("/api/tasks/{task_id}"),
    ] {
        let (status, _) = json_request(&state, "GET", &uri, None).await;
        assert_eq!(status, StatusCode::OK, "{uri}");
    }

    let (status, updated_member) = json_request(
        &state,
        "PATCH",
        &format!("/api/members/{member_id}"),
        Some(json!({ "role": "Staff Engineer", "weekly_capacity": 30.0 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated_member["role"], "Staff Engineer");

    let (status, updated_project) = json_request(
        &state,
        "PATCH",
        &format!("/api/projects/{project_id}"),
        Some(json!({ "status": "paused", "description": "Updated" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated_project["status"], "paused");

    let (status, updated_sprint) = json_request(
        &state,
        "PATCH",
        &format!("/api/sprints/{sprint_id}"),
        Some(json!({ "status": "closed", "goal": "Done" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated_sprint["status"], "closed");

    let (status, updated_label) = json_request(
        &state,
        "PATCH",
        &format!("/api/labels/{label_id}"),
        Some(json!({ "name": "API", "color": "#00ff00" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated_label["name"], "API");

    let (status, updated_task) = json_request(
        &state,
        "PATCH",
        &format!("/api/tasks/{task_id}"),
        Some(json!({ "priority": "urgent", "estimate": 8.0, "labels": [label_id] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated_task["priority"], "urgent");

    let (status, moved_task) = json_request(
        &state,
        "POST",
        &format!("/api/tasks/{task_id}/move"),
        Some(json!({ "status": "in_review", "position": 2 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(moved_task["status"], "in_review");
    assert_eq!(moved_task["position"], 2);

    let (status, comment) = json_request(
        &state,
        "POST",
        &format!("/api/tasks/{task_id}/comments"),
        Some(json!({ "author_id": member_id, "body": "Covered" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let comment_id = comment["id"].as_str().expect("comment id").to_string();
    let (status, comments) = json_request(
        &state,
        "GET",
        &format!("/api/tasks/{task_id}/comments"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(comments.as_array().expect("comments array").len(), 1);

    let (status, activity) = json_request(&state, "GET", "/api/activity?limit=50", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(activity.as_array().expect("activity array").len() >= 8);
    let project_activity = format!("/api/activity?project_id={project_id}&limit=50");
    let (status, filtered_activity) = json_request(&state, "GET", &project_activity, None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        !filtered_activity
            .as_array()
            .expect("activity array")
            .is_empty()
    );

    let (status, dashboard) = json_request(&state, "GET", "/api/dashboard", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(dashboard["project_count"], 1);
    assert_eq!(dashboard["task_count"], 1);
    let (status, export) = json_request(&state, "GET", "/api/export", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(export["tasks"].as_array().expect("tasks").len(), 1);
    assert_eq!(export["comments"].as_array().expect("comments").len(), 1);

    let (status, _) = json_request(
        &state,
        "DELETE",
        &format!("/api/comments/{comment_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    for uri in [
        format!("/api/tasks/{task_id}"),
        format!("/api/sprints/{sprint_id}"),
        format!("/api/projects/{project_id}"),
        format!("/api/members/{member_id}"),
        format!("/api/labels/{label_id}"),
    ] {
        let (status, _) = json_request(&state, "DELETE", &uri, None).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{uri}");
    }
}

#[tokio::test]
async fn seed_endpoint_is_idempotent() {
    let (_directory, state) = state().await;
    let (status, first) = json_request(&state, "POST", "/api/seed", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(first["seeded"], true);
    let (status, second) = json_request(&state, "POST", "/api/seed", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(second["seeded"], false);
    let (status, projects) = json_request(&state, "GET", "/api/projects", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(projects.as_array().expect("projects").len(), 3);
}

#[tokio::test]
async fn missing_resources_and_invalid_writes_use_error_contract() {
    let (_directory, state) = state().await;
    for (method, uri, body) in [
        ("GET", "/api/members/missing", None),
        (
            "PATCH",
            "/api/members/missing",
            Some(json!({ "name": "x" })),
        ),
        ("DELETE", "/api/members/missing", None),
        ("GET", "/api/projects/missing", None),
        (
            "PATCH",
            "/api/projects/missing",
            Some(json!({ "name": "x" })),
        ),
        ("DELETE", "/api/projects/missing", None),
        ("GET", "/api/sprints/missing", None),
        (
            "PATCH",
            "/api/sprints/missing",
            Some(json!({ "name": "x" })),
        ),
        ("DELETE", "/api/sprints/missing", None),
        ("PATCH", "/api/labels/missing", Some(json!({ "name": "x" }))),
        ("DELETE", "/api/labels/missing", None),
        ("GET", "/api/tasks/missing", None),
        ("PATCH", "/api/tasks/missing", Some(json!({ "title": "x" }))),
        (
            "POST",
            "/api/tasks/missing/move",
            Some(json!({ "status": "todo" })),
        ),
        ("DELETE", "/api/tasks/missing", None),
        ("GET", "/api/tasks/missing/comments", None),
        (
            "POST",
            "/api/tasks/missing/comments",
            Some(json!({ "body": "x" })),
        ),
        ("DELETE", "/api/comments/missing", None),
    ] {
        let (status, error) = json_request(&state, method, uri, body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {uri}");
        assert!(
            error["error"]
                .as_str()
                .expect("error message")
                .contains("not found")
        );
    }

    let (status, error) = json_request(
        &state,
        "POST",
        "/api/members",
        Some(json!({ "name": " ", "email": "", "role": "" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(error["error"].as_str().expect("error").contains("required"));

    let (status, missing) = json_request(&state, "GET", "/api/definitely-missing", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(missing["error"], "route not found");
}

#[tokio::test]
async fn static_export_spa_fallback_assets_and_missing_files_are_served() {
    let (_database_directory, state) = state().await;
    let web = tempfile::tempdir().expect("web directory");
    std::fs::write(web.path().join("index.html"), "<h1>OpenPM</h1>").expect("index");
    std::fs::create_dir_all(web.path().join("assets")).expect("assets dir");
    std::fs::write(web.path().join("assets/app.js"), "console.log('pm')").expect("asset");
    std::fs::create_dir_all(web.path().join("docs")).expect("docs dir");
    std::fs::write(web.path().join("docs/index.html"), "<h1>Docs</h1>").expect("docs index");

    unsafe {
        std::env::set_var("PM_WEB_DIST", web.path());
    }

    let (status, content_type, body) = raw_request(&state, "/").await;
    assert_eq!(status, StatusCode::OK);
    assert!(content_type.starts_with("text/html"));
    assert!(body.contains("OpenPM"));

    let (status, content_type, body) = raw_request(&state, "/assets/app.js").await;
    assert_eq!(status, StatusCode::OK);
    assert!(content_type.contains("javascript"));
    assert!(body.contains("console.log"));

    let (status, _, body) = raw_request(&state, "/docs/").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("Docs"));

    let (status, _, body) = raw_request(&state, "/client-side/route").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("OpenPM"));

    let (status, content_type, body) = raw_request(&state, "/missing.png").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(content_type, "application/json");
    assert!(body.contains("static asset not found"));

    let (status, _, body) = raw_request(&state, "/../secret").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body.contains("invalid static path"));

    unsafe {
        std::env::remove_var("PM_WEB_DIST");
    }
}
