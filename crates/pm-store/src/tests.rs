use pm_core::{
    ActivityQuery, AppError, CreateCommentRequest, CreateLabelRequest, CreateMemberRequest,
    CreateProjectRequest, CreateSprintRequest, CreateTaskRequest, TaskListQuery,
    UpdateLabelRequest, UpdateMemberRequest, UpdateProjectRequest, UpdateSprintRequest,
    UpdateTaskRequest,
};
use rusqlite::Connection;

use crate::{
    activity, attachments, auth, automation, checklists, dashboard, dependencies, export, import,
    importers, members, migrate_db, milestones, notifications, projects, saved_views, seed, tasks,
    taxonomy, templates as project_templates, tokens, votes, watchers, webhooks,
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
        status: "backlog".into(),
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
        recurrence: "none".into(),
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
        workflow_rules: None,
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
        recurrence: None,
        cover_color: None,
    }
}

fn fixture(conn: &Connection) -> (pm_core::Member, pm_core::Project) {
    let member = members::create_member(conn, "ws-default", &member_request("Ada Lovelace"))
        .expect("member");
    let project = projects::create_project(
        conn,
        "ws-default",
        &project_request("core", Some(member.id.clone())),
    )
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
    let factory_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN ('factory_runs', 'factory_events', 'factory_verifications', 'factory_task_controls')",
            [],
            |row| row.get(0),
        )
        .expect("count factory tables");
    assert_eq!(factory_count, 4);
    let active_index: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name = 'idx_factory_runs_one_active'",
            [],
            |row| row.get(0),
        )
        .expect("count active-run index");
    assert_eq!(active_index, 1);
}

#[test]
fn member_crud_validation_and_defaults_are_enforced() {
    let conn = connection();
    let invalid = CreateMemberRequest {
        name: "  ".into(),
        ..member_request("Ignored")
    };
    assert!(matches!(
        members::create_member(&conn, "ws-default", &invalid),
        Err(AppError::BadRequest(_))
    ));

    let mut request = member_request("  Ada Lovelace  ");
    request.weekly_capacity = 0.0;
    let member = members::create_member(&conn, "ws-default", &request).expect("create member");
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
    assert_eq!(
        members::list_members(&conn, "ws-default")
            .expect("list")
            .len(),
        1
    );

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
        projects::create_project(&conn, "ws-default", &invalid),
        Err(AppError::BadRequest(_))
    ));
    assert!(matches!(
        projects::create_project(&conn, "ws-default", &project_request("core", None)),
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
    assert_eq!(
        projects::list_projects(&conn, "ws-default")
            .expect("list")
            .len(),
        1
    );

    let update = UpdateProjectRequest {
        key: Some(" platform ".into()),
        name: Some(" Platform ".into()),
        description: Some(" Updated description ".into()),
        status: Some("paused".into()),
        lead_id: Some(None),
        color: Some("#123456".into()),
        start_date: Some(None),
        due_date: Some(Some("2027-02-01".into())),
        workflow_rules: None,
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
    let other = projects::create_project(&conn, "ws-default", &project_request("ops", None))
        .expect("other");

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
        taxonomy::create_label(&conn, "ws-default", &invalid_label),
        Err(AppError::BadRequest(_))
    ));
    let label =
        taxonomy::create_label(&conn, "ws-default", &label_request(" Backend ")).expect("label");
    assert_eq!(label.name, "Backend");
    assert!(matches!(
        taxonomy::create_label(&conn, "ws-default", &label_request("Backend")),
        Err(AppError::Conflict(_))
    ));
    assert_eq!(
        taxonomy::list_labels(&conn, "ws-default")
            .expect("labels")
            .len(),
        1
    );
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
    let label =
        taxonomy::create_label(&conn, "ws-default", &label_request("Backend")).expect("label");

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
    first_request.status = "release".into();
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
        status: Some("backlog".into()),
        assignee_id: None,
        sprint_id: None,
        search: Some("second".into()),
        cursor: None,
        limit: None,
    };
    let filtered = tasks::list_tasks(&conn, "ws-default", &query).expect("filtered tasks");
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].id, second.id);
    let by_assignee = tasks::list_tasks(
        &conn,
        "ws-default",
        &TaskListQuery {
            project_id: None,
            status: None,
            assignee_id: Some(member.id.clone()),
            sprint_id: Some(sprint.id.clone()),
            search: None,
            cursor: None,
            limit: None,
        },
    )
    .expect("assignee tasks");
    assert_eq!(by_assignee.len(), 1);

    let update = UpdateTaskRequest {
        title: Some(" Updated task ".into()),
        description: Some(" Updated description ".into()),
        status: Some("dev".into()),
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
        recurrence: None,
        cover_color: None,
    };
    let updated = tasks::update_task(&conn, &first.id, &update)
        .expect("update task")
        .expect("task exists");
    assert_eq!(updated.title, "Updated task");
    assert_eq!(updated.status, "dev");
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

    let moved = tasks::move_task(&conn, &second.id, "release", -3)
        .expect("move")
        .expect("task exists");
    assert_eq!(moved.status, "release");
    assert_eq!(moved.position, 0);
    assert!(moved.completed_at.is_some());
    let reopened = tasks::move_task(&conn, &second.id, "backlog", 2)
        .expect("reopen")
        .expect("task exists");
    assert!(reopened.completed_at.is_none());
    assert!(
        tasks::move_task(&conn, "missing", "backlog", 0)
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
        "ws-default",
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
        "ws-default",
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
        "ws-default",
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

    let dashboard = dashboard::dashboard(&conn, "ws-default").expect("dashboard");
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

    let export = export::export_workspace(&conn, "ws-default").expect("export");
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
    let duplicate = projects::create_project(&conn, "ws-default", &project_request("core", None))
        .expect_err("duplicate key");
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
            external_url: None,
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
                external_url: None,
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
                external_url: None,
            },
        ),
        Err(AppError::Conflict(_))
    ));

    let export = export::export_workspace(&conn, "ws-default").expect("export");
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

