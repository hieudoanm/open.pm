use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde_json::json;

use crate::{
    ActivityQuery, AppError, CreateCommentRequest, CreateLabelRequest, CreateMemberRequest,
    CreateProjectRequest, CreateSprintRequest, CreateTaskRequest, MoveTaskRequest, TaskListQuery,
    UpdateLabelRequest, UpdateMemberRequest, UpdateProjectRequest, UpdateSprintRequest,
    UpdateTaskRequest,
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
