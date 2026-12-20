use pm_core::{
    ActivityQuery, AppError, CreateCommentRequest, CreateLabelRequest, CreateMemberRequest,
    CreateProjectRequest, CreateSprintRequest, CreateTaskRequest, TaskListQuery,
    UpdateLabelRequest, UpdateMemberRequest, UpdateProjectRequest, UpdateSprintRequest,
    UpdateTaskRequest,
};
use rusqlite::Connection;

use crate::{
    activity, attachments, auth, dashboard, export, members, migrate_db, projects, seed, tasks,
    taxonomy,
};

fn connection() -> Connection {
    let conn = Connection::open_in_memory().expect("open in-memory database");
    conn.pragma_update(None, "foreign_keys", "ON")
        .expect("enable foreign keys");
    migrate_db(&conn).expect("migrate");
    conn
}

fn member_request(name: &str) -> CreateMemberRequest {
    CreateMemberRequest {
        name: name.into(),
        email: format!("{}@example.com", name.to_lowercase().replace(' ', ".")),
        role: "Engineer".into(),
        avatar_color: "#111111".into(),
        weekly_capacity: 32.0,
    }
}

fn project_request(key: &str, lead_id: Option<String>) -> CreateProjectRequest {
    CreateProjectRequest {
        key: key.into(),
        name: format!("{key} Project"),
        description: "Project description".into(),
        status: "active".into(),
        lead_id,
        color: "#222222".into(),
        start_date: Some("2026-01-01".into()),
        due_date: Some("2026-12-31".into()),
    }
}

fn sprint_request(project_id: &str, name: &str) -> CreateSprintRequest {
    CreateSprintRequest {
        project_id: project_id.into(),
        name: name.into(),
        goal: "Ship the increment".into(),
        status: "active".into(),
        start_date: Some("2026-01-01".into()),
        end_date: Some("2026-01-14".into()),
    }
}

fn label_request(name: &str) -> CreateLabelRequest {
    CreateLabelRequest {
        name: name.into(),
        color: "#ff0000".into(),
    }
}

fn task_request(project_id: &str, title: &str) -> CreateTaskRequest {
    CreateTaskRequest {
        project_id: project_id.into(),
        title: title.into(),
        description: "Task description".into(),
        status: "todo".into(),
        priority: "high".into(),
        kind: "story".into(),
        sprint_id: None,
        parent_id: None,
        assignee_id: None,
        reporter_id: None,
        estimate: 5.0,
        start_date: Some("2026-01-02".into()),
        due_date: Some("2999-01-20".into()),
        labels: vec![],
    }
}

fn empty_member_update() -> UpdateMemberRequest {
    UpdateMemberRequest {
        name: None,
        email: None,
        role: None,
        avatar_color: None,
        weekly_capacity: None,
    }
}

fn empty_project_update() -> UpdateProjectRequest {
    UpdateProjectRequest {
        key: None,
        name: None,
        description: None,
        status: None,
        lead_id: None,
        color: None,
        start_date: None,
        due_date: None,
    }
}

fn empty_sprint_update() -> UpdateSprintRequest {
    UpdateSprintRequest {
        project_id: None,
        name: None,
        goal: None,
        status: None,
        start_date: None,
        end_date: None,
    }
}

fn empty_task_update() -> UpdateTaskRequest {
    UpdateTaskRequest {
        project_id: None,
        title: None,
        description: None,
        status: None,
        priority: None,
        kind: None,
        sprint_id: None,
        parent_id: None,
        assignee_id: None,
        reporter_id: None,
        estimate: None,
        position: None,
        start_date: None,
        due_date: None,
        labels: None,
    }
}

fn fixture(conn: &Connection) -> (pm_core::Member, pm_core::Project) {
    let member = members::create_member(conn, &member_request("Ada Lovelace")).expect("member");
    let project = projects::create_project(conn, &project_request("core", Some(member.id.clone())))
        .expect("project");
    (member, project)
}

#[test]
fn migrations_create_core_tables_and_are_idempotent() {
    let conn = connection();
    migrate_db(&conn).expect("second migration");
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN ('members', 'projects', 'tasks', 'sprints', 'labels', 'comments', 'activity', 'users', 'sessions', 'attachments')",
            [],
            |row| row.get(0),
        )
        .expect("count tables");
    assert_eq!(count, 10);
}

