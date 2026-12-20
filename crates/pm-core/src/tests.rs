use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde_json::json;

use crate::{
    ActivityQuery, AppError, CreateCommentRequest, CreateLabelRequest, CreateMemberRequest,
    CreateMilestoneRequest, CreateProjectRequest, CreateSavedViewRequest, CreateSprintRequest,
    CreateTaskRequest, CreateUserRequest, CreateWebhookRequest, MoveTaskRequest, TaskListQuery,
    UpdateLabelRequest, UpdateMemberRequest, UpdateProjectRequest, UpdateSprintRequest,
    UpdateTaskRequest, UpdateWebhookRequest,
};

#[test]
fn app_error_display_and_response_statuses_are_stable() {
    let cases = [
        (AppError::BadRequest("bad".into()), StatusCode::BAD_REQUEST),
        (AppError::NotFound("missing".into()), StatusCode::NOT_FOUND),
        (AppError::Conflict("duplicate".into()), StatusCode::CONFLICT),
        (
            AppError::Unauthorized("unauthorized".into()),
            StatusCode::UNAUTHORIZED,
        ),
        (
            AppError::Forbidden("forbidden".into()),
            StatusCode::FORBIDDEN,
        ),
        (
            AppError::Internal("broken".into()),
            StatusCode::INTERNAL_SERVER_ERROR,
        ),
        (
            AppError::TooManyRequests("slow down".into()),
            StatusCode::TOO_MANY_REQUESTS,
        ),
    ];

    for (error, status) in cases {
        assert!(!error.to_string().is_empty());
        assert_eq!(error.into_response().status(), status);
    }
}

#[test]
fn create_requests_apply_documented_defaults() {
    let member: CreateMemberRequest = serde_json::from_value(json!({ "name": "Ada" })).unwrap();
    assert_eq!(member.avatar_color, "#2563eb");
    assert_eq!(member.weekly_capacity, 0.0);
    assert!(member.email.is_empty());
    assert!(member.role.is_empty());

    let project: CreateProjectRequest =
        serde_json::from_value(json!({ "key": "core", "name": "Core" })).unwrap();
    assert_eq!(project.status, "active");
    assert_eq!(project.color, "#2563eb");
    assert!(project.description.is_empty());
    assert!(project.lead_id.is_none());

    let sprint: CreateSprintRequest =
        serde_json::from_value(json!({ "project_id": "p1", "name": "Sprint 1" })).unwrap();
    assert_eq!(sprint.status, "planned");
    assert!(sprint.goal.is_empty());

    let label: CreateLabelRequest = serde_json::from_value(json!({ "name": "ux" })).unwrap();
    assert_eq!(label.color, "#2563eb");

    let task: CreateTaskRequest =
        serde_json::from_value(json!({ "project_id": "p1", "title": "Ship" })).unwrap();
    assert_eq!(task.status, "backlog");
    assert_eq!(task.priority, "medium");
    assert_eq!(task.kind, "task");
    assert_eq!(task.estimate, 0.0);
    assert!(task.labels.is_empty());

    let movement: MoveTaskRequest =
        serde_json::from_value(json!({ "status": "in_progress" })).unwrap();
    assert_eq!(movement.position, 0);

    let comment: CreateCommentRequest =
        serde_json::from_value(json!({ "body": "Looks good" })).unwrap();
    assert!(comment.author_id.is_none());
}

