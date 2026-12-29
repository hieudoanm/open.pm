use chrono::Duration;
use pm_core::{
    CreateCommentRequest, CreateLabelRequest, CreateMemberRequest, CreateProjectRequest,
    CreateSprintRequest, CreateTaskRequest, Result, UpdateProjectRequest,
};
use rusqlite::Connection;

use crate::{activity, members, projects, tasks, taxonomy};

/// Creates a useful demo workspace only when the database is completely empty.
/// Returning `true` means data was inserted; existing workspaces are untouched.
fn date_in(days: i64) -> String {
    (chrono::Utc::now().date_naive() + Duration::days(days))
        .format("%Y-%m-%d")
        .to_string()
}

pub fn seed_if_empty(conn: &Connection) -> Result<bool> {
    if !projects::list_projects(conn, "ws-default")?.is_empty()
        || !members::list_members(conn, "ws-default")?.is_empty()
    {
        return Ok(false);
    }

    let ada = members::create_member(
        conn,
        "ws-default",
        &CreateMemberRequest {
            name: "Ada Lovelace".into(),
            email: "ada@open.pm".into(),
            role: "Product Lead".into(),
            avatar_color: "#7c3aed".into(),
            weekly_capacity: 32.0,
        },
    )?;
    let grace = members::create_member(
        conn,
        "ws-default",
        &CreateMemberRequest {
            name: "Grace Hopper".into(),
            email: "grace@open.pm".into(),
            role: "Engineering Manager".into(),
            avatar_color: "#0891b2".into(),
            weekly_capacity: 28.0,
        },
    )?;
    let alan = members::create_member(
        conn,
        "ws-default",
        &CreateMemberRequest {
            name: "Alan Turing".into(),
            email: "alan@open.pm".into(),
            role: "Software Engineer".into(),
            avatar_color: "#16a34a".into(),
            weekly_capacity: 36.0,
        },
    )?;
    let katherine = members::create_member(
        conn,
        "ws-default",
        &CreateMemberRequest {
            name: "Katherine Johnson".into(),
            email: "katherine@open.pm".into(),
            role: "Designer".into(),
            avatar_color: "#ea580c".into(),
            weekly_capacity: 30.0,
        },
    )?;

    let platform = projects::create_project(
        conn,
        "ws-default",
        &CreateProjectRequest {
            key: "PLAT".into(),
            name: "Platform".into(),
            description: "Core API, data model and self-hosting foundation.".into(),
            status: "active".into(),
            lead_id: Some(grace.id.clone()),
            color: "#2563eb".into(),
            start_date: Some(date_in(-45)),
            due_date: Some(date_in(75)),
        },
    )?;
    projects::update_project(
        conn,
        &platform.id,
        &UpdateProjectRequest {
            key: None,
            name: None,
            description: None,
            status: None,
            lead_id: None,
            color: None,
            start_date: None,
            due_date: None,
            workflow_rules: Some(serde_json::json!({
                "factory": {
                    "lease_seconds": 1800,
                    "max_attempts": 3,
                    "dev_wip_limit": 4,
                    "test_wip_limit": 2,
                    "require_evidence": true,
                    "unit_test_command": "cargo test --workspace",
                    "e2e_test_command": "pnpm test"
                }
            })),
        },
    )?;

    let experience = projects::create_project(
        conn,
        "ws-default",
        &CreateProjectRequest {
            key: "EXP".into(),
            name: "Product Experience".into(),
            description: "Boards, planning workflows, reporting and collaboration.".into(),
            status: "active".into(),
            lead_id: Some(ada.id.clone()),
            color: "#7c3aed".into(),
            start_date: Some(date_in(-38)),
            due_date: Some(date_in(95)),
        },
    )?;
    let launch = projects::create_project(
        conn,
        "ws-default",
        &CreateProjectRequest {
            key: "OSS".into(),
            name: "Open Source Launch".into(),
            description: "Documentation, packaging, release automation and community feedback."
                .into(),
            status: "planned".into(),
            lead_id: Some(ada.id.clone()),
            color: "#16a34a".into(),
            start_date: Some(date_in(18)),
            due_date: Some(date_in(130)),
        },
    )?;

    let backend = taxonomy::create_label(
        conn,
        "ws-default",
        &CreateLabelRequest {
            name: "backend".into(),
            color: "#2563eb".into(),
        },
    )?;
    let frontend = taxonomy::create_label(
        conn,
        "ws-default",
        &CreateLabelRequest {
            name: "frontend".into(),
            color: "#7c3aed".into(),
        },
    )?;
    let design = taxonomy::create_label(
        conn,
        "ws-default",
        &CreateLabelRequest {
            name: "design".into(),
            color: "#ea580c".into(),
        },
    )?;
    let release = taxonomy::create_label(
        conn,
        "ws-default",
        &CreateLabelRequest {
            name: "release".into(),
            color: "#16a34a".into(),
        },
    )?;

    let sprint_one = taxonomy::create_sprint(
        conn,
        &CreateSprintRequest {
            project_id: platform.id.clone(),
            name: "Sprint 1 — Foundation".into(),
            goal: "Ship the durable SQLite schema and first API workflows.".into(),
            status: "active".into(),
            start_date: Some(date_in(-14)),
            end_date: Some(date_in(10)),
        },
    )?;
    let sprint_two = taxonomy::create_sprint(
        conn,
        &CreateSprintRequest {
            project_id: experience.id.clone(),
            name: "Sprint 1 — Planning UX".into(),
            goal: "Make project planning fast, legible and keyboard-friendly.".into(),
            status: "active".into(),
            start_date: Some(date_in(-11)),
            end_date: Some(date_in(14)),
        },
    )?;

    let seeded_tasks = [
        (
            platform.id.clone(),
            "Design project and work-item schema",
            "Model projects, sprints, members, labels, tasks, comments and activity with SQLite foreign keys.",
            "release",
            "high",
            "story",
            Some(grace.id.clone()),
            5.0,
            Some(sprint_one.id.clone()),
            Some(date_in(-7)),
            vec![backend.id.clone()],
        ),
        (
            platform.id.clone(),
            "Implement REST resource endpoints",
            "CRUD routes for workspace entities plus dashboard aggregation and export.",
            "dev",
            "urgent",
            "task",
            Some(alan.id.clone()),
            8.0,
            Some(sprint_one.id.clone()),
            Some(date_in(3)),
            vec![backend.id.clone(), release.id.clone()],
        ),
        (
            platform.id.clone(),
            "Add backup and import workflow",
            "Let administrators export and restore a complete workspace without external services.",
            "backlog",
            "medium",
            "story",
            Some(grace.id.clone()),
            5.0,
            Some(sprint_one.id.clone()),
            Some(date_in(17)),
            vec![backend.id.clone()],
        ),
        (
            experience.id.clone(),
            "Design board and planning information architecture",
            "Define statuses, priority language, dense task metadata and responsive navigation.",
            "test",
            "high",
            "story",
            Some(katherine.id.clone()),
            3.0,
            Some(sprint_two.id.clone()),
            Some(date_in(2)),
            vec![design.id.clone(), frontend.id.clone()],
        ),
        (
            experience.id.clone(),
            "Build drag-and-drop kanban board",
            "Move work through workflow states while preserving ordering and activity history.",
            "dev",
            "urgent",
            "task",
            Some(alan.id.clone()),
            8.0,
            Some(sprint_two.id.clone()),
            Some(date_in(8)),
            vec![frontend.id.clone()],
        ),
        (
            experience.id.clone(),
            "Create workload and delivery insights",
            "Expose capacity, overdue work, project progress and recent activity without noisy reporting.",
            "backlog",
            "medium",
            "story",
            Some(ada.id.clone()),
            5.0,
            Some(sprint_two.id.clone()),
            Some(date_in(24)),
            vec![frontend.id.clone(), design.id.clone()],
        ),
        (
            launch.id.clone(),
            "Write self-hosting guide",
            "Document local development, SQLite backups, environment variables and reverse proxy deployment.",
            "backlog",
            "high",
            "chore",
            Some(ada.id.clone()),
            2.0,
            None,
            Some(date_in(55)),
            vec![release.id.clone()],
        ),
        (
            launch.id.clone(),
            "Prepare first community release",
            "Package binaries, verify migrations, write release notes and collect feedback channels.",
            "backlog",
            "medium",
            "epic",
            Some(grace.id.clone()),
            13.0,
            None,
            Some(date_in(110)),
            vec![release.id.clone()],
        ),
    ];

    let mut first_task_id = String::new();
    for (
        project_id,
        title,
        description,
        status,
        priority,
        kind,
        assignee_id,
        estimate,
        sprint_id,
        due_date,
        labels,
    ) in seeded_tasks
    {
        let task = tasks::create_task(
            conn,
            &CreateTaskRequest {
                project_id: project_id.clone(),
                title: title.into(),
                description: description.into(),
                status: status.into(),
                priority: priority.into(),
                kind: kind.into(),
                sprint_id,
                parent_id: None,
                assignee_id,
                reporter_id: Some(ada.id.clone()),
                estimate,
                start_date: None,
                due_date,
                labels,
                recurrence: "none".into(),
            },
        )?;
        if first_task_id.is_empty() {
            first_task_id = task.id.clone();
        }
        activity::record_activity(
            conn,
            Some(&project_id),
            Some(&task.id),
            Some(&ada.id),
            "task.created",
            &format!("Created “{}”", task.title),
        )?;
    }

    tasks::create_comment(
        conn,
        &first_task_id,
        &CreateCommentRequest {
            author_id: Some(grace.id.clone()),
            body:
                "Schema migrated cleanly. @Ada Lovelace can you validate API behavior end to end?"
                    .into(),
        },
    )?;

    let weekly = tasks::create_task(
        conn,
        &CreateTaskRequest {
            project_id: launch.id.clone(),
            title: "Publish weekly release notes digest".into(),
            description: "Recurring community communication for every release week.".into(),
            status: "backlog".into(),
            priority: "low".into(),
            kind: "chore".into(),
            sprint_id: None,
            parent_id: None,
            assignee_id: Some(grace.id.clone()),
            reporter_id: Some(ada.id.clone()),
            estimate: 1.0,
            start_date: None,
            due_date: Some(date_in(7)),
            labels: vec![release.id.clone()],
            recurrence: "weekly".into(),
        },
    )?;
    crate::milestones::create_milestone(
        conn,
        &pm_core::CreateMilestoneRequest {
            project_id: launch.id.clone(),
            name: "Public beta".into(),
            date: date_in(60),
            color: "#f59e0b".into(),
        },
    )?;
    crate::milestones::create_milestone(
        conn,
        &pm_core::CreateMilestoneRequest {
            project_id: platform.id.clone(),
            name: "Schema freeze".into(),
            date: date_in(21),
            color: "#2563eb".into(),
        },
    )?;
    crate::dependencies::add_dependency(conn, &weekly.id, &first_task_id)?;
    activity::record_activity(
        conn,
        None,
        None,
        Some(&ada.id),
        "workspace.seeded",
        "Created the OpenPM demo workspace",
    )?;
    Ok(true)
}