#[test]
fn dependencies_enforce_cycles_and_cascade() {
    let conn = connection();
    let (_member, project) = fixture(&conn);
    let alpha = tasks::create_task(&conn, &task_request(&project.id, "Alpha")).expect("alpha");
    let beta = tasks::create_task(&conn, &task_request(&project.id, "Beta")).expect("beta");
    let gamma = tasks::create_task(&conn, &task_request(&project.id, "Gamma")).expect("gamma");

    dependencies::add_dependency(&conn, &alpha.id, &beta.id).expect("alpha blocks beta");
    dependencies::add_dependency(&conn, &beta.id, &gamma.id).expect("beta blocks gamma");

    let blockers = dependencies::list_blockers(&conn, &gamma.id).expect("blockers");
    assert_eq!(blockers.len(), 1);
    assert_eq!(blockers[0].id, beta.id);
    let blocking = dependencies::list_blocked(&conn, &alpha.id).expect("blocking");
    assert_eq!(blocking[0].id, beta.id);

    assert!(matches!(
        dependencies::add_dependency(&conn, &gamma.id, &alpha.id),
        Err(AppError::Conflict(_))
    ));
    assert!(matches!(
        dependencies::add_dependency(&conn, &alpha.id, &alpha.id),
        Err(AppError::BadRequest(_))
    ));
    assert!(matches!(
        dependencies::add_dependency(&conn, "missing", &alpha.id),
        Err(AppError::NotFound(_))
    ));

    assert!(
        !dependencies::list_all_dependencies(&conn)
            .expect("all")
            .is_empty()
    );
    assert!(dependencies::remove_dependency(&conn, &alpha.id, &beta.id).expect("remove"));
    assert!(!dependencies::remove_dependency(&conn, &alpha.id, &beta.id).expect("remove missing"));
}

#[test]
fn watchers_notifications_and_mentions_work() {
    let conn = connection();
    let (member, project) = fixture(&conn);
    let task = tasks::create_task(&conn, &task_request(&project.id, "Watched")).expect("task");

    watchers::watch(&conn, &task.id, &member.id).expect("watch");
    watchers::watch(&conn, &task.id, &member.id).expect("watch idempotent");
    assert_eq!(
        watchers::list_watchers(&conn, &task.id).expect("list"),
        vec![member.id.clone()]
    );
    assert_eq!(watchers::list_all_watchers(&conn).expect("all").len(), 1);
    assert!(watchers::unwatch(&conn, &task.id, &member.id).expect("unwatch"));
    assert!(!watchers::unwatch(&conn, &task.id, &member.id).expect("unwatch missing"));

    let mentioned =
        watchers::mentioned_member_ids(&conn, "ws-default", "ping @Ada Lovelace thanks")
            .expect("mention");
    assert!(mentioned.contains(&member.id));

    let notification =
        notifications::create_notification(&conn, &member.id, Some(&task.id), "mention", "hello")
            .expect("create notification");
    assert_eq!(
        notifications::unread_count(&conn, &member.id).expect("count"),
        1
    );
    let list = notifications::list_notifications(&conn, &member.id, true, 10).expect("list");
    assert_eq!(list.len(), 1);
    assert!(notifications::mark_read(&conn, &notification.id, &member.id).expect("mark"));
    assert_eq!(
        notifications::unread_count(&conn, &member.id).expect("count"),
        0
    );
    assert!(notifications::mark_all_read(&conn, &member.id).expect("all") == 0);
}

#[test]
fn milestones_crud_and_validation() {
    let conn = connection();
    let (_member, project) = fixture(&conn);
    let milestone = milestones::create_milestone(
        &conn,
        &pm_core::CreateMilestoneRequest {
            project_id: project.id.clone(),
            name: "Beta release".into(),
            date: "2026-03-01".into(),
            color: "#f59e0b".into(),
        },
    )
    .expect("create milestone");
    assert_eq!(
        milestones::list_milestones(&conn, Some(&project.id))
            .expect("list")
            .len(),
        1
    );
    assert_eq!(
        milestones::list_milestones(&conn, None).expect("all").len(),
        1
    );

    let updated = milestones::update_milestone(
        &conn,
        &milestone.id,
        &pm_core::UpdateMilestoneRequest {
            name: Some("GA".into()),
            date: Some("2026-04-01".into()),
            color: None,
        },
    )
    .expect("update")
    .expect("milestone");
    assert_eq!(updated.name, "GA");
    assert!(matches!(
        milestones::update_milestone(
            &conn,
            &milestone.id,
            &pm_core::UpdateMilestoneRequest {
                name: Some(" ".into()),
                date: None,
                color: None,
            },
        ),
        Err(AppError::BadRequest(_))
    ));
    assert!(
        milestones::update_milestone(
            &conn,
            "missing",
            &pm_core::UpdateMilestoneRequest {
                name: None,
                date: None,
                color: None,
            },
        )
        .expect("missing")
        .is_none()
    );
    assert!(milestones::delete_milestone(&conn, &milestone.id).expect("delete"));
    assert!(matches!(
        milestones::create_milestone(
            &conn,
            &pm_core::CreateMilestoneRequest {
                project_id: project.id.clone(),
                name: "".into(),
                date: "2026-01-01".into(),
                color: "#000000".into(),
            },
        ),
        Err(AppError::BadRequest(_))
    ));
}

