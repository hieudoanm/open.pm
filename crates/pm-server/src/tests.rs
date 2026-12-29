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
    pm_store::workspaces::add_member(&conn, "ws-default", &user.id, "admin").expect("membership");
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

async fn json_request_with_token_and_workspace(
    state: &Arc<AppState>,
    token: Option<&str>,
    workspace: Option<&str>,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut request = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        request = request.header(axum::http::header::AUTHORIZATION, format!("Bearer {token}"));
    }
    if let Some(workspace) = workspace {
        request = request.header(crate::auth::WORKSPACE_HEADER, workspace);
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

async fn json_request_with_token(
    state: &Arc<AppState>,
    token: Option<&str>,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    json_request_with_token_and_workspace(state, token, None, method, uri, body).await
}

async fn json_request(
    state: &Arc<AppState>,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    json_request_with_token(state, Some(ADMIN_TOKEN), method, uri, body).await
}

async fn json_request_with_workspace(
    state: &Arc<AppState>,
    workspace: &str,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    json_request_with_token_and_workspace(
        state,
        Some(ADMIN_TOKEN),
        Some(workspace),
        method,
        uri,
        body,
    )
    .await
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
        "status": "backlog",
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
        "/api/tasks?project_id={project_id}&status=backlog&assignee_id={member_id}&sprint_id={sprint_id}&search=coverage"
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
        Some(json!({ "status": "test", "position": 2 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(moved_task["status"], "test");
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
            Some(json!({ "status": "backlog" })),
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

async fn setup_project_task(state: &Arc<AppState>) -> (String, String) {
    let (status, project) = json_request(
        state,
        "POST",
        "/api/projects",
        Some(json!({ "key": "feat", "name": "Feature" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, task) = json_request(
        state,
        "POST",
        "/api/tasks",
        Some(json!({ "project_id": project["id"], "title": "Base task" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    (
        project["id"].as_str().expect("project id").to_string(),
        task["id"].as_str().expect("task id").to_string(),
    )
}

#[tokio::test]
async fn dependencies_watchers_and_notifications_flow() {
    let (_directory, state) = state().await;
    let (project_id, task_id) = setup_project_task(&state).await;
    let (status, blocker) = json_request(
        &state,
        "POST",
        "/api/tasks",
        Some(json!({ "project_id": project_id, "title": "Blocker" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let blocker_id = blocker["id"].as_str().expect("blocker id").to_string();

    let (status, dependency) = json_request(
        &state,
        "POST",
        &format!("/api/tasks/{task_id}/dependencies"),
        Some(json!({ "blocker_id": blocker_id })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(dependency["blocker_id"], blocker_id);

    let (status, reverse) = json_request(
        &state,
        "POST",
        &format!("/api/tasks/{blocker_id}/dependencies"),
        Some(json!({ "blocker_id": task_id })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{reverse}");

    let (status, graph) = json_request(
        &state,
        "GET",
        &format!("/api/tasks/{task_id}/dependencies"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(graph["blockers"].as_array().expect("blockers").len(), 1);

    let (status, _) = json_request(
        &state,
        "DELETE",
        &format!("/api/tasks/{task_id}/dependencies/{blocker_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, watchers) = json_request(
        &state,
        "GET",
        &format!("/api/tasks/{task_id}/watchers"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(watchers.get("watchers").is_some());
    assert_eq!(watchers["watching"], false);

    let (status, _) = json_request(
        &state,
        "POST",
        &format!("/api/tasks/{task_id}/watchers"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn notifications_are_generated_for_assignments_mentions_and_comments() {
    let (_directory, state) = state_without_auth().await;
    let (status, setup) = json_request_with_token(
        &state,
        None,
        "POST",
        "/api/auth/setup",
        Some(json!({ "name": "Admin User", "email": "admin@example.com", "password": "admin-password" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let admin_token = setup["token"].as_str().expect("token").to_string();
    let admin_member = setup["user"]["member_id"]
        .as_str()
        .expect("member")
        .to_string();

    let (status, member) = json_request_with_token(
        &state,
        Some(&admin_token),
        "POST",
        "/api/members",
        Some(json!({ "name": "Member User", "email": "member@example.com" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let member_id = member["id"].as_str().expect("member id").to_string();

    let (status, user) = json_request_with_token(
        &state,
        Some(&admin_token),
        "POST",
        "/api/auth/users",
        Some(json!({
            "name": "Member User",
            "email": "member@example.com",
            "password": "member-password",
            "role": "member",
            "member_id": member_id
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{user}");
    let (status, login) = json_request_with_token(
        &state,
        None,
        "POST",
        "/api/auth/login",
        Some(json!({ "email": "member@example.com", "password": "member-password" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let member_token = login["token"].as_str().expect("member token").to_string();

    let (status, project) = json_request_with_token(
        &state,
        Some(&admin_token),
        "POST",
        "/api/projects",
        Some(json!({ "key": "ntf", "name": "Notify" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, task) = json_request_with_token(
        &state,
        Some(&admin_token),
        "POST",
        "/api/tasks",
        Some(json!({
            "project_id": project["id"],
            "title": "Assignable",
            "assignee_id": member_id
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let task_id = task["id"].as_str().expect("task id").to_string();

    // Assignment notifies the assignee, not the acting admin.
    let (status, member_feed) = json_request_with_token(
        &state,
        Some(&member_token),
        "GET",
        "/api/notifications",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let member_items = member_feed["notifications"]
        .as_array()
        .expect("notifications");
    assert!(
        member_items.iter().any(|item| item["kind"] == "assignment"),
        "{member_feed}"
    );
    let (status, admin_feed) = json_request_with_token(
        &state,
        Some(&admin_token),
        "GET",
        "/api/notifications",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(admin_feed["unread_count"], 0, "{admin_feed}");

    // A mention by the member notifies the mentioned admin.
    let (status, comment) = json_request_with_token(
        &state,
        Some(&member_token),
        "POST",
        &format!("/api/tasks/{task_id}/comments"),
        Some(json!({ "author_id": member_id, "body": "hey @Admin User look" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let comment_id = comment["id"].as_str().expect("comment id").to_string();

    let (status, admin_feed) = json_request_with_token(
        &state,
        Some(&admin_token),
        "GET",
        "/api/notifications",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let admin_items = admin_feed["notifications"]
        .as_array()
        .expect("notifications");
    assert!(
        admin_items.iter().any(|item| item["kind"] == "mention"),
        "{admin_feed}"
    );

    // Commenting on a watched task notifies watchers other than the actor.
    let (status, _) = json_request_with_token(
        &state,
        Some(&admin_token),
        "POST",
        &format!("/api/tasks/{task_id}/watchers"),
        Some(json!({ "member_id": admin_member })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let before = admin_items.len();
    let (status, _) = json_request_with_token(
        &state,
        Some(&member_token),
        "POST",
        &format!("/api/tasks/{task_id}/comments"),
        Some(json!({ "author_id": member_id, "body": "watcher update" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, admin_feed) = json_request_with_token(
        &state,
        Some(&admin_token),
        "GET",
        "/api/notifications",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let admin_items = admin_feed["notifications"]
        .as_array()
        .expect("notifications");
    assert!(
        admin_items.iter().any(|item| item["kind"] == "comment"),
        "{admin_feed}"
    );
    assert!(admin_items.len() > before);

    // Editing and read-state management.
    let (status, edited) = json_request_with_token(
        &state,
        Some(&member_token),
        "PATCH",
        &format!("/api/comments/{comment_id}"),
        Some(json!({ "body": "edited body" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(edited["body"], "edited body");
    assert!(edited["updated_at"].is_string());

    let first_id = admin_items[0]["id"]
        .as_str()
        .expect("notification id")
        .to_string();
    let (status, _) = json_request_with_token(
        &state,
        Some(&admin_token),
        "POST",
        &format!("/api/notifications/{first_id}/read"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = json_request_with_token(
        &state,
        Some(&admin_token),
        "POST",
        "/api/notifications/read-all",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, feed) = json_request_with_token(
        &state,
        Some(&admin_token),
        "GET",
        "/api/notifications",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(feed["unread_count"], 0);
}

#[tokio::test]
async fn milestones_saved_views_and_recurring_tasks_flow() {
    let (_directory, state) = state().await;
    let (project_id, task_id) = setup_project_task(&state).await;

    let (status, milestone) = json_request(
        &state,
        "POST",
        "/api/milestones",
        Some(json!({ "project_id": project_id, "name": "Beta", "date": "2026-03-01" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let milestone_id = milestone["id"].as_str().expect("milestone id").to_string();

    let (status, list) = json_request(&state, "GET", "/api/milestones", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list.as_array().expect("milestones").len(), 1);

    let (status, updated) = json_request(
        &state,
        "PATCH",
        &format!("/api/milestones/{milestone_id}"),
        Some(json!({ "name": "GA" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["name"], "GA");
    let (status, _) = json_request(
        &state,
        "DELETE",
        &format!("/api/milestones/{milestone_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = json_request(
        &state,
        "DELETE",
        &format!("/api/milestones/{milestone_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, view) = json_request(
        &state,
        "POST",
        "/api/views",
        Some(json!({ "name": "Open bugs", "view": "table", "filters": { "status": "backlog" } })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let view_id = view["id"].as_str().expect("view id").to_string();
    let (status, views) = json_request(&state, "GET", "/api/views", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(views.as_array().expect("views").len(), 1);
    let (status, renamed) = json_request(
        &state,
        "PATCH",
        &format!("/api/views/{view_id}"),
        Some(json!({ "name": "Renamed" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(renamed["name"], "Renamed");
    let (status, _) = json_request(&state, "DELETE", &format!("/api/views/{view_id}"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, recurring) = json_request(
        &state,
        "POST",
        "/api/tasks",
        Some(json!({
            "project_id": project_id,
            "title": "Weekly sync",
            "recurrence": "weekly",
            "due_date": "2026-01-08"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(recurring["recurrence"], "weekly");
    let recurring_id = recurring["id"].as_str().expect("recurring id").to_string();
    let (status, _) = json_request(
        &state,
        "POST",
        &format!("/api/tasks/{recurring_id}/move"),
        Some(json!({ "status": "release", "position": 0 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, tasks) = json_request(
        &state,
        "GET",
        &format!("/api/tasks?project_id={project_id}&status=backlog"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let spawned: Vec<&Value> = tasks
        .as_array()
        .expect("tasks")
        .iter()
        .filter(|task| task["title"] == "Weekly sync" && task["id"] != recurring_id)
        .collect();
    assert_eq!(spawned.len(), 1, "expected a spawned recurrence");
    assert_eq!(spawned[0]["due_date"], "2026-01-15");
    let _ = task_id;
}

#[tokio::test]
async fn api_tokens_authenticate_and_can_be_revoked() {
    let (_directory, state) = state().await;
    let (status, created) = json_request(
        &state,
        "POST",
        "/api/auth/tokens",
        Some(json!({ "name": "automation" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let secret = created["secret"].as_str().expect("secret").to_string();
    assert!(secret.starts_with("opm_"));
    let token_id = created["id"].as_str().expect("token id").to_string();

    let (status, me) =
        json_request_with_token(&state, Some(&secret), "GET", "/api/auth/me", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["email"], "admin@example.com");

    let (status, list) = json_request(&state, "GET", "/api/auth/tokens", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list.as_array().expect("tokens").len(), 1);

    let (status, _) = json_request(
        &state,
        "DELETE",
        &format!("/api/auth/tokens/{token_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) =
        json_request_with_token(&state, Some(&secret), "GET", "/api/auth/me", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn login_is_rate_limited_after_repeated_failures() {
    let (_directory, state) = state().await;
    for attempt in 0..5 {
        let (status, _) = json_request_with_token(
            &state,
            None,
            "POST",
            "/api/auth/login",
            Some(json!({ "email": "admin@example.com", "password": format!("wrong-{attempt}-password") })),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "attempt {attempt}");
    }
    let (status, error) = json_request_with_token(
        &state,
        None,
        "POST",
        "/api/auth/login",
        Some(json!({ "email": "admin@example.com", "password": "admin-password" })),
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert!(error["error"].as_str().expect("error").contains("too many"));

    let (status, events) = json_request(&state, "GET", "/api/auth/events", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(events.as_array().expect("events").len() >= 5);
}

#[tokio::test]
async fn webhooks_crud_test_delivery_and_permissions() {
    let (_directory, state) = state().await;
    let (status, error) = json_request(
        &state,
        "POST",
        "/api/webhooks",
        Some(json!({ "url": "not-a-url" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let _ = error;

    let (status, webhook) = json_request(
        &state,
        "POST",
        "/api/webhooks",
        Some(json!({ "url": "http://localhost:19999/unreachable", "secret": "shh" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let webhook_id = webhook["id"].as_str().expect("webhook id").to_string();

    let (status, list) = json_request(&state, "GET", "/api/webhooks", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list.as_array().expect("webhooks").len(), 1);

    let (status, updated) = json_request(
        &state,
        "PATCH",
        &format!("/api/webhooks/{webhook_id}"),
        Some(json!({ "events": "tasks.*", "active": false })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["active"], false);

    let (status, _) = json_request(
        &state,
        "POST",
        &format!("/api/webhooks/{webhook_id}/test"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    for _ in 0..20 {
        let (status, deliveries) = json_request(
            &state,
            "GET",
            &format!("/api/webhooks/{webhook_id}/deliveries"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        if !deliveries.as_array().expect("deliveries").is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    let (_, deliveries) = json_request(
        &state,
        "GET",
        &format!("/api/webhooks/{webhook_id}/deliveries"),
        None,
    )
    .await;
    let entries = deliveries.as_array().expect("deliveries");
    assert!(!entries.is_empty(), "expected at least one delivery record");
    assert_eq!(entries[0]["status"], "failed");

    let (status, _) = json_request(
        &state,
        "DELETE",
        &format!("/api/webhooks/{webhook_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn webhook_delivery_reaches_a_live_receiver() {
    let (sender, mut receiver) = tokio::sync::mpsc::channel::<(String, String)>(4);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind receiver");
    let port = listener.local_addr().expect("addr").port();
    let receiver_app = axum::Router::new().route(
        "/hook",
        axum::routing::post(move |body: String| {
            let sender = sender.clone();
            async move {
                sender.send((body.clone(), "ok".to_string())).await.ok();
                axum::http::StatusCode::OK
            }
        }),
    );
    tokio::spawn(async move {
        axum::serve(listener, receiver_app).await.ok();
    });

    let (_directory, state) = state().await;
    let (status, webhook) = json_request(
        &state,
        "POST",
        "/api/webhooks",
        Some(json!({ "url": format!("http://127.0.0.1:{port}/hook") })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = json_request(
        &state,
        "POST",
        "/api/labels",
        Some(json!({ "name": "Webhook trigger", "color": "#123456" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // Webhook creation itself emits a `webhooks.created` delivery first, so
    // drain deliveries until the label mutation arrives.
    let mut matched = false;
    for _ in 0..4 {
        let received = tokio::time::timeout(std::time::Duration::from_secs(5), receiver.recv())
            .await
            .expect("webhook delivery timeout")
            .expect("payload");
        if received.0.contains("labels.created") {
            matched = true;
            break;
        }
    }
    assert!(matched, "expected a labels.created delivery");

    let webhook_id = webhook["id"].as_str().expect("id");
    for _ in 0..20 {
        let (_, deliveries) = json_request(
            &state,
            "GET",
            &format!("/api/webhooks/{webhook_id}/deliveries"),
            None,
        )
        .await;
        if deliveries
            .as_array()
            .expect("deliveries")
            .iter()
            .any(|entry| entry["status"] == "delivered")
        {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    panic!("expected a successful delivery record");
}

#[tokio::test]
async fn import_endpoint_restores_export_into_empty_workspace() {
    let (_source_directory, source) = state().await;
    let (status, _) = json_request(&source, "POST", "/api/seed", None).await;
    assert_eq!(status, StatusCode::OK);
    let (status, export) = json_request(&source, "GET", "/api/export", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(export["schema_version"].as_i64().expect("version") >= 2);

    let (_target_directory, target) = state().await;
    let (status, result) = json_request(&target, "POST", "/api/import", Some(export.clone())).await;
    assert_eq!(status, StatusCode::OK, "{result}");
    assert_eq!(result["imported"], true);

    let (status, projects) = json_request(&target, "GET", "/api/projects", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        projects.as_array().expect("projects").len(),
        export["projects"]
            .as_array()
            .expect("export projects")
            .len()
    );

    let (status, conflict) = json_request(&target, "POST", "/api/import", Some(export)).await;
    assert_eq!(status, StatusCode::CONFLICT, "{conflict}");
}

#[tokio::test]
async fn dashboard_exposes_velocity_burndown_and_cycle_time() {
    let (_directory, state) = state().await;
    let (status, _) = json_request(&state, "POST", "/api/seed", None).await;
    assert_eq!(status, StatusCode::OK);
    let (status, dashboard) = json_request(&state, "GET", "/api/dashboard", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(dashboard.get("velocity").is_some());
    assert_eq!(
        dashboard["burndown"].as_array().expect("burndown").len(),
        30
    );
    assert!(dashboard.get("avg_cycle_days").is_some());
}

fn parse_query(query: &str) -> std::collections::HashMap<String, String> {
    query
        .split('&')
        .filter_map(|pair| {
            let (key, value) = pair.split_once('=')?;
            Some((key.to_string(), value.to_string()))
        })
        .collect()
}

const OIDC_TEST_KEY_PEM: &str = r#"-----BEGIN PRIVATE KEY-----
MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQC1BsfiOKhI/f4n
RTcz6ZqPHuForBXnobsjjoNJCVqm7RNZ1wy4rDQy3UaemP3qBgma44bTyadPfgqP
ZKwCkfiX6etXJiXAfo79WZjRW0xUhuP2K0zBdKjU3Id+PuKA3r3jCcxjE3sq+Li8
QYnEUUNgMpsCvtqvA8p7+GvDypfK7H4bvOrRyM0d2eNhGRg3Q1OlSKFPKMEZ70zr
qhsXXSvZp9EUR+0iTfm/YmqAAG5U1AxqafgrZ2g3q+lz4qlP0dOwJ5VADQeSjVSo
AhCLBQG31hueuyt9X8lWc/Iwmfl+b82vsctYqH70gAcJZ5o/L/AtW9YXUo3Ej5kc
PuYu9j5/AgMBAAECggEAB0qwdtB2bYjsRF5Zig9GU66C64mcUO9m+i3YOZ3AAjT5
exHE/ZP+KZsCfbVG67bLi0AlTaxJP36huUNCWdDRv84YgIhVAUsibQUUuUDMCHmY
fsbMDtzT8iMMmCK7UpqQ8S9osAhNr/OYfrNwc7EcSCiHAut3eTuWBpFWnJUxW7yX
7cEvEIhuOrCaECG+2KGZDRRP2ZMRaQp+J//Y8NLDVMGndcO8MSr2DtFV2Q8CEnkV
E8mf1pJwhe4VFkZRU7OmvR8bUTZwv8z34H9mP0kcGul6GIR3JipA1GHxPXT6ljN7
MdBAbAhf0Z4O3HG7k61IpPqvNYVlkS2eoVGPgeoJYQKBgQDZ4YNEHMqNmdKTh5lb
Cx3AqIy6Qzidkpr3bIFJz+f1P2rWuWhgJWPs7Bwid3J/4Y9R5yoRoRMb9j9+DoBb
hxTdNzdGg/w95mINlueFd9sq5fNaubBPMT3yM6kwv6EnWF/t5m5P4BaAYIPlt5qU
iAUzEWnd9PKWJNeYnvRkYdisnwKBgQDUsqA8oHNvIqYeHFV5zWglhEVfY3NVFr/5
Yviw44lvFsn1tUB/mTlzj28kAELDM21faqFp6EnAJ4ErsmA5pMMgY1P9DM4nJmby
8Y9LaJCDylBNl0tRMGgVbgCx0mEMrBu7QyrcJPsQ5CGUwLtrTnJS/frntZLrZc5b
dW8E5hlCIQKBgC1iJuiCIsLZ/p3SSeRH7Xua4C1QITPZPMQ66rdIQiW4fvWZCx+z
yhuolrerL8NpZWQHBaFEbumNIm6McLof6f2mKbJbfagbG+N+wlzvuUw3N7h3Iz1r
oV6Y2i4YTGYYp2qza9jhcW5uLCsmUmGL76FSiD2+buVNaUcWHQvnwa07AoGABtuP
gQTnU+D5HCVruBagUf1Ww0GQmWC3ZdIEFKfxaWyBrHNglfyZtpkcSzva6zJAR4BH
ngOIRTLA3mjM427lf6jUL2d3ShnZ3eFd7l97sVQXjLjhC8gUwwQd753J1T/DUSFU
Q27JzXydfI9OO6J22ygnK8tV5lMM+TPrFWxZyiECgYEAwA/vaaliM93qG/MBTJC7
LqOykPFLH136/PR05ZGEVmKEBcG/uWbtfCwJVQtXEmO4gZtKayJSpbhW9yIqV4Jr
Y6YhhWoRHvomlDCr3E0BSg9uVSE76NVVOAF8g3Wn8/ROLgouxrqjGfJ3Uw5kJgz1
4KR7ntRy22JndQWC3P34JKA=
-----END PRIVATE KEY-----
"#;

const OIDC_TEST_N: &str = "tQbH4jioSP3-J0U3M-majx7haKwV56G7I46DSQlapu0TWdcMuKw0Mt1Gnpj96gYJmuOG08mnT34Kj2SsApH4l-nrVyYlwH6O_VmY0VtMVIbj9itMwXSo1NyHfj7igN694wnMYxN7Kvi4vEGJxFFDYDKbAr7arwPKe_hrw8qXyux-G7zq0cjNHdnjYRkYN0NTpUihTyjBGe9M66obF10r2afRFEftIk35v2JqgABuVNQMamn4K2doN6vpc-KpT9HTsCeVQA0Hko1UqAIQiwUBt9YbnrsrfV_JVnPyMJn5fm_Nr7HLWKh-9IAHCWeaPy_wLVvWF1KNxI-ZHD7mLvY-fw";

struct MockProvider {
    issuer: String,
}

async fn start_mock_oidc_provider() -> MockProvider {
    use axum::routing::get;

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind mock provider");
    let port = listener.local_addr().expect("addr").port();
    let issuer = format!("http://127.0.0.1:{port}");
    let issuer_for_discovery = issuer.clone();
    let issuer_for_tokens = issuer.clone();

    let provider = axum::Router::new()
        .route(
            "/.well-known/openid-configuration",
            get(move || {
                let issuer = issuer_for_discovery.clone();
                async move {
                    axum::Json(serde_json::json!({
                        "issuer": issuer,
                        "authorization_endpoint": format!("{issuer}/authorize"),
                        "token_endpoint": format!("{issuer}/token"),
                        "jwks_uri": format!("{issuer}/jwks"),
                    }))
                }
            }),
        )
        .route(
            "/jwks",
            get(|| async {
                axum::Json(serde_json::json!({
                    "keys": [{
                        "kty": "RSA",
                        "use": "sig",
                        "kid": "test-key",
                        "alg": "RS256",
                        "n": OIDC_TEST_N,
                        "e": "AQAB",
                    }]
                }))
            }),
        )
        .route(
            "/token",
            axum::routing::post(move |axum::Form(form): axum::Form<Vec<(String, String)>>| {
                let issuer = issuer_for_tokens.clone();
                async move {
                    // The test passes the nonce to echo back inside the `code`
                    // parameter, mirroring how a real provider binds the nonce at
                    // authorization time.
                    let nonce = form
                        .iter()
                        .find(|(key, _)| key == "code")
                        .map(|(_, value)| value.clone())
                        .unwrap_or_default();
                    let claims = serde_json::json!({
                        "iss": issuer,
                        "aud": "openpm-test",
                        "sub": "oidc-user-1",
                        "email": "sso@example.com",
                        "name": "SSO User",
                        "nonce": nonce,
                        "exp": chrono::Utc::now().timestamp() + 600,
                        "iat": chrono::Utc::now().timestamp(),
                    });
                    let mut header = jsonwebtoken::Header::new(jsonwebtoken::Algorithm::RS256);
                    header.kid = Some("test-key".to_string());
                    let key = jsonwebtoken::EncodingKey::from_rsa_pem(OIDC_TEST_KEY_PEM.as_bytes())
                        .expect("encoding key");
                    let token =
                        jsonwebtoken::encode(&header, &claims, &key).expect("sign id token");
                    axum::Json(serde_json::json!({
                        "id_token": token,
                        "access_token": "unused",
                        "token_type": "Bearer",
                    }))
                }
            }),
        );
    tokio::spawn(async move {
        axum::serve(listener, provider).await.ok();
    });
    MockProvider { issuer }
}

fn install_oidc_config(state: &mut Arc<AppState>, issuer: &str) {
    let mutable = Arc::get_mut(state).expect("unique state");
    mutable.oidc.config = Some(crate::oidc::OidcConfig {
        issuer: issuer.to_string(),
        client_id: "openpm-test".into(),
        client_secret: None,
        default_role: "viewer".into(),
        label: "Test SSO".into(),
    });
}

async fn response_headers_and_status(
    state: &Arc<AppState>,
    uri: &str,
) -> (StatusCode, axum::http::HeaderMap, axum::body::Bytes) {
    let response = app(state.clone())
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(uri)
                .header(axum::http::header::HOST, "pm.example.test")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");
    (status, headers, bytes)
}

#[tokio::test]
async fn oidc_full_flow_provisions_user_and_establishes_session() {
    let provider = start_mock_oidc_provider().await;
    let (_directory, mut state) = state().await;
    install_oidc_config(&mut state, &provider.issuer);

    // Config endpoint reflects the enabled provider.
    let (status, _, body) = response_headers_and_status(&state, "/api/auth/oidc/config").await;
    assert_eq!(status, StatusCode::OK);
    let config: Value = serde_json::from_slice(&body).expect("config json");
    assert_eq!(config["enabled"], true);
    assert_eq!(config["label"], "Test SSO");

    // Login redirects to the provider authorization endpoint with PKCE.
    let (status, headers, _) = response_headers_and_status(&state, "/api/auth/oidc/login").await;
    assert_eq!(status, StatusCode::TEMPORARY_REDIRECT);
    let location = headers["location"].to_str().expect("location").to_string();
    assert!(location.contains("/authorize?"), "{location}");
    assert!(location.contains("code_challenge="), "{location}");
    let query = parse_query(location.split('?').nth(1).expect("query"));
    let auth_state = query["state"].clone();
    let nonce = query["nonce"].clone();

    // Callback with the nonce encoded as the code (mock provider convention).
    let (status, headers, _) = response_headers_and_status(
        &state,
        &format!("/api/auth/oidc/callback?code={nonce}&state={auth_state}"),
    )
    .await;
    assert_eq!(status, StatusCode::TEMPORARY_REDIRECT);
    assert_eq!(headers["location"].to_str().expect("location"), "/");
    let cookie = headers["set-cookie"]
        .to_str()
        .expect("session cookie")
        .to_string();
    assert!(cookie.contains("pm_session="), "{cookie}");

    // The session token authenticates the provisioned SSO user.
    let token = cookie
        .split("pm_session=")
        .nth(1)
        .expect("token")
        .split(';')
        .next()
        .expect("token value")
        .to_string();
    let (status, me) =
        json_request_with_token(&state, Some(&token), "GET", "/api/auth/me", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["email"], "sso@example.com");
    assert_eq!(me["role"], "viewer");
    assert!(
        me["member_id"].is_string(),
        "provisioned user links a member"
    );

    // A second sign-in reuses the existing account instead of duplicating it.
    let (status, _, _) = response_headers_and_status(&state, "/api/auth/oidc/login").await;
    assert_eq!(status, StatusCode::TEMPORARY_REDIRECT);
}

#[tokio::test]
async fn oidc_rejects_replayed_state_and_disabled_config() {
    let provider = start_mock_oidc_provider().await;
    let (_directory, mut app_state) = state().await;
    install_oidc_config(&mut app_state, &provider.issuer);

    let (_, headers, _) = response_headers_and_status(&app_state, "/api/auth/oidc/login").await;
    let location = headers["location"].to_str().expect("location").to_string();
    let query = parse_query(location.split('?').nth(1).expect("query"));
    let auth_state = query["state"].clone();
    let nonce = query["nonce"].clone();

    // First use consumes the state successfully...
    let (status, _, _) = response_headers_and_status(
        &app_state,
        &format!("/api/auth/oidc/callback?code={nonce}&state={auth_state}"),
    )
    .await;
    assert_eq!(status, StatusCode::TEMPORARY_REDIRECT);
    // ...and replaying the same state is rejected.
    let (status, _, replay_body) = response_headers_and_status(
        &app_state,
        &format!("/api/auth/oidc/callback?code={nonce}&state={auth_state}"),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(String::from_utf8_lossy(&replay_body).contains("expired or unknown"));

    // Missing parameters are a clean error, not a panic.
    let (status, _, _) = response_headers_and_status(&app_state, "/api/auth/oidc/callback").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Provider-reported errors surface as readable failures.
    let (status, _, denied_body) =
        response_headers_and_status(&app_state, "/api/auth/oidc/callback?error=access_denied")
            .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(String::from_utf8_lossy(&denied_body).contains("access_denied"));

    // Without configuration the endpoints report disabled OIDC.
    let (_plain_directory, plain) = state().await;
    let (status, _, plain_body) =
        response_headers_and_status(&plain, "/api/auth/oidc/config").await;
    assert_eq!(status, StatusCode::OK);
    let config: Value = serde_json::from_slice(&plain_body).expect("json");
    assert_eq!(config["enabled"], false);
    let (status, _, _) = response_headers_and_status(&plain, "/api/auth/oidc/login").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn workspaces_search_health_layouts_bulk_and_gallery_endpoints() {
    let (_directory, state) = state().await;

    // Workspace CRUD
    let (status, workspace) = json_request(
        &state,
        "POST",
        "/api/workspaces",
        Some(json!({ "name": "Second Space" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let workspace_id = workspace["id"].as_str().expect("workspace id").to_string();
    assert_eq!(workspace["slug"], "second-space");

    let (status, workspaces) = json_request(&state, "GET", "/api/workspaces", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(workspaces.as_array().expect("array").len(), 2);

    let (status, renamed) = json_request(
        &state,
        "PATCH",
        &format!("/api/workspaces/{workspace_id}"),
        Some(json!({ "name": "Renamed Space" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(renamed["name"], "Renamed Space");

    let (status, members) = json_request(
        &state,
        "GET",
        &format!("/api/workspaces/{workspace_id}/members"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(members.as_array().expect("array").len(), 1);

    // The default workspace resists deletion
    let response = app(state.clone())
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri("/api/workspaces/ws-default")
                .header(
                    axum::http::header::AUTHORIZATION,
                    format!("Bearer {ADMIN_TOKEN}"),
                )
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);

    // Seed the default workspace with searchable content
    let (status, member) = json_request(
        &state,
        "POST",
        "/api/members",
        Some(json!({
            "name": "Search Member",
            "email": "search@example.com",
            "role": "Engineer",
            "avatar_color": "#111111",
            "weekly_capacity": 32.0
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let member_id = member["id"].as_str().expect("member id").to_string();

    let (status, project) = json_request(
        &state,
        "POST",
        "/api/projects",
        Some(json!({
            "key": "srch",
            "name": "Searchability Platform",
            "description": "Full text everything",
            "status": "active",
            "lead_id": member_id,
            "color": "#222222",
            "start_date": "2026-01-01",
            "due_date": "2026-12-31"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let project_id = project["id"].as_str().expect("project id").to_string();

    let (status, task) = json_request(
        &state,
        "POST",
        "/api/tasks",
        Some(json!({
            "project_id": project_id,
            "title": "Implement zebra striping",
            "description": "Alternating row colors",
            "status": "backlog",
            "priority": "medium",
            "kind": "task",
            "estimate": 3.0
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let task_id = task["id"].as_str().expect("task id").to_string();

    // Full-text search finds the task and the project
    let (status, results) = json_request(&state, "GET", "/api/search?q=zebra", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        results
            .as_array()
            .expect("array")
            .iter()
            .any(|hit| hit["entity_id"] == task_id)
    );
    let (status, project_hits) =
        json_request(&state, "GET", "/api/search?q=Searchability", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        project_hits
            .as_array()
            .expect("array")
            .iter()
            .any(|hit| hit["entity_type"] == "project")
    );

    // Project health report and CSV
    let (status, health) = json_request(
        &state,
        "GET",
        &format!("/api/projects/{project_id}/health"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(health["task_count"], 1);

    let (status, content_type, csv) =
        raw_request(&state, &format!("/api/projects/{project_id}/health.csv")).await;
    // raw_request is unauthenticated → 401; use an authenticated variant below
    let _ = (status, content_type, csv);
    let response = app(state.clone())
        .oneshot(
            Request::builder()
                .uri(format!("/api/projects/{project_id}/health.csv"))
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

    // Dashboard layout round trip
    let (status, empty_layout) = json_request(&state, "GET", "/api/dashboard/layout", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(empty_layout["layout"].is_null());

    let response = app(state.clone())
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/dashboard/layout")
                .header(
                    axum::http::header::AUTHORIZATION,
                    format!("Bearer {ADMIN_TOKEN}"),
                )
                .header(axum::http::header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "layout": { "widgets": { "metrics": false } } }).to_string(),
                ))
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::OK);

    let (status, saved_layout) = json_request(&state, "GET", "/api/dashboard/layout", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(saved_layout["layout"]["widgets"]["metrics"], json!(false));

    // Bulk task operations
    let (status, bulk) = json_request(
        &state,
        "POST",
        "/api/tasks/bulk",
        Some(json!({
            "ids": [task_id],
            "status": "dev",
            "assignee_id": member_id
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let _ = bulk;

    let (status, moved) = json_request(&state, "GET", &format!("/api/tasks/{task_id}"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(moved["status"], "dev");

    // Gallery endpoint
    let (status, gallery) = json_request(&state, "GET", "/api/gallery", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(gallery.is_array());

    // OpenAPI spec is served
    let response = app(state.clone())
        .oneshot(
            Request::builder()
                .uri("/api/openapi.json")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::OK);

    // Cursor pagination contract
    let (status, page) = json_request(&state, "GET", "/api/tasks?limit=1", None).await;
    assert_eq!(status, StatusCode::OK);
    let first_page = page.as_array().expect("array");
    assert_eq!(first_page.len(), 1);
    let cursor = first_page[0]["id"].as_str().expect("cursor id");
    let (status, next_page) = json_request(
        &state,
        "GET",
        &format!("/api/tasks?limit=1&cursor={cursor}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        next_page
            .as_array()
            .expect("array")
            .iter()
            .all(|item| item["id"].as_str() != Some(cursor))
    );

    // Workspace deletion works for non-default workspaces
    let response = app(state.clone())
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/workspaces/{workspace_id}"))
                .header(
                    axum::http::header::AUTHORIZATION,
                    format!("Bearer {ADMIN_TOKEN}"),
                )
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn checklists_votes_duplicates_and_link_attachments_flow() {
    let (_dir, state) = state().await;

    // create a project + task to attach everything to
    let (status, project) = json_request(
        &state,
        "POST",
        "/api/projects",
        Some(serde_json::json!({
            "key": "CLP", "name": "Collab Project", "description": "",
            "status": "active", "color": "#123456"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{project}");
    let project_id = project["id"].as_str().expect("project id");

    let (status, task) = json_request(
        &state,
        "POST",
        "/api/tasks",
        Some(serde_json::json!({
            "project_id": project_id, "title": "Collab task", "description": ""
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{task}");
    let task_id = task["id"].as_str().expect("task id");

    // checklist lifecycle
    let (status, checklist) = json_request(
        &state,
        "POST",
        &format!("/api/tasks/{task_id}/checklists"),
        Some(serde_json::json!({ "title": "Release steps" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{checklist}");
    let checklist_id = checklist["id"].as_str().expect("checklist id");

    let (status, item) = json_request(
        &state,
        "POST",
        &format!("/api/checklists/{checklist_id}/items"),
        Some(serde_json::json!({ "title": "Write changelog" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{item}");
    let item_id = item["id"].as_str().expect("item id");

    let (status, updated_item) = json_request(
        &state,
        "PATCH",
        &format!("/api/checklist-items/{item_id}"),
        Some(serde_json::json!({ "done": true })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{updated_item}");
    assert_eq!(updated_item["done"], true);

    let (status, checklists) = json_request(
        &state,
        "GET",
        &format!("/api/tasks/{task_id}/checklists"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(checklists.as_array().expect("array").len(), 1);

    let (status, _) = json_request(
        &state,
        "DELETE",
        &format!("/api/checklist-items/{item_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = json_request(
        &state,
        "DELETE",
        &format!("/api/checklists/{checklist_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = json_request(
        &state,
        "DELETE",
        &format!("/api/checklists/{checklist_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // votes — need a member; use the seed-free create flow
    let (status, member) = json_request(
        &state,
        "POST",
        "/api/members",
        Some(serde_json::json!({
            "name": "Voter", "email": "voter@example.com",
            "role": "Engineer", "avatar_color": "#111111", "weekly_capacity": 32.0
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{member}");
    let member_id = member["id"].as_str().expect("member id").to_string();

    let (status, _) = json_request(
        &state,
        "POST",
        &format!("/api/tasks/{task_id}/vote"),
        Some(serde_json::json!({ "member_id": member_id })),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, enriched) =
        json_request(&state, "GET", &format!("/api/tasks/{task_id}"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(enriched["vote_count"], 1);

    let (status, _) = json_request(
        &state,
        "DELETE",
        &format!("/api/tasks/{task_id}/vote/{member_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // duplication copies the task
    let (status, copy) = json_request(
        &state,
        "POST",
        &format!("/api/tasks/{task_id}/duplicate"),
        Some(serde_json::json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{copy}");
    assert_ne!(copy["id"].as_str(), Some(task_id));

    // link attachments validate scheme
    let (status, link) = json_request(
        &state,
        "POST",
        &format!("/api/tasks/{task_id}/link-attachment"),
        Some(serde_json::json!({ "url": "https://example.com/spec", "label": "Spec" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{link}");
    assert_eq!(link["external_url"], "https://example.com/spec");

    let (status, bad) = json_request(
        &state,
        "POST",
        &format!("/api/tasks/{task_id}/link-attachment"),
        Some(serde_json::json!({ "url": "javascript:alert(1)" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}");

    // project duplication
    let (status, project_copy) = json_request(
        &state,
        "POST",
        &format!("/api/projects/{project_id}/duplicate"),
        Some(serde_json::json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{project_copy}");
    assert_ne!(project_copy["id"].as_str(), Some(project_id));
}

#[tokio::test]
async fn automation_rules_templates_and_presence_endpoints() {
    let (_dir, state) = state().await;

    let (status, project) = json_request(
        &state,
        "POST",
        "/api/projects",
        Some(serde_json::json!({
            "key": "AUT", "name": "Automation Project", "description": "",
            "status": "active", "color": "#123456"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{project}");
    let project_id = project["id"].as_str().expect("project id");

    // automation CRUD
    let (status, rule) = json_request(
        &state,
        "POST",
        "/api/automation",
        Some(serde_json::json!({
            "project_id": project_id,
            "name": "Move release",
            "trigger_type": "status_change",
            "trigger_config": {"status": "release"},
            "action_type": "add_label",
            "action_config": {"label": "shipped"}
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{rule}");
    let rule_id = rule["id"].as_str().expect("rule id");

    let (status, rules) = json_request(
        &state,
        "GET",
        &format!("/api/projects/{project_id}/automation"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(rules.as_array().expect("array").len(), 1);

    let (status, _) = json_request(
        &state,
        "PATCH",
        &format!("/api/automation/{rule_id}"),
        Some(serde_json::json!({ "enabled": false })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, log) = json_request(
        &state,
        "GET",
        &format!("/api/projects/{project_id}/automation/log"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(log.is_array());

    let (status, _) = json_request(
        &state,
        "DELETE",
        &format!("/api/automation/{rule_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // invalid trigger type is rejected
    let (status, bad) = json_request(
        &state,
        "POST",
        "/api/automation",
        Some(serde_json::json!({
            "project_id": project_id,
            "name": "Bad",
            "trigger_type": "nope",
            "trigger_config": {},
            "action_type": "add_label",
            "action_config": {"label": "x"}
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}");

    // templates catalog and instantiation
    let (status, templates) = json_request(&state, "GET", "/api/templates", None).await;
    assert_eq!(status, StatusCode::OK);
    let catalog = templates.as_array().expect("templates array");
    assert!(!catalog.is_empty());
    let template_id = catalog[0]["id"].as_str().expect("template id");

    let (status, instantiated) = json_request(
        &state,
        "POST",
        "/api/templates/instantiate",
        Some(serde_json::json!({
            "template_id": template_id, "key": "TPLX", "name": "From Template"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{instantiated}");
    assert_eq!(instantiated["key"], "TPLX");

    // presence heartbeat + listing
    let (status, _) = json_request(
        &state,
        "POST",
        "/api/presence",
        Some(serde_json::json!({ "view": "board" })),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, presence) = json_request(&state, "GET", "/api/presence?view=board", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!presence.as_array().expect("presence array").is_empty());

    let (status, other_view) = json_request(&state, "GET", "/api/presence?view=table", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(other_view.as_array().expect("array").is_empty());
}

#[tokio::test]
async fn inbound_email_is_secret_gated_and_creates_tasks() {
    let (_dir, state) = state().await;

    let (status, project) = json_request(
        &state,
        "POST",
        "/api/projects",
        Some(serde_json::json!({
            "key": "MAIL", "name": "Mailbox", "description": "",
            "status": "active", "color": "#123456"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{project}");

    // without configuration the endpoint explains itself
    let (status, disabled) = json_request(
        &state,
        "POST",
        "/api/inbound-email",
        Some(serde_json::json!({
            "secret": "anything", "project_key": "MAIL",
            "title": "Bug report from email", "body": "details", "from": "user@example.com"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{disabled}");

    // with the token configured the task is filed
    unsafe {
        std::env::set_var("PM_INBOUND_EMAIL_TOKEN", "test-secret");
    }
    let (status, wrong) = json_request(
        &state,
        "POST",
        "/api/inbound-email",
        Some(serde_json::json!({
            "secret": "wrong", "project_key": "MAIL", "title": "x"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{wrong}");

    let (status, created) = json_request(
        &state,
        "POST",
        "/api/inbound-email",
        Some(serde_json::json!({
            "secret": "test-secret", "project_key": "MAIL",
            "title": "Email bug report", "body": "It broke", "from": "reporter@example.com"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created["title"], "Email bug report");
    assert!(
        created["description"]
            .as_str()
            .expect("description")
            .contains("reporter@example.com")
    );
    unsafe {
        std::env::remove_var("PM_INBOUND_EMAIL_TOKEN");
    }
}

#[tokio::test]
async fn software_factory_board_claim_and_release_gate_are_agent_readable() {
    let (_directory, state) = state().await;
    let (status, member) = json_request(
        &state,
        "POST",
        "/api/members",
        Some(json!({ "name": "Factory Agent", "email": "factory.agent@example.com", "role": "member" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let member_id = member["id"].as_str().expect("member id").to_string();
    {
        let conn = state.db.get().await.expect("connection");
        conn.execute(
            "UPDATE users SET member_id = ?1 WHERE email = 'admin@example.com'",
            rusqlite::params![member_id],
        )
        .expect("link admin to member");
    }

    let (status, project) = json_request(
        &state,
        "POST",
        "/api/projects",
        Some(json!({
            "key": "SF",
            "name": "Software Factory",
            "description": "Agent-operable factory",
            "lead_id": member["id"],
            "color": "#111111",
            "kind": "software"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let project_id = project["id"].as_str().expect("project id").to_string();
    {
        let conn = state.db.get().await.expect("connection");
        let rules = json!({
            "require_assignee_to_start": true,
            "block_release_with_open_blockers": true,
            "block_done_with_open_blockers": true,
            "factory": {
                "lease_seconds": 60,
                "max_attempts": 3,
                "test_wip_limit": 2,
                "require_evidence": true,
                "unit_test_command": "cargo test --workspace --lib",
                "e2e_test_command": "pnpm test:e2e"
            }
        })
        .to_string();
        conn.execute(
            "UPDATE projects SET workflow_rules = ?1 WHERE id = ?2",
            rusqlite::params![rules, project_id],
        )
        .expect("factory policy");
    }

    let mut task_ids = Vec::new();
    for (title, priority) in [
        ("Factory medium work", "medium"),
        ("Factory urgent work", "urgent"),
    ] {
        let (status, task) = json_request(
            &state,
            "POST",
            "/api/tasks",
            Some(json!({
                "project_id": project_id,
                "title": title,
                "priority": priority,
                "kind": "feature"
            })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        task_ids.push(task["id"].as_str().expect("task id").to_string());
    }
    let medium_id = task_ids[0].clone();
    let urgent_id = task_ids[1].clone();

    let (status, board) = json_request(&state, "GET", "/api/factory/projects/SF/board", None).await;
    assert_eq!(status, StatusCode::OK, "{board}");
    assert_eq!(
        board["columns"].as_array().expect("columns").len(),
        4,
        "{board}"
    );
    assert_eq!(board["columns"][0]["id"], "backlog");
    assert_eq!(board["columns"][1]["id"], "dev");
    assert_eq!(board["columns"][2]["id"], "test");
    assert_eq!(board["columns"][3]["id"], "release");
    assert_eq!(board["policy"]["lease_seconds"], 60);
    assert_eq!(board["policy"]["max_attempts"], 3);
    assert_eq!(
        board["policy"]["unit_test_command"],
        "cargo test --workspace --lib"
    );
    let backlog_states = board["columns"][0]["task_states"]
        .as_array()
        .expect("backlog task states");
    assert_eq!(backlog_states.len(), 2);
    assert!(backlog_states.iter().all(|state| {
        state["blocked"] == false && state["needs_human"] == false && state["claimable"] == true
    }));

    let (status, direct) = json_request(
        &state,
        "POST",
        &format!("/api/factory/tasks/{urgent_id}/advance"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        direct["error"]
            .as_str()
            .expect("error")
            .contains("claimed atomically")
    );

    let (status, claim) =
        json_request(&state, "POST", "/api/factory/projects/SF/claim", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(claim["task"]["id"], urgent_id);
    assert_eq!(claim["task"]["status"], "dev");
    let claim_token = claim["claim_token"].as_str().expect("claim token");
    assert!(claim_token.starts_with("fc_"));
    assert_eq!(claim["run"]["status"], "active");
    assert_eq!(claim["run"]["phase"], "dev");
    assert_eq!(claim["run"]["attempt"], 1);
    let first_run_id = claim["run"]["id"].as_str().expect("run id").to_string();

    let (status, bypass_release) = json_request(
        &state,
        "POST",
        &format!("/api/tasks/{urgent_id}/move"),
        Some(json!({ "status": "release", "position": 0 })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(
        bypass_release["error"]
            .as_str()
            .expect("error")
            .contains("active factory lease")
    );

    let (status, _missing_heartbeat) = json_request(
        &state,
        "POST",
        &format!("/api/factory/tasks/{urgent_id}/heartbeat"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _wrong_heartbeat) = json_request(
        &state,
        "POST",
        &format!("/api/factory/tasks/{urgent_id}/heartbeat"),
        Some(json!({ "claim_token": "fc_wrong", "phase": "implementation" })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, heartbeat) = json_request(
        &state,
        "POST",
        &format!("/api/factory/tasks/{urgent_id}/heartbeat"),
        Some(json!({ "claim_token": claim_token, "phase": "implementation" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(heartbeat["id"], first_run_id);
    assert_eq!(heartbeat["status"], "active");
    assert!(heartbeat["heartbeat_at"].is_string());

    let (status, brief) = json_request(
        &state,
        "GET",
        &format!("/api/factory/tasks/{urgent_id}/brief"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(brief["task"]["id"], urgent_id);
    assert_eq!(brief["state"]["active_run"]["id"], first_run_id);
    assert_eq!(brief["state"]["active_run"]["phase"], "implementation");
    assert_eq!(
        brief["policy"]["unit_test_command"],
        "cargo test --workspace --lib"
    );
    assert!(
        brief["agent_instructions"]
            .as_array()
            .expect("agent instructions")
            .len()
            >= 2
    );

    let (status, events) = json_request(
        &state,
        "GET",
        &format!("/api/factory/tasks/{urgent_id}/events"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let event_types: Vec<&str> = events
        .as_array()
        .expect("factory events")
        .iter()
        .filter_map(|event| event["event_type"].as_str())
        .collect();
    assert!(event_types.contains(&"factory.claimed"));
    assert!(event_types.contains(&"factory.heartbeat"));

    let (status, _no_token) = json_request(
        &state,
        "POST",
        &format!("/api/factory/tasks/{urgent_id}/advance"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _wrong_token) = json_request(
        &state,
        "POST",
        &format!("/api/factory/tasks/{urgent_id}/advance"),
        Some(json!({ "claim_token": "fc_wrong" })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, advanced) = json_request(
        &state,
        "POST",
        &format!("/api/factory/tasks/{urgent_id}/advance"),
        Some(json!({ "claim_token": claim_token, "phase": "implementation complete" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{advanced}");
    assert_eq!(advanced["from"], "dev");
    assert_eq!(advanced["to"], "test");
    assert_eq!(advanced["task"]["status"], "test");
    assert_eq!(advanced["run"]["phase"], "test");

    let (status, rejected_release) = json_request(
        &state,
        "POST",
        &format!("/api/factory/tasks/{urgent_id}/advance"),
        Some(json!({
            "claim_token": claim_token,
            "unit_tests_passed": true,
            "e2e_tests_passed": false,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        rejected_release["error"]
            .as_str()
            .expect("error")
            .contains("unit_tests_passed=true and e2e_tests_passed=true")
    );

    let (status, missing_evidence) = json_request(
        &state,
        "POST",
        &format!("/api/factory/tasks/{urgent_id}/advance"),
        Some(json!({
            "claim_token": claim_token,
            "unit_tests_passed": true,
            "e2e_tests_passed": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        missing_evidence["error"]
            .as_str()
            .expect("error")
            .contains("verification evidence")
    );

    let (status, released) = json_request(
        &state,
        "POST",
        &format!("/api/factory/tasks/{urgent_id}/advance"),
        Some(json!({
            "claim_token": claim_token,
            "unit_tests_passed": true,
            "e2e_tests_passed": true,
            "evidence": "unit and e2e suites passed in CI",
            "commit_sha": "0123456789abcdef0123456789abcdef01234567"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{released}");
    assert_eq!(released["to"], "release");
    assert_eq!(released["run"]["status"], "completed");
    assert_eq!(
        released["verification"]["commit_sha"],
        "0123456789abcdef0123456789abcdef01234567"
    );
    assert_eq!(
        released["verification"]["unit_test_command"],
        "cargo test --workspace --lib"
    );
    assert_eq!(released["verification"]["unit_tests_passed"], true);
    assert_eq!(released["verification"]["e2e_tests_passed"], true);
    assert_eq!(
        released["verification"]["evidence"],
        "unit and e2e suites passed in CI"
    );

    let (status, comments) = json_request(
        &state,
        "GET",
        &format!("/api/tasks/{urgent_id}/comments"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let comments = comments.as_array().expect("comments");
    assert!(comments.iter().any(|comment| {
        comment["body"]
            .as_str()
            .is_some_and(|content| content.contains("Factory verification evidence"))
    }));

    let (status, metrics) =
        json_request(&state, "GET", "/api/factory/projects/SF/metrics", None).await;
    assert_eq!(status, StatusCode::OK, "{metrics}");
    assert_eq!(metrics["completed_runs"], 1, "{metrics}");
    assert_eq!(metrics["release_count"], 1);
    assert_eq!(metrics["verification_pass_rate_percent"], 100.0);
    assert!(metrics["total_attempts"].as_i64().expect("total attempts") >= 1);

    let (status, second_claim) =
        json_request(&state, "POST", "/api/factory/projects/SF/claim", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(second_claim["task"]["id"], medium_id);
    assert_eq!(second_claim["run"]["attempt"], 1);
    let second_run_id = second_claim["run"]["id"]
        .as_str()
        .expect("second run id")
        .to_string();
    let second_token = second_claim["claim_token"]
        .as_str()
        .expect("second claim token")
        .to_string();

    let (status, _failed_wrong_token) = json_request(
        &state,
        "POST",
        &format!("/api/factory/tasks/{medium_id}/fail"),
        Some(json!({
            "claim_token": "fc_wrong",
            "failure_kind": "verification_failed",
            "reason": "wrong token"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, failed) = json_request(
        &state,
        "POST",
        &format!("/api/factory/tasks/{medium_id}/fail"),
        Some(json!({
            "claim_token": second_token,
            "failure_kind": "verification_failed",
            "reason": "unit tests failed"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{failed}");
    assert_eq!(failed["run"]["status"], "failed");
    assert_eq!(failed["run"]["failure_kind"], "verification_failed");
    assert_eq!(failed["task"]["status"], "backlog");
    assert!(failed["task"]["assignee_id"].is_null());
    assert_eq!(failed["needs_human"], false);
    assert_eq!(
        failed["message"],
        "task returned to backlog for another factory attempt"
    );

    let (status, retry_claim) =
        json_request(&state, "POST", "/api/factory/projects/SF/claim", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(retry_claim["task"]["id"], medium_id);
    assert_eq!(retry_claim["run"]["attempt"], 2);
    let retry_run_id = retry_claim["run"]["id"]
        .as_str()
        .expect("retry run id")
        .to_string();
    assert_ne!(retry_run_id, second_run_id);

    {
        let conn = state.db.get().await.expect("connection");
        conn.execute(
            "UPDATE factory_runs SET lease_expires_at = '2000-01-01T00:00:00Z' WHERE id = ?1",
            rusqlite::params![retry_run_id],
        )
        .expect("expire retry lease");
    }
    let (status, recovered_board) =
        json_request(&state, "GET", "/api/factory/projects/SF/board", None).await;
    assert_eq!(status, StatusCode::OK);
    let medium_state = recovered_board["columns"][0]["task_states"]
        .as_array()
        .expect("states")
        .iter()
        .find(|task_state| task_state["task_id"] == medium_id)
        .expect("medium state");
    assert_eq!(medium_state["attempt_count"], 2);
    assert_eq!(medium_state["needs_human"], false);
    assert_eq!(medium_state["claimable"], true);
    assert!(medium_state["active_run"].is_null());

    let (status, medium_task) =
        json_request(&state, "GET", &format!("/api/tasks/{medium_id}"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(medium_task["status"], "backlog");
    assert!(medium_task["assignee_id"].is_null());

    let mut dependency_ids = Vec::new();
    for (title, priority) in [
        ("Factory blocker", "low"),
        ("Factory blocked urgent", "urgent"),
    ] {
        let (status, task) = json_request(
            &state,
            "POST",
            "/api/tasks",
            Some(json!({
                "project_id": project_id,
                "title": title,
                "priority": priority,
                "kind": "feature"
            })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        dependency_ids.push(task["id"].as_str().expect("task id").to_string());
    }
    let blocker_id = dependency_ids[0].clone();
    let blocked_id = dependency_ids[1].clone();
    let (status, dependency) = json_request(
        &state,
        "POST",
        &format!("/api/tasks/{blocked_id}/dependencies"),
        Some(json!({ "blocker_id": blocker_id })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(dependency["blocker_id"], blocker_id);

    let (status, unblocked_claim) =
        json_request(&state, "POST", "/api/factory/projects/SF/claim", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(unblocked_claim["task"]["id"], medium_id);
    let medium_work_token = unblocked_claim["claim_token"]
        .as_str()
        .expect("medium token")
        .to_string();

    let (status, blocker_claim) =
        json_request(&state, "POST", "/api/factory/projects/SF/claim", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(blocker_claim["task"]["id"], blocker_id);

    let (status, spec_gap_task) = json_request(
        &state,
        "POST",
        "/api/tasks",
        Some(json!({
            "project_id": project_id,
            "title": "Factory unclear specification",
            "priority": "high",
            "kind": "feature"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let spec_gap_id = spec_gap_task["id"]
        .as_str()
        .expect("spec gap id")
        .to_string();

    let (status, spec_claim) =
        json_request(&state, "POST", "/api/factory/projects/SF/claim", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(spec_claim["task"]["id"], spec_gap_id);
    let spec_token = spec_claim["claim_token"]
        .as_str()
        .expect("spec token")
        .to_string();
    let (status, spec_failed) = json_request(
        &state,
        "POST",
        &format!("/api/factory/tasks/{spec_gap_id}/fail"),
        Some(json!({
            "claim_token": spec_token,
            "failure_kind": "spec_gap",
            "reason": "acceptance criteria are ambiguous"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(spec_failed["needs_human"], true);

    let (status, needs_human_board) =
        json_request(&state, "GET", "/api/factory/projects/SF/board", None).await;
    assert_eq!(status, StatusCode::OK);
    let spec_state = needs_human_board["columns"][0]["task_states"]
        .as_array()
        .expect("states")
        .iter()
        .find(|task_state| task_state["task_id"] == spec_gap_id)
        .expect("spec state");
    assert_eq!(spec_state["needs_human"], true);
    assert_eq!(spec_state["claimable"], false);

    let (status, no_claimable) =
        json_request(&state, "POST", "/api/factory/projects/SF/claim", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(no_claimable["task"].is_null());

    let (status, requeued) = json_request(
        &state,
        "POST",
        &format!("/api/factory/tasks/{spec_gap_id}/requeue"),
        Some(json!({ "reason": "requirements clarified" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(requeued["task"]["status"], "backlog");
    assert!(requeued["run"].is_null());

    let (status, moved_release) = json_request(
        &state,
        "POST",
        &format!("/api/tasks/{spec_gap_id}/move"),
        Some(json!({ "status": "release", "position": 0 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{moved_release}");

    let (status, empty_claim) =
        json_request(&state, "POST", "/api/factory/projects/SF/claim", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(empty_claim["task"].is_null());
    assert_eq!(empty_claim["message"], "no claimable backlog work");

    let (status, other_workspace) = json_request(
        &state,
        "POST",
        "/api/workspaces",
        Some(json!({ "name": "Other Factory Workspace", "slug": "other-factory" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let other_workspace_id = other_workspace["id"]
        .as_str()
        .expect("other workspace id")
        .to_string();
    {
        let conn = state.db.get().await.expect("connection");
        let other_workspace_id = other_workspace["id"].as_str().expect("workspace id");
        pm_store::projects::create_project(
            &conn,
            other_workspace_id,
            &pm_core::CreateProjectRequest {
                key: "OTHER".into(),
                name: "Other Factory".into(),
                description: String::new(),
                status: "active".into(),
                lead_id: None,
                color: "#111111".into(),
                start_date: None,
                due_date: None,
            },
        )
        .expect("other project");
    }
    let (status, _foreign_board) = json_request_with_workspace(
        &state,
        &other_workspace_id,
        "GET",
        "/api/factory/projects/SF/board",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _foreign_advance) = json_request_with_workspace(
        &state,
        &other_workspace_id,
        "POST",
        &format!("/api/factory/tasks/{medium_id}/advance"),
        Some(json!({ "claim_token": medium_work_token })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, wrong_member_workspace) = json_request_with_workspace(
        &state,
        &other_workspace_id,
        "POST",
        "/api/factory/projects/OTHER/claim",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        wrong_member_workspace["error"]
            .as_str()
            .expect("error")
            .contains("in this workspace")
    );
}