#[test]
fn member_crud_validation_and_defaults_are_enforced() {
    let conn = connection();
    let invalid = CreateMemberRequest {
        name: "  ".into(),
        ..member_request("Ignored")
    };
    assert!(matches!(
        members::create_member(&conn, &invalid),
        Err(AppError::BadRequest(_))
    ));

    let mut request = member_request("  Ada Lovelace  ");
    request.weekly_capacity = 0.0;
    let member = members::create_member(&conn, &request).expect("create member");
    assert_eq!(member.name, "Ada Lovelace");
    assert_eq!(member.weekly_capacity, 40.0);
    assert_eq!(
        members::get_member(&conn, &member.id)
            .expect("get")
            .unwrap()
            .id,
        member.id
    );
    assert!(
        members::get_member(&conn, "missing")
            .expect("missing")
            .is_none()
    );
    assert_eq!(members::list_members(&conn).expect("list").len(), 1);

    let update = UpdateMemberRequest {
        name: Some("  Grace Hopper  ".into()),
        email: Some(" grace@example.com ".into()),
        role: Some(" Staff Engineer ".into()),
        avatar_color: Some("#abcdef".into()),
        weekly_capacity: Some(-2.0),
    };
    let updated = members::update_member(&conn, &member.id, &update)
        .expect("update")
        .expect("member exists");
    assert_eq!(updated.name, "Grace Hopper");
    assert_eq!(updated.email, "grace@example.com");
    assert_eq!(updated.role, "Staff Engineer");
    assert_eq!(updated.avatar_color, "#abcdef");
    assert_eq!(updated.weekly_capacity, 0.0);

    let invalid_update = UpdateMemberRequest {
        name: Some(" ".into()),
        ..empty_member_update()
    };
    assert!(matches!(
        members::update_member(&conn, &member.id, &invalid_update),
        Err(AppError::BadRequest(_))
    ));
    assert!(
        members::update_member(&conn, "missing", &empty_member_update())
            .expect("missing update")
            .is_none()
    );
    assert!(members::delete_member(&conn, &member.id).expect("delete"));
    assert!(!members::delete_member(&conn, &member.id).expect("delete missing"));
}

#[test]
fn project_crud_validation_updates_and_conflicts_work() {
    let conn = connection();
    let (member, project) = fixture(&conn);
    assert_eq!(project.key, "CORE");
    assert_eq!(project.lead_id.as_deref(), Some(member.id.as_str()));

    let invalid = CreateProjectRequest {
        key: " ".into(),
        ..project_request("bad", None)
    };
    assert!(matches!(
        projects::create_project(&conn, &invalid),
        Err(AppError::BadRequest(_))
    ));
    assert!(matches!(
        projects::create_project(&conn, &project_request("core", None)),
        Err(AppError::Conflict(_))
    ));

    assert_eq!(
        projects::get_project(&conn, &project.id)
            .expect("get")
            .unwrap()
            .key,
        "CORE"
    );
    assert!(
        projects::get_project(&conn, "missing")
            .expect("missing")
            .is_none()
    );
    assert_eq!(projects::list_projects(&conn).expect("list").len(), 1);

    let update = UpdateProjectRequest {
        key: Some(" platform ".into()),
        name: Some(" Platform ".into()),
        description: Some(" Updated description ".into()),
        status: Some("paused".into()),
        lead_id: Some(None),
        color: Some("#123456".into()),
        start_date: Some(None),
        due_date: Some(Some("2027-02-01".into())),
    };
    let updated = projects::update_project(&conn, &project.id, &update)
        .expect("update")
        .expect("project exists");
    assert_eq!(updated.key, "PLATFORM");
    assert_eq!(updated.name, "Platform");
    assert_eq!(updated.description, "Updated description");
    assert_eq!(updated.status, "paused");
    assert!(updated.lead_id.is_none());
    assert!(updated.start_date.is_none());
    assert_eq!(updated.due_date.as_deref(), Some("2027-02-01"));

    for field in ["key", "name"] {
        let invalid_update = UpdateProjectRequest {
            key: (field == "key").then(|| " ".into()),
            name: (field == "name").then(|| " ".into()),
            ..empty_project_update()
        };
        assert!(matches!(
            projects::update_project(&conn, &project.id, &invalid_update),
            Err(AppError::BadRequest(_))
        ));
    }
    assert!(
        projects::update_project(&conn, "missing", &empty_project_update())
            .expect("missing update")
            .is_none()
    );
    assert!(projects::delete_project(&conn, &project.id).expect("delete"));
    assert!(!projects::delete_project(&conn, &project.id).expect("delete missing"));
}