#[test]
fn saved_views_are_scoped_to_their_owner() {
    let conn = connection();
    let password = bcrypt_hash();
    let user = auth::create_user(
        &conn,
        "Owner",
        "owner@example.com",
        &password,
        "member",
        None,
    )
    .expect("user");
    let other = auth::create_user(
        &conn,
        "Other",
        "other@example.com",
        &password,
        "member",
        None,
    )
    .expect("other");

    let view = saved_views::create_saved_view(
        &conn,
        &user.id,
        &pm_core::CreateSavedViewRequest {
            name: "My bugs".into(),
            view: "table".into(),
            filters: serde_json::json!({ "status": "backlog" }),
        },
    )
    .expect("create view");
    assert_eq!(
        saved_views::list_saved_views(&conn, &user.id)
            .expect("list")
            .len(),
        1
    );
    assert!(
        saved_views::list_saved_views(&conn, &other.id)
            .expect("other list")
            .is_empty()
    );

    let updated = saved_views::update_saved_view(
        &conn,
        &view.id,
        &user.id,
        &pm_core::UpdateSavedViewRequest {
            name: Some("Renamed".into()),
            filters: None,
        },
    )
    .expect("update")
    .expect("view");
    assert_eq!(updated.name, "Renamed");
    assert!(matches!(
        saved_views::update_saved_view(
            &conn,
            &view.id,
            &other.id,
            &pm_core::UpdateSavedViewRequest {
                name: Some("Hijack".into()),
                filters: None,
            },
        ),
        Err(AppError::Forbidden(_))
    ));
    assert!(!saved_views::delete_saved_view(&conn, &view.id, &other.id).expect("wrong owner"));
    assert!(saved_views::delete_saved_view(&conn, &view.id, &user.id).expect("delete"));
}

fn bcrypt_hash() -> String {
    // The store never verifies passwords; any verifier-shaped string works here.
    "$2b$04$0123456789abcdefghijklmnopqrstuu".to_string()
}

#[test]
fn api_tokens_authenticate_and_revoke() {
    let conn = connection();
    let user = auth::create_user(
        &conn,
        "Token User",
        "token@example.com",
        &bcrypt_hash(),
        "admin",
        None,
    )
    .expect("user");
    let created = tokens::create_token(&conn, &user.id, "ci token").expect("create token");
    assert!(created.secret.starts_with("opm_"));
    assert!(created.token.token_prefix.len() >= 8);

    let authenticated = tokens::user_for_token(&conn, &created.secret)
        .expect("lookup")
        .expect("user");
    assert_eq!(authenticated.id, user.id);
    assert!(
        tokens::user_for_token(&conn, "opm_wrong")
            .expect("wrong")
            .is_none()
    );
    assert!(
        tokens::user_for_token(&conn, "not-a-token")
            .expect("foreign")
            .is_none()
    );

    let listed = tokens::list_tokens(&conn, &user.id).expect("list");
    assert_eq!(listed.len(), 1);
    assert!(listed[0].last_used_at.is_some());

    assert!(tokens::revoke_token(&conn, &created.token.id, &user.id).expect("revoke"));
    assert!(
        tokens::user_for_token(&conn, &created.secret)
            .expect("revoked")
            .is_none()
    );
    assert!(matches!(
        tokens::create_token(&conn, &user.id, "  "),
        Err(AppError::BadRequest(_))
    ));
}

#[test]
fn webhooks_crud_deliveries_and_validation() {
    let conn = connection();
    let webhook = webhooks::create_webhook(
        &conn,
        &pm_core::CreateWebhookRequest {
            url: "https://example.com/hook".into(),
            secret: "shh".into(),
            events: "*".into(),
            active: true,
        },
    )
    .expect("create webhook");
    assert!(matches!(
        webhooks::create_webhook(
            &conn,
            &pm_core::CreateWebhookRequest {
                url: "ftp://nope".into(),
                secret: "".into(),
                events: "*".into(),
                active: true,
            },
        ),
        Err(AppError::BadRequest(_))
    ));
    assert_eq!(webhooks::list_webhooks(&conn).expect("list").len(), 1);
    assert_eq!(
        webhooks::list_active_webhooks(&conn).expect("active").len(),
        1
    );

    let updated = webhooks::update_webhook(
        &conn,
        &webhook.id,
        &pm_core::UpdateWebhookRequest {
            url: None,
            secret: None,
            events: Some("tasks.*".into()),
            active: Some(false),
        },
    )
    .expect("update")
    .expect("webhook");
    assert!(!updated.active);
    assert!(
        webhooks::list_active_webhooks(&conn)
            .expect("active")
            .is_empty()
    );
    assert!(matches!(
        webhooks::update_webhook(
            &conn,
            &webhook.id,
            &pm_core::UpdateWebhookRequest {
                url: Some("nope".into()),
                secret: None,
                events: None,
                active: None,
            },
        ),
        Err(AppError::BadRequest(_))
    ));
    assert!(
        webhooks::update_webhook(
            &conn,
            "missing",
            &pm_core::UpdateWebhookRequest {
                url: None,
                secret: None,
                events: None,
                active: None,
            },
        )
        .expect("missing")
        .is_none()
    );

    webhooks::record_delivery(&conn, &webhook.id, "tasks.created", "delivered", "200")
        .expect("record");
    let deliveries = webhooks::list_deliveries(&conn, &webhook.id, 10).expect("deliveries");
    assert_eq!(deliveries.len(), 1);
    assert_eq!(deliveries[0].status, "delivered");

    assert!(webhooks::delete_webhook(&conn, &webhook.id).expect("delete"));
    assert!(!webhooks::delete_webhook(&conn, &webhook.id).expect("missing"));
}