#[test]
fn update_and_query_requests_deserialize_optional_fields() {
    let update_member: UpdateMemberRequest = serde_json::from_value(json!({
        "name": "Ada Lovelace",
        "weekly_capacity": 32.0
    }))
    .unwrap();
    assert_eq!(update_member.name.as_deref(), Some("Ada Lovelace"));
    assert_eq!(update_member.weekly_capacity, Some(32.0));
    assert!(update_member.email.is_none());

    let update_project: UpdateProjectRequest = serde_json::from_value(json!({
        "lead_id": null,
        "start_date": "2026-01-01",
        "status": "paused"
    }))
    .unwrap();
    assert!(update_project.lead_id.is_none());
    assert_eq!(update_project.start_date, Some(Some("2026-01-01".into())));
    assert_eq!(update_project.status.as_deref(), Some("paused"));

    let update_sprint: UpdateSprintRequest = serde_json::from_value(json!({
        "end_date": null,
        "status": "active"
    }))
    .unwrap();
    assert!(update_sprint.end_date.is_none());
    assert_eq!(update_sprint.status.as_deref(), Some("active"));

    let update_label: UpdateLabelRequest =
        serde_json::from_value(json!({ "color": "#ffffff" })).unwrap();
    assert_eq!(update_label.color.as_deref(), Some("#ffffff"));

    let update_task: UpdateTaskRequest = serde_json::from_value(json!({
        "sprint_id": null,
        "assignee_id": "m1",
        "position": 4,
        "labels": ["l1", "l2"]
    }))
    .unwrap();
    assert!(update_task.sprint_id.is_none());
    assert_eq!(update_task.assignee_id, Some(Some("m1".into())));
    assert_eq!(update_task.position, Some(4));
    assert_eq!(update_task.labels.as_ref().map(Vec::len), Some(2));

    let task_query: TaskListQuery = serde_json::from_value(json!({
        "project_id": "p1",
        "status": "todo",
        "assignee_id": "m1",
        "sprint_id": "s1",
        "search": "api"
    }))
    .unwrap();
    assert_eq!(task_query.project_id.as_deref(), Some("p1"));
    assert_eq!(task_query.search.as_deref(), Some("api"));

    let activity_query: ActivityQuery =
        serde_json::from_value(json!({ "project_id": "p1", "limit": 20 })).unwrap();
    assert_eq!(activity_query.project_id.as_deref(), Some("p1"));
    assert_eq!(activity_query.limit, Some(20));
}

#[test]
fn collaboration_requests_apply_documented_defaults() {
    let task: CreateTaskRequest =
        serde_json::from_value(json!({ "project_id": "p1", "title": "Task" })).unwrap();
    assert_eq!(task.recurrence, "");
    assert!(task.labels.is_empty());

    let milestone: CreateMilestoneRequest =
        serde_json::from_value(json!({ "project_id": "p1", "name": "Beta", "date": "2026-03-01" }))
            .unwrap();
    assert_eq!(milestone.color, "#f59e0b");

    let view: CreateSavedViewRequest =
        serde_json::from_value(json!({ "name": "Mine", "view": "table" })).unwrap();
    assert_eq!(view.filters, serde_json::Value::Null);

    let user: CreateUserRequest = serde_json::from_value(
        json!({ "name": "U", "email": "u@example.com", "password": "password-1" }),
    )
    .unwrap();
    assert_eq!(user.role, "member");

    let webhook: CreateWebhookRequest =
        serde_json::from_value(json!({ "url": "https://example.com/hook" })).unwrap();
    assert_eq!(webhook.events, "*");
    assert!(webhook.active);
    assert!(webhook.secret.is_empty());

    let update: UpdateWebhookRequest = serde_json::from_value(json!({ "active": false })).unwrap();
    assert_eq!(update.active, Some(false));
    assert!(update.url.is_none());
}

#[test]
fn app_error_debug_and_display_cover_every_variant() {
    let variants = [
        AppError::BadRequest("x".into()),
        AppError::NotFound("x".into()),
        AppError::Conflict("x".into()),
        AppError::Unauthorized("x".into()),
        AppError::Forbidden("x".into()),
        AppError::TooManyRequests("x".into()),
        AppError::Internal("x".into()),
    ];
    for variant in variants {
        assert!(format!("{variant:?}").contains('('));
        assert_eq!(variant.to_string(), "x");
    }
}

#[test]
fn domain_serde_defaults_cover_recurrence_and_schema_version() {
    // `recurrence` and `schema_version` use serde defaults so older exports and
    // API clients keep working; deserializing sparse payloads exercises them.
    let value = json!({
        "id": "t1",
        "project_id": "p1",
        "sprint_id": null,
        "parent_id": null,
        "title": "Task",
        "description": "",
        "status": "todo",
        "priority": "medium",
        "kind": "task",
        "assignee_id": null,
        "reporter_id": null,
        "estimate": 0.0,
        "position": 0,
        "start_date": null,
        "due_date": null,
        "created_at": "2026-01-01T00:00:00Z",
        "updated_at": "2026-01-01T00:00:00Z",
        "completed_at": null
    });
    let task: crate::Task = serde_json::from_value(value).expect("sparse task");
    assert_eq!(task.recurrence, "none");
    assert!(task.recurrence_of.is_none());

    let export_value = json!({
        "exported_at": "2026-01-01T00:00:00Z",
        "members": [],
        "projects": [],
        "sprints": [],
        "labels": [],
        "tasks": [],
        "comments": [],
        "activity": [],
        "attachments": [],
        "users": [],
        "milestones": [],
        "task_dependencies": [],
        "task_watchers": []
    });
    let export: crate::WorkspaceExport =
        serde_json::from_value(export_value).expect("sparse export");
    assert_eq!(export.schema_version, 1);
}

