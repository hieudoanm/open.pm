use pm_core::{
    CreateMemberRequest, CreateProjectRequest, CreateTaskRequest, TaskListQuery, UpdateTaskRequest,
};
use rusqlite::Connection;

use crate::{members, migrate_db, projects, seed, tasks};

fn connection() -> Connection {
    let conn = Connection::open_in_memory().expect("open in-memory database");
    conn.pragma_update(None, "foreign_keys", "ON")
        .expect("enable foreign keys");
    migrate_db(&conn).expect("migrate");
    conn
}

#[test]
fn migrations_create_core_tables() {
    let conn = connection();
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN ('members', 'projects', 'tasks', 'sprints', 'labels', 'comments', 'activity')",
            [],
            |row| row.get(0),
        )
        .expect("count tables");
    assert_eq!(count, 7);
}

#[test]
fn project_member_and_task_crud_work_together() {
    let conn = connection();
    let member = members::create_member(
        &conn,
        &CreateMemberRequest {
            name: "Test User".into(),
            email: "test@example.com".into(),
            role: "Engineer".into(),
            avatar_color: "#000000".into(),
            weekly_capacity: 30.0,
        },
    )
    .expect("member");
    let project = projects::create_project(
        &conn,
        &CreateProjectRequest {
            key: "test".into(),
            name: "Test Project".into(),
            description: String::new(),
            status: "active".into(),
            lead_id: Some(member.id.clone()),
            color: "#000000".into(),
            start_date: None,
            due_date: None,
        },
    )
    .expect("project");
    assert_eq!(project.key, "TEST");

    let task = tasks::create_task(
        &conn,
        &CreateTaskRequest {
            project_id: project.id.clone(),
            title: "Write tests".into(),
            description: String::new(),
            status: "todo".into(),
            priority: "high".into(),
            kind: "task".into(),
            sprint_id: None,
            parent_id: None,
            assignee_id: Some(member.id.clone()),
            reporter_id: None,
            estimate: 3.0,
            start_date: None,
            due_date: None,
            labels: vec![],
        },
    )
    .expect("task");
    assert_eq!(task.position, 0);

    let updated = tasks::update_task(
        &conn,
        &task.id,
        &UpdateTaskRequest {
            status: Some("done".into()),
            project_id: None,
            title: None,
            description: None,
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
        },
    )
    .expect("update")
    .expect("task exists");
    assert_eq!(updated.status, "done");
    assert!(updated.completed_at.is_some());

    let list = tasks::list_tasks(
        &conn,
        &TaskListQuery {
            project_id: Some(project.id),
            status: Some("done".into()),
            assignee_id: None,
            sprint_id: None,
            search: Some("write".into()),
        },
    )
    .expect("list");
    assert_eq!(list.len(), 1);
}

#[test]
fn seed_is_idempotent_for_existing_workspace() {
    let conn = connection();
    assert!(seed::seed_if_empty(&conn).expect("first seed"));
    assert!(!seed::seed_if_empty(&conn).expect("second seed"));
    assert_eq!(projects::list_projects(&conn).expect("projects").len(), 3);
}
