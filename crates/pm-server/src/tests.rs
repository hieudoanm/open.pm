use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use pm_store::{ConnectionManager, auth, migrate_db};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::app::app;
use crate::state::AppState;

const ADMIN_TOKEN: &str = "test-admin-session";

async fn state_without_auth() -> (tempfile::TempDir, Arc<AppState>) {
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
    drop(conn);
    let data_dir = directory.path().to_path_buf();
    (directory, Arc::new(AppState::new(pool, data_dir)))
}

async fn state() -> (tempfile::TempDir, Arc<AppState>) {
    let (directory, state) = state_without_auth().await;
    let conn = state.db.get().await.expect("connection");
    let password_hash = bcrypt::hash("admin-password", bcrypt::DEFAULT_COST).expect("hash");
    let user = auth::create_user(
        &conn,
        "Test Admin",
        "admin@example.com",
        &password_hash,
        "admin",
        None,
    )
    .expect("admin user");
    conn.execute(
        "INSERT INTO sessions (token, user_id, created_at, expires_at) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![
            ADMIN_TOKEN,
            user.id,
            "2026-01-01T00:00:00Z",
            "2999-01-01T00:00:00Z"
        ],
    )
    .expect("test session");
    (directory, state)
}

async fn json_request_with_token(
    state: &Arc<AppState>,
    token: Option<&str>,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut request = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        request = request.header(axum::http::header::AUTHORIZATION, format!("Bearer {token}"));
    }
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

async fn json_request(
    state: &Arc<AppState>,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    json_request_with_token(state, Some(ADMIN_TOKEN), method, uri, body).await
}