#[test]
fn sprint_and_label_crud_cover_taxonomy_queries() {
    let conn = connection();
    let (_member, project) = fixture(&conn);
    let other = projects::create_project(&conn, &project_request("ops", None)).expect("other");

    let invalid_sprint = CreateSprintRequest {
        name: " ".into(),
        ..sprint_request(&project.id, "Ignored")
    };
    assert!(matches!(
        taxonomy::create_sprint(&conn, &invalid_sprint),
        Err(AppError::BadRequest(_))
    ));
    assert!(matches!(
        taxonomy::create_sprint(&conn, &sprint_request("missing-project", "Sprint X")),
        Err(AppError::BadRequest(_))
    ));

    let sprint =
        taxonomy::create_sprint(&conn, &sprint_request(&project.id, " Sprint 1 ")).expect("sprint");
    assert_eq!(sprint.name, "Sprint 1");
    let other_sprint = taxonomy::create_sprint(&conn, &sprint_request(&other.id, "Ops sprint"))
        .expect("other sprint");
    assert_eq!(
        taxonomy::get_sprint(&conn, &sprint.id)
            .expect("get")
            .unwrap()
            .name,
        "Sprint 1"
    );
    assert!(
        taxonomy::get_sprint(&conn, "missing")
            .expect("missing")
            .is_none()
    );
    assert_eq!(taxonomy::list_sprints(&conn, None).expect("all").len(), 2);
    assert_eq!(
        taxonomy::list_sprints(&conn, Some(&project.id))
            .expect("filtered")
            .len(),
        1
    );

    let sprint_update = UpdateSprintRequest {
        project_id: Some(other.id.clone()),
        name: Some(" Sprint 2 ".into()),
        goal: Some(" New goal ".into()),
        status: Some("closed".into()),
        start_date: Some(None),
        end_date: Some(Some("2026-02-01".into())),
    };
    let updated = taxonomy::update_sprint(&conn, &sprint.id, &sprint_update)
        .expect("update sprint")
        .expect("sprint exists");
    assert_eq!(updated.project_id, other.id);
    assert_eq!(updated.name, "Sprint 2");
    assert_eq!(updated.goal, "New goal");
    assert_eq!(updated.status, "closed");
    assert!(updated.start_date.is_none());
    assert_eq!(updated.end_date.as_deref(), Some("2026-02-01"));
    assert!(
        taxonomy::update_sprint(&conn, "missing", &empty_sprint_update())
            .expect("missing sprint update")
            .is_none()
    );
    assert!(taxonomy::delete_sprint(&conn, &other_sprint.id).expect("delete sprint"));
    assert!(!taxonomy::delete_sprint(&conn, &other_sprint.id).expect("delete missing sprint"));

    let invalid_label = CreateLabelRequest {
        name: " ".into(),
        ..label_request("Ignored")
    };
    assert!(matches!(
        taxonomy::create_label(&conn, &invalid_label),
        Err(AppError::BadRequest(_))
    ));
    let label = taxonomy::create_label(&conn, &label_request(" Backend ")).expect("label");
    assert_eq!(label.name, "Backend");
    assert!(matches!(
        taxonomy::create_label(&conn, &label_request("Backend")),
        Err(AppError::Conflict(_))
    ));
    assert_eq!(taxonomy::list_labels(&conn).expect("labels").len(), 1);
    let updated_label = taxonomy::update_label(
        &conn,
        &label.id,
        &UpdateLabelRequest {
            name: Some(" API ".into()),
            color: Some("#00ff00".into()),
        },
    )
    .expect("update label")
    .expect("label exists");
    assert_eq!(updated_label.name, "API");
    assert_eq!(updated_label.color, "#00ff00");
    assert!(
        taxonomy::update_label(
            &conn,
            "missing",
            &UpdateLabelRequest {
                name: None,
                color: None,
            },
        )
        .expect("missing label update")
        .is_none()
    );
    assert!(taxonomy::delete_label(&conn, &label.id).expect("delete label"));
    assert!(!taxonomy::delete_label(&conn, &label.id).expect("delete missing label"));
}