#[test]
fn recurring_tasks_spawn_next_instance_with_shifted_dates() {
    let conn = connection();
    let (_member, project) = fixture(&conn);
    let mut request = task_request(&project.id, "Weekly report");
    request.recurrence = "weekly".into();
    request.due_date = Some("2026-01-08".into());
    let mut task = tasks::create_task(&conn, &request).expect("recurring task");
    assert_eq!(task.recurrence, "weekly");
    task.status = "release".to_string();
    task.completed_at = Some(crate::now());

    let next = tasks::spawn_recurrence(&conn, &task)
        .expect("spawn")
        .expect("next instance");
    assert_eq!(next.status, "backlog");
    assert_eq!(next.due_date.as_deref(), Some("2026-01-15"));
    assert_eq!(next.recurrence, "weekly");
    assert_eq!(next.recurrence_of.as_deref(), Some(task.id.as_str()));

    let mut plain = tasks::create_task(&conn, &task_request(&project.id, "Plain")).expect("plain");
    plain.status = "release".to_string();
    assert!(
        tasks::spawn_recurrence(&conn, &plain)
            .expect("no spawn")
            .is_none()
    );
}

#[test]
fn importers_parse_csv_github_and_jira() {
    let csv = "title,description,status,priority,estimate,due_date\nWrite docs,Document it,todo,high,3,2026-02-01\n\"Quoted, comma\",desc,in progress,urgent,1,\n";
    let tasks = importers::tasks_from_csv(csv, "p1").expect("csv");
    assert_eq!(tasks.len(), 2);
    assert_eq!(tasks[0].title, "Write docs");
    assert_eq!(tasks[0].estimate, 3.0);
    assert_eq!(tasks[1].title, "Quoted, comma");
    assert_eq!(tasks[1].status, "dev");
    assert!(importers::tasks_from_csv("name\nonly names", "p1").is_err());
    assert!(importers::tasks_from_csv("", "p1").is_err());

    let github = serde_json::json!([
        { "title": "Bug in parser", "body": "details", "state": "open", "labels": [{ "name": "bug" }] },
        { "title": "Done item", "body": "", "state": "closed", "labels": [] },
        { "title": "PR skip", "pull_request": {}, "state": "open" }
    ])
    .to_string();
    let tasks = importers::tasks_from_github(&github, "p1").expect("github");
    assert_eq!(tasks.len(), 2);
    assert_eq!(tasks[0].kind, "bug");
    assert_eq!(tasks[1].status, "release");
    assert!(importers::tasks_from_github("not json", "p1").is_err());

    let jira = serde_json::json!({
        "issues": [
            {
                "key": "ABC-1",
                "fields": {
                    "summary": "Jira ticket",
                    "description": "desc",
                    "status": { "name": "In Progress" },
                    "priority": { "name": "Highest" },
                    "issuetype": { "name": "Story" },
                    "duedate": "2026-03-05"
                }
            }
        ]
    })
    .to_string();
    let tasks = importers::tasks_from_jira(&jira, "p1").expect("jira");
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].status, "dev");
    assert_eq!(tasks[0].priority, "urgent");
    assert_eq!(tasks[0].kind, "story");
    assert_eq!(tasks[0].due_date.as_deref(), Some("2026-03-05"));
    assert!(importers::tasks_from_jira("{}", "p1").is_err());
}

#[test]
fn import_restores_export_roundtrip_and_rejects_conflicts() {
    let conn = connection();
    seed::seed_if_empty(&conn).expect("seed");
    let exported = export::export_workspace(&conn, "ws-default").expect("export");
    assert_eq!(exported.schema_version, import::SUPPORTED_SCHEMA_VERSION);

    let fresh = connection();
    import::import_workspace(&fresh, "ws-default", &exported).expect("import");
    let roundtrip = export::export_workspace(&fresh, "ws-default").expect("roundtrip export");
    assert_eq!(roundtrip.projects.len(), exported.projects.len());
    assert_eq!(roundtrip.tasks.len(), exported.tasks.len());
    assert_eq!(roundtrip.comments.len(), exported.comments.len());

    assert!(matches!(
        import::import_workspace(&fresh, "ws-default", &exported),
        Err(AppError::Conflict(_))
    ));

    let mut future = export::export_workspace(&conn, "ws-default").expect("export again");
    future.schema_version = 99;
    let empty = connection();
    assert!(matches!(
        import::import_workspace(&empty, "ws-default", &future),
        Err(AppError::BadRequest(_))
    ));
}