async fn json_request_with_cookie(
    state: &Arc<AppState>,
    cookie: Option<&str>,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut request = Request::builder().method(method).uri(uri);
    if let Some(cookie) = cookie {
        request = request.header(axum::http::header::COOKIE, cookie);
    }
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

async fn bytes_request(
    state: &Arc<AppState>,
    method: &str,
    uri: &str,
    token: Option<&str>,
    content_type: Option<&str>,
    bytes: Vec<u8>,
) -> (StatusCode, String, Vec<u8>) {
    let mut request = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        request = request.header(axum::http::header::AUTHORIZATION, format!("Bearer {token}"));
    }
    if let Some(content_type) = content_type {
        request = request.header(axum::http::header::CONTENT_TYPE, content_type);
    }
    let response = app(state.clone())
        .oneshot(request.body(Body::from(bytes)).expect("request"))
        .await
        .expect("response");
    let status = response.status();
    let response_content_type = response
        .headers()
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_string();
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body")
        .to_vec();
    (status, response_content_type, bytes)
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

#[tokio::test]
async fn authentication_setup_login_users_and_role_permissions_are_enforced() {
    let (_directory, state) = state_without_auth().await;

    let (status, initial) =
        json_request_with_token(&state, None, "GET", "/api/auth/status", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(initial["initialized"], false);
    assert_eq!(initial["authenticated"], false);

    let (status, _) = json_request_with_token(&state, None, "GET", "/api/projects", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _) = json_request_with_token(
        &state,
        None,
        "POST",
        "/api/auth/setup",
        Some(json!({ "name": "Admin", "email": "admin@example.com", "password": "short" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, setup) = json_request_with_token(
        &state,
        None,
        "POST",
        "/api/auth/setup",
        Some(
            json!({ "name": "Admin", "email": "admin@example.com", "password": "admin-password" }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(setup["user"]["role"], "admin");
    assert!(setup["user"]["member_id"].is_string());
    let admin_token = setup["token"].as_str().expect("admin token").to_string();

    let (status, _) = json_request_with_token(
        &state,
        None,
        "POST",
        "/api/auth/setup",
        Some(json!({ "name": "Second", "email": "second@example.com", "password": "second-password" })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, _) = json_request_with_token(
        &state,
        None,
        "POST",
        "/api/auth/login",
        Some(json!({ "email": "admin@example.com", "password": "wrong-password" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, login) = json_request_with_token(
        &state,
        None,
        "POST",
        "/api/auth/login",
        Some(json!({ "email": "ADMIN@example.com", "password": "admin-password" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(login["token"].is_string());

    let (status, me) =
        json_request_with_token(&state, Some(&admin_token), "GET", "/api/auth/me", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["email"], "admin@example.com");

    let (status, project) = json_request_with_token(
        &state,
        Some(&admin_token),
        "POST",
        "/api/projects",
        Some(json!({ "key": "core", "name": "Core" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let project_id = project["id"].as_str().expect("project id").to_string();

    let mut tokens = Vec::new();
    for (name, role) in [("Member User", "member"), ("Viewer User", "viewer")] {
        let email = format!("{}@example.com", role);
        let (status, user) = json_request_with_token(
            &state,
            Some(&admin_token),
            "POST",
            "/api/auth/users",
            Some(json!({
                "name": name,
                "email": email,
                "password": format!("{role}-password"),
                "role": role,
                "member_id": null
            })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(user["role"], role);
        let (status, login) = json_request_with_token(
            &state,
            None,
            "POST",
            "/api/auth/login",
            Some(json!({ "email": email, "password": format!("{role}-password") })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        tokens.push(login["token"].as_str().expect("token").to_string());
    }
    let member_token = &tokens[0];
    let viewer_token = &tokens[1];

    let (status, _) =
        json_request_with_token(&state, Some(viewer_token), "GET", "/api/projects", None).await;
    assert_eq!(status, StatusCode::OK);
    for uri in ["/api/export", "/api/auth/users"] {
        let (status, _) =
            json_request_with_token(&state, Some(viewer_token), "GET", uri, None).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{uri}");
    }
    let (status, _) = json_request_with_token(
        &state,
        Some(viewer_token),
        "POST",
        "/api/tasks",
        Some(json!({ "project_id": project_id, "title": "Viewer cannot write" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = json_request_with_token(
        &state,
        Some(member_token),
        "POST",
        "/api/projects",
        Some(json!({ "key": "denied", "name": "Denied" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, task) = json_request_with_token(
        &state,
        Some(member_token),
        "POST",
        "/api/tasks",
        Some(json!({ "project_id": project_id, "title": "Member can write" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(task["title"], "Member can write");

    let (status, users) =
        json_request_with_token(&state, Some(&admin_token), "GET", "/api/auth/users", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(users.as_array().expect("users").len(), 3);

    let admin_id = setup["user"]["id"].as_str().expect("admin id");
    let (status, _) = json_request_with_token(
        &state,
        Some(&admin_token),
        "DELETE",
        &format!("/api/auth/users/{admin_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) =
        json_request_with_token(&state, Some(member_token), "POST", "/api/auth/logout", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) =
        json_request_with_token(&state, Some(member_token), "GET", "/api/projects", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn attachments_upload_download_delete_and_export_metadata() {
    let (_directory, state) = state().await;
    let (status, project) = json_request(
        &state,
        "POST",
        "/api/projects",
        Some(json!({ "key": "files", "name": "Files" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, task) = json_request(
        &state,
        "POST",
        "/api/tasks",
        Some(json!({ "project_id": project["id"], "title": "Attach evidence" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let task_id = task["id"].as_str().expect("task id");

    let boundary = "openpm-test-boundary";
    let multipart = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"spec.txt\"\r\nContent-Type: text/plain\r\n\r\nhello attachment\r\n--{boundary}--\r\n"
    );
    let (status, _, bytes) = bytes_request(
        &state,
        "POST",
        &format!("/api/tasks/{task_id}/attachments"),
        Some(ADMIN_TOKEN),
        Some(&format!("multipart/form-data; boundary={boundary}")),
        multipart.into_bytes(),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&bytes)
    );
    let attachment: Value = serde_json::from_slice(&bytes).expect("attachment json");
    assert_eq!(attachment["filename"], "spec.txt");
    assert_eq!(attachment["size_bytes"], 16);
    let attachment_id = attachment["id"].as_str().expect("attachment id");

    let (status, list) = json_request(
        &state,
        "GET",
        &format!("/api/tasks/{task_id}/attachments"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list.as_array().expect("attachments").len(), 1);

    let (status, content_type, bytes) = bytes_request(
        &state,
        "GET",
        &format!("/api/attachments/{attachment_id}/download"),
        Some(ADMIN_TOKEN),
        None,
        Vec::new(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(content_type, "text/plain");
    assert_eq!(bytes, b"hello attachment");

    let (status, export) = json_request(&state, "GET", "/api/export", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        export["attachments"].as_array().expect("attachments").len(),
        1
    );
    assert_eq!(export["users"].as_array().expect("users").len(), 1);

    let (status, _) = json_request(
        &state,
        "DELETE",
        &format!("/api/attachments/{attachment_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, _) = bytes_request(
        &state,
        "GET",
        &format!("/api/attachments/{attachment_id}/download"),
        Some(ADMIN_TOKEN),
        None,
        Vec::new(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, error) = json_request(&state, "GET", "/api/tasks/missing/attachments", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(
        error["error"]
            .as_str()
            .expect("error")
            .contains("not found")
    );
}

#[tokio::test]
async fn mutating_requests_publish_realtime_workspace_events() {
    let (_directory, state) = state().await;
    let mut receiver = state.events.subscribe();
    let (status, _) = json_request(
        &state,
        "POST",
        "/api/labels",
        Some(json!({ "name": "Realtime", "color": "#111111" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let payload = tokio::time::timeout(std::time::Duration::from_secs(1), receiver.recv())
        .await
        .expect("event timeout")
        .expect("event");
    assert!(payload.contains("workspace.changed"));
}

async fn login_token(state: &Arc<AppState>, email: &str, password: &str) -> String {
    let (status, login) = json_request_with_token(
        state,
        None,
        "POST",
        "/api/auth/login",
        Some(json!({ "email": email, "password": password })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    login["token"].as_str().expect("token").to_string()
}

async fn create_login_user(
    state: &Arc<AppState>,
    name: &str,
    email: &str,
    role: &str,
    password: &str,
) -> Value {
    let (status, user) = json_request(
        state,
        "POST",
        "/api/auth/users",
        Some(json!({
            "name": name,
            "email": email,
            "password": password,
            "role": role,
            "member_id": null
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    user
}

#[tokio::test]
async fn user_management_password_change_and_cookie_sessions() {
    let (_directory, state) = state().await;

    let (status, _) = json_request_with_token(
        &state,
        None,
        "POST",
        "/api/auth/login",
        Some(json!({ "email": "nobody@example.com", "password": "unknown-password" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let admin_token = login_token(&state, "admin@example.com", "admin-password").await;
    let (status, me) = json_request_with_cookie(
        &state,
        Some(&format!("pm_session={admin_token}")),
        "GET",
        "/api/auth/me",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["email"], "admin@example.com");
    let admin_id = me["id"].as_str().expect("admin id").to_string();

    let (status, status_body) = json_request_with_cookie(
        &state,
        Some(&format!("pm_session={admin_token}")),
        "GET",
        "/api/auth/status",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(status_body["authenticated"], true);
    assert_eq!(status_body["initialized"], true);

    let member = create_login_user(
        &state,
        "Managed Member",
        "managed@example.com",
        "member",
        "managed-password",
    )
    .await;
    let member_user_id = member["id"].as_str().expect("user id").to_string();
    let member_token = login_token(&state, "managed@example.com", "managed-password").await;

    let (status, _) = json_request_with_token(
        &state,
        Some(&member_token),
        "POST",
        "/api/auth/users",
        Some(json!({
            "name": "Forbidden",
            "email": "forbidden@example.com",
            "password": "forbidden-password",
            "role": "viewer",
            "member_id": null
        })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = json_request(
        &state,
        "POST",
        "/api/auth/users",
        Some(json!({
            "name": "Weak",
            "email": "weak@example.com",
            "password": "short",
            "role": "viewer",
            "member_id": null
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = json_request(
        &state,
        "PATCH",
        "/api/auth/users/missing",
        Some(json!({ "name": "Ghost" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, updated) = json_request(
        &state,
        "PATCH",
        &format!("/api/auth/users/{member_user_id}"),
        Some(json!({
            "name": "Renamed Member",
            "email": "renamed@example.com",
            "role": "viewer",
            "member_id": null
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["name"], "Renamed Member");
    assert_eq!(updated["email"], "renamed@example.com");
    assert_eq!(updated["role"], "viewer");

    let (status, _) = json_request(
        &state,
        "PATCH",
        &format!("/api/auth/users/{admin_id}"),
        Some(json!({ "role": "member" })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, _) = json_request_with_token(
        &state,
        Some(&admin_token),
        "POST",
        "/api/auth/password",
        Some(json!({ "current_password": "wrong-password", "new_password": "new-password-1" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _) = json_request_with_token(
        &state,
        Some(&admin_token),
        "POST",
        "/api/auth/password",
        Some(json!({ "current_password": "admin-password", "new_password": "new-password-1" })),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _) =
        json_request_with_token(&state, Some(&admin_token), "GET", "/api/auth/me", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let fresh_token = login_token(&state, "admin@example.com", "new-password-1").await;

    let (status, _) = json_request_with_token(
        &state,
        Some(&fresh_token),
        "PATCH",
        &format!("/api/auth/users/{member_user_id}"),
        Some(json!({ "password": "reset-password-1" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) =
        json_request_with_token(&state, Some(&member_token), "GET", "/api/auth/me", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, login) = json_request_with_token(
        &state,
        None,
        "POST",
        "/api/auth/login",
        Some(json!({ "email": "renamed@example.com", "password": "reset-password-1" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(login["token"].is_string());

    let (status, _) = json_request_with_token(
        &state,
        Some(&fresh_token),
        "DELETE",
        "/api/auth/users/missing",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = json_request_with_token(
        &state,
        Some(&fresh_token),
        "DELETE",
        &format!("/api/auth/users/{member_user_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, users) =
        json_request_with_token(&state, Some(&fresh_token), "GET", "/api/auth/users", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(users.as_array().expect("users").len(), 1);
}

#[tokio::test]
async fn expired_sessions_are_rejected() {
    let (_directory, state) = state().await;
    let conn = state.db.get().await.expect("connection");
    let user = auth::create_user(
        &conn,
        "Expired User",
        "expired@example.com",
        &bcrypt::hash("expired-password", bcrypt::DEFAULT_COST).expect("hash"),
        "viewer",
        None,
    )
    .expect("user");
    conn.execute(
        "INSERT INTO sessions (token, user_id, created_at, expires_at) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![
            "expired-token",
            user.id,
            "2020-01-01T00:00:00Z",
            "2020-01-02T00:00:00Z"
        ],
    )
    .expect("expired session");
    drop(conn);

    let (status, _) =
        json_request_with_token(&state, Some("expired-token"), "GET", "/api/projects", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, _) = json_request_with_cookie(
        &state,
        Some("other=value; pm_session="),
        "GET",
        "/api/projects",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn comment_deletion_is_limited_to_authors_and_admins() {
    let (_directory, state) = state().await;
    let (status, member) = json_request(
        &state,
        "POST",
        "/api/members",
        Some(json!({ "name": "Author", "email": "author@example.com", "role": "Engineer" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let member_id = member["id"].as_str().expect("member id").to_string();

    let (status, project) = json_request(
        &state,
        "POST",
        "/api/projects",
        Some(json!({ "key": "cmt", "name": "Comments" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, task) = json_request(
        &state,
        "POST",
        "/api/tasks",
        Some(json!({ "project_id": project["id"], "title": "Discuss" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let task_id = task["id"].as_str().expect("task id");
    let (status, comment) = json_request(
        &state,
        "POST",
        &format!("/api/tasks/{task_id}/comments"),
        Some(json!({ "author_id": member_id, "body": "Mine" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let comment_id = comment["id"].as_str().expect("comment id");

    let outsider = create_login_user(
        &state,
        "Outsider",
        "outsider@example.com",
        "member",
        "outsider-password",
    )
    .await;
    assert!(outsider["id"].is_string());
    let outsider_token = login_token(&state, "outsider@example.com", "outsider-password").await;

    let (status, _) = json_request_with_token(
        &state,
        Some(&outsider_token),
        "DELETE",
        &format!("/api/comments/{comment_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = json_request(
        &state,
        "DELETE",
        &format!("/api/comments/{comment_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn attachment_error_paths_and_permissions_are_enforced() {
    let (_directory, state) = state().await;
    let (status, project) = json_request(
        &state,
        "POST",
        "/api/projects",
        Some(json!({ "key": "att", "name": "Attachments" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, task) = json_request(
        &state,
        "POST",
        "/api/tasks",
        Some(json!({ "project_id": project["id"], "title": "Files" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let task_id = task["id"].as_str().expect("task id");

    let boundary = "openpm-errors";
    let content_type = format!("multipart/form-data; boundary={boundary}");
    let upload_uri = format!("/api/tasks/{task_id}/attachments");

    let (status, _, _) = bytes_request(
        &state,
        "POST",
        "/api/tasks/missing/attachments",
        Some(ADMIN_TOKEN),
        Some(&content_type),
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.txt\"\r\n\r\nx\r\n--{boundary}--\r\n"
        )
        .into_bytes(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _, body) = bytes_request(
        &state,
        "POST",
        &upload_uri,
        Some(ADMIN_TOKEN),
        Some(&content_type),
        b"not a multipart body".to_vec(),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "{}",
        String::from_utf8_lossy(&body)
    );

    let no_file = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"other\"\r\n\r\nvalue\r\n--{boundary}--\r\n"
    );
    let (status, _, body) = bytes_request(
        &state,
        "POST",
        &upload_uri,
        Some(ADMIN_TOKEN),
        Some(&content_type),
        no_file.into_bytes(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(String::from_utf8_lossy(&body).contains("file field is required"));

    let empty_file = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"empty.txt\"\r\n\r\n\r\n--{boundary}--\r\n"
    );
    let (status, _, body) = bytes_request(
        &state,
        "POST",
        &upload_uri,
        Some(ADMIN_TOKEN),
        Some(&content_type),
        empty_file.into_bytes(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(String::from_utf8_lossy(&body).contains("cannot be empty"));

    let traversal = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"../../etc/passwd\"\r\nContent-Type: text/plain\r\n\r\nsecret bytes\r\n--{boundary}--\r\n"
    );
    let (status, _, body) = bytes_request(
        &state,
        "POST",
        &upload_uri,
        Some(ADMIN_TOKEN),
        Some(&content_type),
        traversal.into_bytes(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    let attachment: Value = serde_json::from_slice(&body).expect("attachment");
    assert_eq!(attachment["filename"], "passwd");
    let attachment_id = attachment["id"]
        .as_str()
        .expect("attachment id")
        .to_string();

    let outsider = create_login_user(
        &state,
        "Not Uploader",
        "notuploader@example.com",
        "member",
        "notuploader-password",
    )
    .await;
    assert!(outsider["id"].is_string());
    let outsider_token =
        login_token(&state, "notuploader@example.com", "notuploader-password").await;

    let (status, _) = json_request_with_token(
        &state,
        Some(&outsider_token),
        "DELETE",
        &format!("/api/attachments/{attachment_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let viewer = create_login_user(
        &state,
        "Attachment Viewer",
        "attviewer@example.com",
        "viewer",
        "attviewer-password",
    )
    .await;
    assert!(viewer["id"].is_string());
    let viewer_token = login_token(&state, "attviewer@example.com", "attviewer-password").await;
    let (status, _, _) = bytes_request(
        &state,
        "POST",
        &upload_uri,
        Some(&viewer_token),
        Some(&content_type),
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"v.txt\"\r\n\r\nx\r\n--{boundary}--\r\n"
        )
        .into_bytes(),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = json_request(&state, "DELETE", "/api/attachments/missing", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = json_request(
        &state,
        "DELETE",
        &format!("/api/attachments/{attachment_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _, _) = bytes_request(
        &state,
        "GET",
        "/api/attachments/missing/download",
        Some(ADMIN_TOKEN),
        None,
        Vec::new(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn realtime_endpoint_streams_sse_events() {
    let (_directory, state) = state().await;
    let publisher = state.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        publisher.publish_workspace_change();
    });

    let response = app(state.clone())
        .oneshot(
            Request::builder()
                .uri("/api/events")
                .header(
                    axum::http::header::AUTHORIZATION,
                    format!("Bearer {ADMIN_TOKEN}"),
                )
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::OK);
    let content_type = response
        .headers()
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_string();
    assert!(content_type.starts_with("text/event-stream"));

    let collected = tokio::time::timeout(
        std::time::Duration::from_millis(400),
        to_bytes(response.into_body(), usize::MAX),
    )
    .await;
    assert!(collected.is_err(), "event streams stay open");

    let (status, _) = json_request_with_token(&state, None, "GET", "/api/events", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn serve_http_boots_migrates_and_seeds_a_real_listener() {
    let directory = tempfile::tempdir().expect("data directory");
    unsafe {
        std::env::set_var("PM_DATA", directory.path());
        std::env::set_var("HOST", "127.0.0.1");
        std::env::set_var("PORT", "0");
        std::env::set_var("PM_SEED_DEMO", "true");
    }

    let server = tokio::spawn(crate::app::serve_http());
    tokio::time::sleep(std::time::Duration::from_millis(800)).await;
    server.abort();

    let db_path = directory.path().join("open-pm.db");
    assert!(db_path.exists(), "database should be created");
    let conn = rusqlite::Connection::open(&db_path).expect("open database");
    let projects: i64 = conn
        .query_row("SELECT COUNT(*) FROM projects", [], |row| row.get(0))
        .expect("count projects");
    assert_eq!(projects, 3, "demo seed should populate projects");

    unsafe {
        std::env::remove_var("PM_DATA");
        std::env::remove_var("HOST");
        std::env::remove_var("PORT");
        std::env::remove_var("PM_SEED_DEMO");
    }
}

#[tokio::test]
async fn attachment_filename_and_size_validation_edges() {
    let (_directory, state) = state().await;
    let (status, project) = json_request(
        &state,
        "POST",
        "/api/projects",
        Some(json!({ "key": "edge", "name": "Edges" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, task) = json_request(
        &state,
        "POST",
        "/api/tasks",
        Some(json!({ "project_id": project["id"], "title": "Edge files" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let task_id = task["id"].as_str().expect("task id");
    let upload_uri = format!("/api/tasks/{task_id}/attachments");
    let boundary = "openpm-edge";
    let content_type = format!("multipart/form-data; boundary={boundary}");

    let empty_name = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"../\"\r\n\r\ndata\r\n--{boundary}--\r\n"
    );
    let (status, _, body) = bytes_request(
        &state,
        "POST",
        &upload_uri,
        Some(ADMIN_TOKEN),
        Some(&content_type),
        empty_name.into_bytes(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(String::from_utf8_lossy(&body).contains("filename is required"));

    let long_name = "a".repeat(200) + ".txt";
    let quoted = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"  {long_name}  \"\r\nContent-Type: text/plain\r\n\r\nquoted data\r\n--{boundary}--\r\n"
    );
    let (status, _, body) = bytes_request(
        &state,
        "POST",
        &upload_uri,
        Some(ADMIN_TOKEN),
        Some(&content_type),
        quoted.into_bytes(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    let attachment: Value = serde_json::from_slice(&body).expect("attachment json");
    assert_eq!(
        attachment["filename"].as_str().expect("filename").len(),
        160
    );
    let stored_id = attachment["id"].as_str().expect("id").to_string();

    let conn = state.db.get().await.expect("connection");
    conn.execute(
        "INSERT INTO attachments (id, task_id, filename, content_type, size_bytes, storage_path, uploaded_by, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, ?7)",
        rusqlite::params![
            "ghost-file",
            task_id,
            "ghost.txt",
            "text/plain",
            3,
            "attachments/does-not-exist",
            "2026-01-01T00:00:00Z"
        ],
    )
    .expect("ghost attachment");
    drop(conn);
    let (status, _, _) = bytes_request(
        &state,
        "GET",
        "/api/attachments/ghost-file/download",
        Some(ADMIN_TOKEN),
        None,
        Vec::new(),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let mut oversized = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"big.bin\"\r\nContent-Type: application/octet-stream\r\n\r\n"
    ).into_bytes();
    oversized.extend_from_slice(&vec![b'x'; 20 * 1024 * 1024 + 1]);
    oversized.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let (status, _, body) = bytes_request(
        &state,
        "POST",
        &upload_uri,
        Some(ADMIN_TOKEN),
        Some(&content_type),
        oversized,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "got {}: {}",
        status,
        String::from_utf8_lossy(&body)
    );
    assert!(
        String::from_utf8_lossy(&body).contains("20 MiB"),
        "{}",
        String::from_utf8_lossy(&body)
    );

    let (status, _) = json_request(
        &state,
        "DELETE",
        &format!("/api/attachments/{stored_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}