#[test]
fn task_lifecycle_filters_labels_moves_and_completion_work() {
    let conn = connection();
    let (member, project) = fixture(&conn);
    let sprint =
        taxonomy::create_sprint(&conn, &sprint_request(&project.id, "Sprint 1")).expect("sprint");
    let label = taxonomy::create_label(&conn, &label_request("Backend")).expect("label");

    let invalid = CreateTaskRequest {
        title: " ".into(),
        ..task_request(&project.id, "Ignored")
    };
    assert!(matches!(
        tasks::create_task(&conn, &invalid),
        Err(AppError::BadRequest(_))
    ));
    assert!(matches!(
        tasks::create_task(&conn, &task_request("missing-project", "Invalid reference")),
        Err(AppError::BadRequest(_))
    ));

    let mut first_request = task_request(&project.id, " First task ");
    first_request.status = "done".into();
    first_request.estimate = -4.0;
    first_request.sprint_id = Some(sprint.id.clone());
    first_request.assignee_id = Some(member.id.clone());
    first_request.reporter_id = Some(member.id.clone());
    first_request.labels = vec![label.id.clone()];
    let first = tasks::create_task(&conn, &first_request).expect("first task");
    assert_eq!(first.title, "First task");
    assert_eq!(first.estimate, 0.0);
    assert_eq!(first.position, 0);
    assert!(first.completed_at.is_some());
    assert_eq!(first.labels, vec![label.id.clone()]);

    let mut second_request = task_request(&project.id, "Second task");
    second_request.parent_id = Some(first.id.clone());
    let second = tasks::create_task(&conn, &second_request).expect("second task");
    assert_eq!(second.position, 0);

    let loaded = tasks::get_task(&conn, &first.id)
        .expect("get task")
        .expect("task exists");
    assert_eq!(loaded.labels, vec![label.id.clone()]);
    assert!(
        tasks::get_task(&conn, "missing")
            .expect("missing")
            .is_none()
    );

    let query = TaskListQuery {
        project_id: Some(project.id.clone()),
        status: Some("todo".into()),
        assignee_id: None,
        sprint_id: None,
        search: Some("second".into()),
    };
    let filtered = tasks::list_tasks(&conn, &query).expect("filtered tasks");
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].id, second.id);
    let by_assignee = tasks::list_tasks(
        &conn,
        &TaskListQuery {
            project_id: None,
            status: None,
            assignee_id: Some(member.id.clone()),
            sprint_id: Some(sprint.id.clone()),
            search: None,
        },
    )
    .expect("assignee tasks");
    assert_eq!(by_assignee.len(), 1);

    let update = UpdateTaskRequest {
        title: Some(" Updated task ".into()),
        description: Some(" Updated description ".into()),
        status: Some("in_progress".into()),
        priority: Some("urgent".into()),
        kind: Some("bug".into()),
        sprint_id: Some(None),
        parent_id: Some(None),
        assignee_id: Some(None),
        reporter_id: Some(None),
        estimate: Some(-1.0),
        position: Some(9),
        start_date: Some(None),
        due_date: Some(Some("2026-03-01".into())),
        labels: Some(vec![]),
        project_id: Some(project.id.clone()),
    };
    let updated = tasks::update_task(&conn, &first.id, &update)
        .expect("update task")
        .expect("task exists");
    assert_eq!(updated.title, "Updated task");
    assert_eq!(updated.status, "in_progress");
    assert_eq!(updated.priority, "urgent");
    assert_eq!(updated.kind, "bug");
    assert!(updated.sprint_id.is_none());
    assert!(updated.assignee_id.is_none());
    assert_eq!(updated.estimate, 0.0);
    assert_eq!(updated.position, 9);
    assert!(updated.start_date.is_none());
    assert_eq!(updated.due_date.as_deref(), Some("2026-03-01"));
    assert!(updated.completed_at.is_none());
    assert!(updated.labels.is_empty());

    let invalid_update = UpdateTaskRequest {
        title: Some(" ".into()),
        ..empty_task_update()
    };
    assert!(matches!(
        tasks::update_task(&conn, &first.id, &invalid_update),
        Err(AppError::BadRequest(_))
    ));
    assert!(
        tasks::update_task(&conn, "missing", &empty_task_update())
            .expect("missing task update")
            .is_none()
    );

    let moved = tasks::move_task(&conn, &second.id, "done", -3)
        .expect("move")
        .expect("task exists");
    assert_eq!(moved.status, "done");
    assert_eq!(moved.position, 0);
    assert!(moved.completed_at.is_some());
    let reopened = tasks::move_task(&conn, &second.id, "todo", 2)
        .expect("reopen")
        .expect("task exists");
    assert!(reopened.completed_at.is_none());
    assert!(
        tasks::move_task(&conn, "missing", "todo", 0)
            .expect("move missing")
            .is_none()
    );

    assert!(tasks::delete_task(&conn, &second.id).expect("delete task"));
    assert!(!tasks::delete_task(&conn, &second.id).expect("delete missing task"));
}