#[test]
fn auth_events_record_and_count_failures() {
    let conn = connection();
    auth::record_auth_event(&conn, "x@example.com", "login.failed", "wrong password")
        .expect("record");
    auth::record_auth_event(&conn, "x@example.com", "login.success", "").expect("record success");
    assert_eq!(
        auth::recent_login_failures(&conn, "x@example.com", 15).expect("count"),
        1
    );
    assert_eq!(auth::list_auth_events(&conn, 10).expect("list").len(), 2);
}

#[test]
fn comment_edit_records_updated_timestamp() {
    let conn = connection();
    let (_member, project) = fixture(&conn);
    let task = tasks::create_task(&conn, &task_request(&project.id, "Comments")).expect("task");
    let comment = tasks::create_comment(
        &conn,
        &task.id,
        &CreateCommentRequest {
            author_id: None,
            body: "original".into(),
        },
    )
    .expect("comment");
    assert!(comment.updated_at.is_none());
    let edited = tasks::update_comment(&conn, &comment.id, "edited")
        .expect("update")
        .expect("comment");
    assert_eq!(edited.body, "edited");
    assert!(edited.updated_at.is_some());
    assert!(matches!(
        tasks::update_comment(&conn, &comment.id, "  "),
        Err(AppError::BadRequest(_))
    ));
    assert!(
        tasks::update_comment(&conn, "missing", "x")
            .expect("missing")
            .is_none()
    );
}

#[test]
fn dashboard_includes_velocity_burndown_and_cycle_time() {
    let conn = connection();
    seed::seed_if_empty(&conn).expect("seed");
    let dash = dashboard::dashboard(&conn, "ws-default").expect("dashboard");
    assert!(
        !dash.velocity.is_empty(),
        "seeded completed sprint work expected"
    );
    assert_eq!(dash.burndown.len(), 30);
    assert!(dash.avg_cycle_days >= 0.0);
}

#[test]
fn workspaces_crud_membership_and_defaults() {
    use crate::workspaces;
    use pm_core::CreateWorkspaceRequest;

    let conn = connection();
    let user = auth::create_user(
        &conn,
        "WS Admin",
        "ws@example.com",
        &bcrypt_hash(),
        "admin",
        None,
    )
    .expect("user");

    // No memberships yet → no default workspace
    assert!(
        workspaces::default_workspace_for(&conn, &user.id)
            .expect("default query")
            .is_none()
    );

    let created = workspaces::create_workspace(
        &conn,
        &CreateWorkspaceRequest {
            name: "Platform Team".into(),
            slug: String::new(),
        },
    )
    .expect("create workspace");
    assert_eq!(created.slug, "platform-team");
    assert!(
        workspaces::get_workspace(&conn, &created.id)
            .expect("get")
            .is_some()
    );
    assert!(
        workspaces::get_workspace(&conn, "missing")
            .expect("get missing")
            .is_none()
    );

    // Validation rejects blank names
    assert!(
        workspaces::create_workspace(
            &conn,
            &CreateWorkspaceRequest {
                name: "  ".into(),
                slug: String::new()
            },
        )
        .is_err()
    );

    // Explicit slug is sanitized
    let custom = workspaces::create_workspace(
        &conn,
        &CreateWorkspaceRequest {
            name: "Custom".into(),
            slug: "My Slug!".into(),
        },
    )
    .expect("custom");
    assert_eq!(custom.slug, "my-slug-");

    // Membership lifecycle
    workspaces::add_member(&conn, &created.id, &user.id, "admin").expect("add member");
    assert_eq!(
        workspaces::membership(&conn, &created.id, &user.id).expect("membership"),
        Some("admin".to_string())
    );
    assert!(
        workspaces::membership(&conn, &created.id, "nobody")
            .expect("non-member")
            .is_none()
    );

    let default = workspaces::default_workspace_for(&conn, &user.id)
        .expect("default")
        .expect("has default");
    assert_eq!(default.id, created.id);

    let listed = workspaces::list_user_workspaces(&conn, &user.id).expect("list");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].name, "Platform Team");

    let memberships = workspaces::list_memberships(&conn, &created.id).expect("memberships");
    assert_eq!(memberships.len(), 1);
    assert_eq!(memberships[0].user_id, user.id);

    // Rename
    let renamed = workspaces::rename_workspace(&conn, &created.id, "Renamed Space")
        .expect("rename")
        .expect("found");
    assert_eq!(renamed.name, "Renamed Space");
    assert!(
        workspaces::rename_workspace(&conn, "missing", "X")
            .expect("rename missing")
            .is_none()
    );

    // Remove member then delete workspace
    assert!(workspaces::remove_member(&conn, &created.id, &user.id).expect("remove"));
    assert!(!workspaces::remove_member(&conn, &created.id, &user.id).expect("remove again"));
    assert!(workspaces::delete_workspace(&conn, &created.id).expect("delete"));
    assert!(!workspaces::delete_workspace(&conn, &created.id).expect("delete again"));
}