#[test]
fn workspace_search_bulk_and_layout_requests_deserialize() {
    use crate::{
        BulkTaskUpdateRequest, CreateWorkspaceRequest, PageQuery, SearchQuery,
        UpdateDashboardLayoutRequest, UpdateWorkspaceRequest,
    };

    let workspace: CreateWorkspaceRequest =
        serde_json::from_value(json!({ "name": "Team Space" })).unwrap();
    assert_eq!(workspace.name, "Team Space");

    let rename: UpdateWorkspaceRequest =
        serde_json::from_value(json!({ "name": "Renamed" })).unwrap();
    assert_eq!(rename.name.as_deref(), Some("Renamed"));
    let empty_rename: UpdateWorkspaceRequest = serde_json::from_value(json!({})).unwrap();
    assert!(empty_rename.name.is_none());

    let search: SearchQuery = serde_json::from_value(json!({ "q": "dark mode" })).unwrap();
    assert_eq!(search.q, "dark mode");
    assert!(search.project_id.is_none());
    assert!(search.limit.is_none());

    let full_search: SearchQuery =
        serde_json::from_value(json!({ "q": "x", "project_id": "p1", "limit": 10 })).unwrap();
    assert_eq!(full_search.limit, Some(10));

    let bulk: BulkTaskUpdateRequest =
        serde_json::from_value(json!({ "ids": ["t1"], "status": "done", "assignee_id": null }))
            .unwrap();
    assert_eq!(bulk.ids, vec!["t1".to_string()]);
    assert_eq!(bulk.status.as_deref(), Some("done"));
    assert!(bulk.priority.is_none());
    assert!(bulk.sprint_id.is_none());
    let bulk_clear: BulkTaskUpdateRequest =
        serde_json::from_value(json!({ "ids": ["t1"], "assignee_id": "m1" })).unwrap();
    assert_eq!(bulk_clear.assignee_id, Some(Some("m1".into())));

    let layout: UpdateDashboardLayoutRequest =
        serde_json::from_value(json!({ "layout": { "widgets": { "metrics": false } } })).unwrap();
    assert_eq!(layout.layout["widgets"]["metrics"], json!(false));

    let page: PageQuery = serde_json::from_value(json!({ "cursor": "t9", "limit": 50 })).unwrap();
    assert_eq!(page.cursor.as_deref(), Some("t9"));
    assert_eq!(page.limit, Some(50));
    let empty_page: PageQuery = serde_json::from_value(json!({})).unwrap();
    assert!(empty_page.cursor.is_none());
}

#[test]
fn workspace_domain_types_round_trip() {
    use crate::{DashboardLayout, ProjectHealth, SearchResult, Workspace, WorkspaceMembership};

    let workspace: Workspace = serde_json::from_value(json!({
        "id": "ws-1",
        "name": "Space",
        "slug": "space",
        "created_at": "2026-01-01T00:00:00Z",
        "updated_at": "2026-01-01T00:00:00Z"
    }))
    .unwrap();
    assert_eq!(workspace.slug, "space");

    let membership: WorkspaceMembership = serde_json::from_value(json!({
        "workspace_id": "ws-1",
        "user_id": "u1",
        "role": "admin",
        "created_at": "2026-01-01T00:00:00Z"
    }))
    .unwrap();
    assert_eq!(membership.role, "admin");

    let result: SearchResult = serde_json::from_value(json!({
        "entity_id": "t1",
        "entity_type": "task",
        "project_id": "p1",
        "title": "Task",
        "snippet": "snip"
    }))
    .unwrap();
    assert_eq!(result.entity_type, "task");

    let layout: DashboardLayout = serde_json::from_value(json!({
        "user_id": "u1",
        "workspace_id": "ws-1",
        "layout": {},
        "updated_at": "2026-01-01T00:00:00Z"
    }))
    .unwrap();
    assert_eq!(layout.workspace_id, "ws-1");

    let health: ProjectHealth = serde_json::from_value(json!({
        "project": {
            "id": "p1", "workspace_id": "ws-1", "key": "CORE", "name": "Core",
            "description": "", "status": "active", "lead_id": null, "color": "#fff",
            "start_date": null, "due_date": null,
            "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-01T00:00:00Z",
            "workflow_rules": {}
        },
        "task_count": 5, "done_count": 2, "overdue_count": 1,
        "open_points": 9.0, "total_points": 20.0, "progress": 0.4,
        "overdue_ratio": 0.2, "points_trend": [],
        "generated_at": "2026-01-01T00:00:00Z"
    }))
    .unwrap();
    assert_eq!(health.task_count, 5);
}