#[test]
fn comments_validate_create_list_and_delete() {
    let conn = connection();
    let (_member, project) = fixture(&conn);
    let task = tasks::create_task(&conn, &task_request(&project.id, "Discussed")).expect("task");

    let invalid = CreateCommentRequest {
        author_id: None,
        body: " ".into(),
    };
    assert!(matches!(
        tasks::create_comment(&conn, &task.id, &invalid),
        Err(AppError::BadRequest(_))
    ));
    assert!(matches!(
        tasks::create_comment(
            &conn,
            "missing-task",
            &CreateCommentRequest {
                author_id: None,
                body: "Orphan".into(),
            }
        ),
        Err(AppError::BadRequest(_))
    ));

    let first = tasks::create_comment(
        &conn,
        &task.id,
        &CreateCommentRequest {
            author_id: None,
            body: " First comment ".into(),
        },
    )
    .expect("first comment");
    assert_eq!(first.body, "First comment");
    tasks::create_comment(
        &conn,
        &task.id,
        &CreateCommentRequest {
            author_id: None,
            body: "Second comment".into(),
        },
    )
    .expect("second comment");
    let comments = tasks::list_comments(&conn, &task.id).expect("comments");
    assert_eq!(comments.len(), 2);
    assert_eq!(comments[0].body, "First comment");
    assert!(tasks::delete_comment(&conn, &first.id).expect("delete comment"));
    assert!(!tasks::delete_comment(&conn, &first.id).expect("delete missing comment"));
}

#[test]
fn activity_records_filters_orders_and_clamps_limits() {
    let conn = connection();
    let (member, project) = fixture(&conn);
    let task = tasks::create_task(&conn, &task_request(&project.id, "Activity")).expect("task");
    for index in 0..3 {
        activity::record_activity(
            &conn,
            Some(&project.id),
            Some(&task.id),
            Some(&member.id),
            "test.action",
            &format!("message {index}"),
        )
        .expect("record activity");
    }
    activity::record_activity(&conn, None, None, None, "other.action", "other")
        .expect("other activity");

    let all = activity::list_activity(
        &conn,
        &ActivityQuery {
            project_id: None,
            limit: None,
        },
    )
    .expect("all activity");
    assert_eq!(all.len(), 4);
    assert!(all.iter().any(|entry| entry.message == "other"));

    let filtered = activity::list_activity(
        &conn,
        &ActivityQuery {
            project_id: Some(project.id.clone()),
            limit: Some(2),
        },
    )
    .expect("filtered activity");
    assert_eq!(filtered.len(), 2);
    assert!(filtered.iter().all(|entry| entry.action == "test.action"));
    assert!(
        filtered
            .iter()
            .all(|entry| entry.actor_id.as_deref() == Some(member.id.as_str()))
    );
    assert!(
        filtered
            .iter()
            .all(|entry| entry.task_id.as_deref() == Some(task.id.as_str()))
    );

    let clamped = activity::list_activity(
        &conn,
        &ActivityQuery {
            project_id: None,
            limit: Some(999),
        },
    )
    .expect("clamped activity");
    assert_eq!(clamped.len(), 4);
}