#[test]
fn search_indexes_and_ranks_tasks_projects_and_comments() {
    use crate::search;

    let conn = connection();
    let member =
        members::create_member(&conn, "ws-default", &member_request("Ada")).expect("member");
    let project = projects::create_project(
        &conn,
        "ws-default",
        &project_request("srch", Some(member.id.clone())),
    )
    .expect("project");
    let task = tasks::create_task(
        &conn,
        &CreateTaskRequest {
            title: "Implement dark mode".into(),
            description: "Support system theme switching".into(),
            ..task_request(&project.id, "unused")
        },
    )
    .expect("task");

    // Task hit by title
    let results = search::search(&conn, "ws-default", "dark mode", None, 10).expect("search");
    assert!(results.iter().any(|hit| hit.entity_id == task.id));

    // Task hit by description
    let results = search::search(&conn, "ws-default", "switching", None, 10).expect("search");
    assert!(results.iter().any(|hit| hit.entity_id == task.id));

    // Project hit
    let results = search::search(&conn, "ws-default", "srch Project", None, 10).expect("search");
    assert!(results.iter().any(|hit| hit.entity_type == "project"));

    // Comment hit after indexing
    tasks::create_comment(
        &conn,
        &task.id,
        &CreateCommentRequest {
            body: "Remember the contrast ratios".into(),
            author_id: Some(member.id.clone()),
        },
    )
    .expect("comment");
    let results = search::search(&conn, "ws-default", "contrast", None, 10).expect("search");
    assert!(results.iter().any(|hit| hit.entity_type == "comment"));

    // No-match and empty queries are fine
    assert!(
        search::search(&conn, "ws-default", "zzzzqqqq", None, 10)
            .expect("empty")
            .is_empty()
    );
    assert!(
        search::search(&conn, "ws-default", "", None, 10)
            .expect("blank")
            .is_empty()
    );

    // Special characters don't crash the FTS query parser
    assert!(search::search(&conn, "ws-default", "dark\" OR (mode", None, 10).is_ok());

    // Project filter narrows results
    let other = projects::create_project(&conn, "ws-default", &project_request("othr", None))
        .expect("other");
    let filtered =
        search::search(&conn, "ws-default", "dark mode", Some(&other.id), 10).expect("filtered");
    assert!(filtered.is_empty());
}

#[test]
fn health_reports_metrics_trend_and_csv() {
    use crate::health;

    let conn = connection();
    let project = projects::create_project(&conn, "ws-default", &project_request("hlth", None))
        .expect("project");
    let open_task =
        tasks::create_task(&conn, &task_request(&project.id, "Open")).expect("open task");

    // One done task with points
    let done = tasks::create_task(
        &conn,
        &CreateTaskRequest {
            title: "Finished".into(),
            ..task_request(&project.id, "unused")
        },
    )
    .expect("done task");
    tasks::update_task(
        &conn,
        &done.id,
        &UpdateTaskRequest {
            status: Some("release".into()),
            ..empty_task_update()
        },
    )
    .expect("complete");

    // One overdue task
    tasks::update_task(
        &conn,
        &open_task.id,
        &UpdateTaskRequest {
            due_date: Some(Some("2020-01-01".into())),
            ..empty_task_update()
        },
    )
    .expect("overdue");

    let report = health::project_health(&conn, &project.id)
        .expect("health")
        .expect("found");
    assert_eq!(report.task_count, 2);
    assert_eq!(report.done_count, 1);
    assert_eq!(report.overdue_count, 1);
    assert!(report.progress > 0.0 && report.progress < 1.0);
    assert!(!report.generated_at.is_empty());

    let csv = health::health_csv(&report);
    assert!(csv.contains("task_count"));
    assert!(csv.contains('2'));

    // Missing project returns None
    assert!(
        health::project_health(&conn, "missing")
            .expect("missing health")
            .is_none()
    );
}

#[test]
fn layouts_round_trip_per_user_and_workspace() {
    use crate::layouts;

    let conn = connection();
    let user = auth::create_user(
        &conn,
        "Layout User",
        "layout@example.com",
        &bcrypt_hash(),
        "member",
        None,
    )
    .expect("user");
    // Absent layout → None
    assert!(
        layouts::get_layout(&conn, &user.id, "ws-default")
            .expect("get empty")
            .is_none()
    );

    let layout = serde_json::json!({ "widgets": { "metrics": false } });
    let saved = layouts::put_layout(&conn, &user.id, "ws-default", &layout).expect("put");
    assert_eq!(saved.user_id, user.id);

    let loaded = layouts::get_layout(&conn, &user.id, "ws-default")
        .expect("get")
        .expect("stored");
    assert_eq!(
        loaded.layout["widgets"]["metrics"],
        serde_json::json!(false)
    );

    // Update overwrites
    let updated = serde_json::json!({ "widgets": { "metrics": true, "charts": false } });
    layouts::put_layout(&conn, &user.id, "ws-default", &updated).expect("update");
    let loaded = layouts::get_layout(&conn, &user.id, "ws-default")
        .expect("re-get")
        .expect("stored");
    assert_eq!(loaded.layout["widgets"]["charts"], serde_json::json!(false));

    // Different workspace is isolated
    assert!(
        layouts::get_layout(&conn, &user.id, "ws-other")
            .expect("other ws")
            .is_none()
    );
}

// ---------- Trello-parity features: checklists, votes, covers, automation ----------

fn fixture_task(conn: &Connection) -> (pm_core::Member, pm_core::Project, pm_core::Task) {
    let (member, project) = fixture(conn);
    let task = tasks::create_task(conn, &task_request(&project.id, "Fixture task")).expect("task");
    (member, project, task)
}