#[test]
fn dashboard_and_export_summarize_seeded_workspace() {
    let conn = connection();
    assert!(seed::seed_if_empty(&conn).expect("seed"));
    assert!(!seed::seed_if_empty(&conn).expect("second seed"));

    let dashboard = dashboard::dashboard(&conn).expect("dashboard");
    assert_eq!(dashboard.project_count, 3);
    assert!(dashboard.active_project_count >= 1);
    assert!(dashboard.task_count > 0);
    assert!(dashboard.open_task_count > 0);
    assert!(dashboard.total_points >= dashboard.open_points);
    assert_eq!(dashboard.projects.len(), 3);
    assert!(!dashboard.workload.is_empty());
    assert!(!dashboard.recent_activity.is_empty());
    assert!(
        dashboard
            .projects
            .iter()
            .any(|summary| summary.task_count > 0)
    );
    assert!(
        dashboard
            .workload
            .iter()
            .any(|workload| workload.assigned_count > 0)
    );

    let export = export::export_workspace(&conn).expect("export");
    assert!(!export.exported_at.is_empty());
    assert_eq!(export.projects.len(), 3);
    assert_eq!(export.members.len(), dashboard.workload.len());
    assert!(!export.sprints.is_empty());
    assert!(!export.labels.is_empty());
    assert!(!export.tasks.is_empty());
    assert!(!export.comments.is_empty());
    assert!(!export.activity.is_empty());
    let json = serde_json::to_string(&export).expect("serialize export");
    assert!(json.contains("exported_at"));
}

#[test]
fn store_error_mapping_distinguishes_conflicts_references_and_internal_errors() {
    let conn = connection();
    let (_member, project) = fixture(&conn);
    let duplicate =
        projects::create_project(&conn, &project_request("core", None)).expect_err("duplicate key");
    assert!(matches!(duplicate, AppError::Conflict(_)));

    let bad_reference = tasks::create_task(&conn, &task_request("missing-project", "Bad"))
        .expect_err("bad reference");
    assert!(matches!(bad_reference, AppError::BadRequest(_)));

    let sql_error = conn
        .execute("INSERT INTO definitely_missing_table VALUES (1)", [])
        .expect_err("invalid SQL table");
    let mapped = crate::write_error("direct SQL", sql_error);
    assert!(matches!(mapped, AppError::Internal(_)));
    assert!(!project.id.is_empty());
}

#[test]
fn auth_users_validation_sessions_and_lifecycle_work() {
    let conn = connection();
    assert_eq!(auth::count_users(&conn).expect("count"), 0);

    assert!(matches!(
        auth::create_user(&conn, "Ada", "invalid", "hash", "admin", None),
        Err(AppError::BadRequest(_))
    ));
    assert!(matches!(
        auth::create_user(&conn, "Ada", "ada@example.com", "hash", "owner", None),
        Err(AppError::BadRequest(_))
    ));

    let user = auth::create_user(
        &conn,
        "  Ada Lovelace  ",
        "ADA@example.com",
        "hash",
        "admin",
        None,
    )
    .expect("create user");
    assert_eq!(user.email, "ada@example.com");
    assert_eq!(user.name, "Ada Lovelace");
    assert_eq!(auth::count_users(&conn).expect("count"), 1);
    assert_eq!(auth::count_admins(&conn).expect("admins"), 1);
    assert!(matches!(
        auth::create_user(
            &conn,
            "Duplicate",
            "ada@example.com",
            "hash",
            "member",
            None
        ),
        Err(AppError::Conflict(_))
    ));
    assert_eq!(auth::list_users(&conn).expect("list").len(), 1);
    assert_eq!(
        auth::get_user(&conn, &user.id)
            .expect("get")
            .expect("user")
            .id,
        user.id
    );
    assert!(
        auth::find_stored_user_by_email(&conn, "ada@EXAMPLE.com")
            .expect("find")
            .is_some()
    );

    let mut stored = auth::get_stored_user(&conn, &user.id)
        .expect("stored")
        .expect("user");
    stored.user.name = "Grace Hopper".into();
    stored.user.email = "GRACE@example.com".into();
    stored.user.role = "member".into();
    stored.password_hash = "new-hash".into();
    let updated = auth::save_user(&conn, &stored).expect("save");
    assert_eq!(updated.name, "Grace Hopper");
    assert_eq!(updated.email, "grace@example.com");
    assert_eq!(updated.role, "member");
    assert_eq!(auth::count_admins(&conn).expect("admins"), 0);
    stored.user.role = "owner".into();
    assert!(matches!(
        auth::save_user(&conn, &stored),
        Err(AppError::BadRequest(_))
    ));

    let session = auth::create_session(&conn, &user.id).expect("session");
    assert!(session.token.len() >= 32);
    assert_eq!(
        auth::user_for_session(&conn, &session.token)
            .expect("session user")
            .expect("user")
            .id,
        user.id
    );
    conn.execute(
        "INSERT INTO sessions (token, user_id, created_at, expires_at) VALUES ('expired', ?1, '2020-01-01T00:00:00Z', '2020-01-02T00:00:00Z')",
        rusqlite::params![user.id],
    )
    .expect("expired session");
    assert!(
        auth::user_for_session(&conn, "expired")
            .expect("expired lookup")
            .is_none()
    );
    assert!(auth::delete_session(&conn, &session.token).expect("delete session"));
    assert!(
        auth::user_for_session(&conn, &session.token)
            .expect("deleted lookup")
            .is_none()
    );

    let session = auth::create_session(&conn, &user.id).expect("second session");
    auth::delete_sessions_for_user(&conn, &user.id).expect("delete user sessions");
    assert!(
        auth::user_for_session(&conn, &session.token)
            .expect("deleted user session")
            .is_none()
    );
    assert!(auth::delete_user(&conn, &user.id).expect("delete user"));
    assert!(!auth::delete_user(&conn, &user.id).expect("delete missing"));
}

#[test]
fn attachment_metadata_crud_validation_and_export_work() {
    let conn = connection();
    let (_member, project) = fixture(&conn);
    let task = tasks::create_task(&conn, &task_request(&project.id, "Attachments")).expect("task");

    let attachment = attachments::create_attachment(
        &conn,
        &attachments::NewAttachment {
            id: "file-1".into(),
            task_id: task.id.clone(),
            filename: "spec.txt".into(),
            content_type: "text/plain".into(),
            size_bytes: 16,
            storage_path: "attachments/file-1".into(),
            uploaded_by: None,
        },
    )
    .expect("create attachment");
    assert_eq!(attachment.filename, "spec.txt");
    assert_eq!(
        attachments::get_attachment(&conn, "file-1")
            .expect("get")
            .expect("attachment")
            .task_id,
        task.id
    );
    assert_eq!(
        attachments::list_attachments(&conn, &task.id)
            .expect("list")
            .len(),
        1
    );
    assert_eq!(
        attachments::list_all_attachments(&conn).expect("all").len(),
        1
    );
    assert!(matches!(
        attachments::create_attachment(
            &conn,
            &attachments::NewAttachment {
                id: "file-2".into(),
                task_id: "missing-task".into(),
                filename: "bad.txt".into(),
                content_type: "text/plain".into(),
                size_bytes: 1,
                storage_path: "attachments/file-2".into(),
                uploaded_by: None,
            },
        ),
        Err(AppError::BadRequest(_))
    ));
    assert!(matches!(
        attachments::create_attachment(
            &conn,
            &attachments::NewAttachment {
                id: "file-1".into(),
                task_id: task.id.clone(),
                filename: "duplicate.txt".into(),
                content_type: "text/plain".into(),
                size_bytes: 1,
                storage_path: "attachments/file-1".into(),
                uploaded_by: None,
            },
        ),
        Err(AppError::Conflict(_))
    ));

    let export = export::export_workspace(&conn).expect("export");
    assert_eq!(export.attachments.len(), 1);
    assert!(export.users.is_empty());

    assert!(attachments::delete_attachment(&conn, "file-1").expect("delete"));
    assert!(!attachments::delete_attachment(&conn, "file-1").expect("delete missing"));
    assert!(
        attachments::list_all_attachments(&conn)
            .expect("all")
            .is_empty()
    );
}