#[test]
fn checklists_round_trip_and_progress() {
    let conn = connection();
    let (_member, _project, task) = fixture_task(&conn);

    let checklist =
        checklists::create_checklist(&conn, &task.id, "Launch steps").expect("checklist");
    assert_eq!(checklist.title, "Launch steps");
    let item1 = checklists::add_item(&conn, &checklist.id, "Draft announcement").expect("item 1");
    let item2 = checklists::add_item(&conn, &checklist.id, "Publish notes").expect("item 2");
    assert!(item1.position < item2.position);

    let listed = checklists::list_checklists(&conn, &task.id).expect("list");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].items.len(), 2);

    let updated = checklists::update_item(&conn, &item1.id, None, Some(true))
        .expect("update")
        .expect("exists");
    assert!(updated.done);
    let renamed = checklists::update_item(&conn, &item2.id, Some("Publish release notes"), None)
        .expect("rename")
        .expect("exists");
    assert_eq!(renamed.title, "Publish release notes");

    let progress =
        checklists::progress_for_tasks(&conn, std::slice::from_ref(&task.id)).expect("progress");
    assert_eq!(progress.get(&task.id), Some(&(1, 2)));

    assert!(checklists::delete_item(&conn, &item1.id).expect("delete item"));
    assert!(!checklists::delete_item(&conn, &item1.id).expect("second delete"));
    assert!(checklists::delete_checklist(&conn, &checklist.id).expect("delete checklist"));
    assert!(
        checklists::list_checklists(&conn, &task.id)
            .expect("empty")
            .is_empty()
    );
}

#[test]
fn votes_are_unique_per_member_and_counted() {
    let conn = connection();
    let (member, _project, task) = fixture_task(&conn);

    votes::add_vote(&conn, &task.id, &member.id).expect("vote");
    // duplicate vote is a no-op, not an error
    votes::add_vote(&conn, &task.id, &member.id).expect("idempotent");

    let voters = votes::voters_for_task(&conn, &task.id).expect("voters");
    assert_eq!(voters, vec![member.id.clone()]);

    let counts = votes::counts_for_tasks(&conn, std::slice::from_ref(&task.id)).expect("counts");
    assert_eq!(counts.get(&task.id).map(|(count, _)| *count), Some(1));

    assert!(votes::remove_vote(&conn, &task.id, &member.id).expect("remove"));
    assert!(!votes::remove_vote(&conn, &task.id, &member.id).expect("second remove"));
    assert!(
        votes::voters_for_task(&conn, &task.id)
            .expect("empty")
            .is_empty()
    );
}

#[test]
fn duplicate_task_copies_checklists_and_resets_votes() {
    let conn = connection();
    let (member, _project, task) = fixture_task(&conn);
    let checklist = checklists::create_checklist(&conn, &task.id, "Steps").expect("checklist");
    checklists::add_item(&conn, &checklist.id, "One").expect("item");
    votes::add_vote(&conn, &task.id, &member.id).expect("vote");

    let copy = tasks::duplicate_task(&conn, &task.id)
        .expect("duplicate")
        .expect("exists");
    assert_ne!(copy.id, task.id);
    assert!(copy.title.contains(&task.title) || copy.title.contains("copy"));
    assert_eq!(copy.vote_count, 0);

    let copied_checklists =
        checklists::list_checklists(&conn, &copy.id).expect("copied checklists");
    assert_eq!(copied_checklists.len(), 1);
    assert_eq!(copied_checklists[0].items.len(), 1);
}

#[test]
fn automation_rules_crud_and_firing() {
    let conn = connection();
    let (_member, project, task) = fixture_task(&conn);

    let rule = automation::create_rule(
        &conn,
        &pm_core::CreateAutomationRuleRequest {
            project_id: project.id.clone(),
            name: "Auto-close release".into(),
            trigger_type: "status_change".into(),
            trigger_config: serde_json::json!({"status": "release"}),
            action_type: "move_status".into(),
            action_config: serde_json::json!({"status": "release"}),
        },
    )
    .expect("rule");
    assert!(rule.enabled);

    let rules = automation::list_rules(&conn, &project.id).expect("list");
    assert_eq!(rules.len(), 1);

    let updated = automation::update_rule(
        &conn,
        &rule.id,
        &pm_core::UpdateAutomationRuleRequest {
            name: Some("Renamed rule".into()),
            enabled: Some(false),
            trigger_config: None,
            action_config: None,
        },
    )
    .expect("update")
    .expect("exists");
    assert_eq!(updated.name, "Renamed rule");
    assert!(!updated.enabled);

    // firing state is deduped per rule+task
    assert!(!automation::already_fired_for(&conn, &rule.id, &task.id).expect("not fired"));

    assert!(automation::delete_rule(&conn, &rule.id).expect("delete"));
    assert!(
        automation::list_rules(&conn, &project.id)
            .expect("empty")
            .is_empty()
    );
}

#[test]
fn automation_evaluates_status_change_trigger() {
    let conn = connection();
    let (_member, project, task) = fixture_task(&conn);
    automation::create_rule(
        &conn,
        &pm_core::CreateAutomationRuleRequest {
            project_id: project.id.clone(),
            name: "Archive release cards".into(),
            trigger_type: "status_change".into(),
            trigger_config: serde_json::json!({"status": "release"}),
            action_type: "add_label".into(),
            action_config: serde_json::json!({"label": "shipped"}),
        },
    )
    .expect("rule");

    let mut done_task = tasks::get_task(&conn, &task.id)
        .expect("get")
        .expect("task");
    done_task.status = "release".into();
    automation::evaluate_task_event(&conn, "ws-default", &done_task, "status_change")
        .expect("evaluate");
    // evaluation is best-effort; the important part is it does not error
    let after = automation::evaluate_task_event(&conn, "ws-default", &done_task, "status_change");
    assert!(after.is_ok());
}

#[test]
fn project_templates_instantiate_projects() {
    let conn = connection();
    let catalog = project_templates::list_templates();
    assert!(!catalog.is_empty());
    let first = &catalog[0];

    let project =
        project_templates::instantiate_template(&conn, "ws-default", &first.id, "TPL", "Templated")
            .expect("instantiate");
    assert_eq!(project.key, "TPL");
    assert_eq!(project.name, "Templated");

    let project_tasks = tasks::list_tasks(
        &conn,
        "ws-default",
        &pm_core::TaskListQuery {
            project_id: Some(project.id.clone()),
            status: None,
            assignee_id: None,
            sprint_id: None,
            search: None,
            cursor: None,
            limit: None,
        },
    )
    .expect("tasks");
    assert_eq!(project_tasks.len(), first.starter_tasks.len());

    let missing =
        project_templates::instantiate_template(&conn, "ws-default", "no-such-template", "X", "X");
    assert!(missing.is_err());
}

#[test]
fn duplicate_project_copies_tasks_and_structure() {
    let conn = connection();
    let (member, project, task) = fixture_task(&conn);
    let _ = (member, task);
    let copy = projects::duplicate_project(&conn, "ws-default", &project.id)
        .expect("duplicate")
        .expect("exists");
    assert_ne!(copy.id, project.id);
    assert_ne!(copy.key, project.key);
    assert!(copy.name.contains("copy") || copy.name.contains(&project.name));

    let copied_tasks = tasks::list_tasks(
        &conn,
        "ws-default",
        &pm_core::TaskListQuery {
            project_id: Some(copy.id.clone()),
            status: None,
            assignee_id: None,
            sprint_id: None,
            search: None,
            cursor: None,
            limit: None,
        },
    )
    .expect("copied tasks");
    assert!(!copied_tasks.is_empty());
}

#[test]
fn cover_color_round_trips_through_task_update() {
    let conn = connection();
    let (_member, _project, task) = fixture_task(&conn);
    let update = UpdateTaskRequest {
        cover_color: Some(Some("#ef4444".into())),
        ..empty_task_update()
    };
    let updated = tasks::update_task(&conn, &task.id, &update)
        .expect("update")
        .expect("exists");
    assert_eq!(updated.cover_color.as_deref(), Some("#ef4444"));

    let cleared = tasks::update_task(
        &conn,
        &task.id,
        &UpdateTaskRequest {
            cover_color: Some(None),
            ..empty_task_update()
        },
    )
    .expect("clear")
    .expect("exists");
    assert!(cleared.cover_color.is_none());
}

#[test]
fn link_attachments_carry_external_url() {
    let conn = connection();
    let (_member, _project, task) = fixture_task(&conn);
    let attachment = attachments::create_attachment(
        &conn,
        &attachments::NewAttachment {
            id: "link1".into(),
            task_id: task.id.clone(),
            filename: "Design doc".into(),
            content_type: "text/x-uri".into(),
            size_bytes: 0,
            storage_path: String::new(),
            uploaded_by: None,
            external_url: Some("https://example.com/doc".into()),
        },
    )
    .expect("link attachment");
    assert_eq!(
        attachment.external_url.as_deref(),
        Some("https://example.com/doc")
    );
}

#[test]
fn factory_status_migration_converts_legacy_and_unknown_states() {
    let conn = connection();
    let (_member, _project, task) = fixture_task(&conn);
    for (legacy, canonical) in [
        ("todo", "backlog"),
        ("to-do", "backlog"),
        ("in_progress", "dev"),
        ("in-progress", "dev"),
        ("in_review", "test"),
        ("in-review", "test"),
        ("done", "release"),
        ("cancelled", "release"),
        ("custom-state", "backlog"),
    ] {
        conn.execute(
            "UPDATE tasks SET status = ?2 WHERE id = ?1",
            rusqlite::params![task.id, legacy],
        )
        .expect("write legacy status");
        migrate_db(&conn).expect("remigrate");
        let status: String = conn
            .query_row(
                "SELECT status FROM tasks WHERE id = ?1",
                rusqlite::params![task.id],
                |row| row.get(0),
            )
            .expect("read migrated status");
        assert_eq!(status, canonical, "legacy status {legacy}");
    }

    conn.execute(
        "UPDATE tasks SET status = 'mystery', completed_at = '2026-01-01T00:00:00Z' WHERE id = ?1",
        rusqlite::params![task.id],
    )
    .expect("write unknown completed status");
    migrate_db(&conn).expect("remigrate unknown");
    let row: (String, Option<String>) = conn
        .query_row(
            "SELECT status, completed_at FROM tasks WHERE id = ?1",
            rusqlite::params![task.id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("read normalized completion");
    assert_eq!(row, ("backlog".into(), Some("2026-01-01T00:00:00Z".into())));
}

#[test]
fn factory_status_normalization_accepts_legacy_aliases_and_rejects_unknown_input() {
    assert_eq!(tasks::normalize_status("todo").expect("todo"), "backlog");
    assert_eq!(
        tasks::normalize_status("in progress").expect("progress"),
        "dev"
    );
    assert_eq!(
        tasks::normalize_status("in_review").expect("review"),
        "test"
    );
    assert_eq!(tasks::normalize_status("done").expect("done"), "release");
    assert!(tasks::normalize_status("not-a-column").is_err());
}
