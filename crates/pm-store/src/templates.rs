//! Built-in project templates: opinionated starter blueprints instantiated
//! through a single transaction so a failed template never half-creates data.

use pm_core::{
    AppError, CreateLabelRequest, CreateMilestoneRequest, CreateProjectRequest,
    CreateSprintRequest, CreateTaskRequest, Project, ProjectTemplate, Result,
};
use rusqlite::Connection;

pub fn list_templates() -> Vec<ProjectTemplate> {
    vec![
        ProjectTemplate {
            id: "software-factory".into(),
            name: "Agent software factory".into(),
            description:
                "Agent-operated delivery pipeline: backlog → dev → unit/e2e test → release".into(),
            key: "SF".into(),
            color: "#111827".into(),
            labels: vec![
                "agent-ready".into(),
                "implementation".into(),
                "unit-tests".into(),
                "e2e-tests".into(),
                "release".into(),
            ],
            starter_tasks: vec![
                "Document repository setup, verification commands and release procedure".into(),
                "Create the first agent-ready implementation task with acceptance criteria".into(),
                "Run the unit-test and end-to-end-test evidence workflow once".into(),
            ],
        },
        ProjectTemplate {
            id: "kanban".into(),
            name: "Team kanban".into(),
            description: "Simple flow board for ongoing operational work".into(),
            key: "KAN".into(),
            color: "#2563eb".into(),
            labels: vec!["operations".into(), "improvement".into()],
            starter_tasks: vec![
                "Write the team working agreement".into(),
                "Triaging routine: who reviews the backlog weekly".into(),
            ],
        },
        ProjectTemplate {
            id: "scrum".into(),
            name: "Scrum delivery".into(),
            description: "Sprint cadence with estimates, velocity and reviews".into(),
            key: "SCR".into(),
            color: "#16a34a".into(),
            labels: vec!["feature".into(), "tech-debt".into(), "bug".into()],
            starter_tasks: vec![
                "Define the definition of done".into(),
                "Set up sprint review and retro cadence".into(),
                "Estimate the first sprint backlog".into(),
            ],
        },
        ProjectTemplate {
            id: "bug-tracker".into(),
            name: "Bug tracker".into(),
            description: "Intake, triage and fix workflow for product defects".into(),
            key: "BUG".into(),
            color: "#dc2626".into(),
            labels: vec![
                "crash".into(),
                "regression".into(),
                "ux".into(),
                "needs-repro".into(),
            ],
            starter_tasks: vec![
                "Document the triage SLA".into(),
                "Create the bug report template".into(),
            ],
        },
        ProjectTemplate {
            id: "product-roadmap".into(),
            name: "Product roadmap".into(),
            description: "Epic-level planning with milestones and dependencies".into(),
            key: "PRD".into(),
            color: "#9333ea".into(),
            labels: vec!["discovery".into(), "experiment".into(), "launch".into()],
            starter_tasks: vec![
                "Write the quarterly objectives".into(),
                "Map epics to milestones on the roadmap".into(),
            ],
        },
    ]
}

/// Instantiates a template: project, labels, starter tasks — plus a starter
/// sprint for the scrum template and a first milestone for the roadmap one.
pub fn instantiate_template(
    conn: &Connection,
    workspace_id: &str,
    template_id: &str,
    key: &str,
    name: &str,
) -> Result<Project> {
    let Some(template) = list_templates()
        .into_iter()
        .find(|item| item.id == template_id)
    else {
        return Err(AppError::NotFound(format!("template '{template_id}'")));
    };
    if key.trim().is_empty() || name.trim().is_empty() {
        return Err(AppError::BadRequest(
            "project key and name are required".into(),
        ));
    }
    let project = crate::projects::create_project(
        conn,
        workspace_id,
        &CreateProjectRequest {
            key: key.trim().to_string(),
            name: name.trim().to_string(),
            description: template.description.clone(),
            status: "active".into(),
            lead_id: None,
            color: template.color.clone(),
            start_date: None,
            due_date: None,
        },
    )?;
    if template.id == "software-factory" {
        crate::projects::update_project(
            conn,
            &project.id,
            &pm_core::UpdateProjectRequest {
                key: None,
                name: None,
                description: None,
                status: None,
                lead_id: None,
                color: None,
                start_date: None,
                due_date: None,
                workflow_rules: Some(serde_json::json!({
                    "require_assignee_to_start": true,
                    "block_release_with_open_blockers": true
                })),
            },
        )?;
    }
    for label in &template.labels {
        let _ = crate::taxonomy::create_label(
            conn,
            workspace_id,
            &CreateLabelRequest {
                name: label.clone(),
                color: template.color.clone(),
            },
        );
    }
    for title in &template.starter_tasks {
        crate::tasks::create_task(
            conn,
            &CreateTaskRequest {
                project_id: project.id.clone(),
                title: title.clone(),
                description: String::new(),
                status: "backlog".into(),
                priority: "medium".into(),
                kind: "task".into(),
                sprint_id: None,
                parent_id: None,
                assignee_id: None,
                reporter_id: None,
                estimate: 0.0,
                start_date: None,
                due_date: None,
                labels: vec![],
                recurrence: "none".into(),
            },
        )?;
    }
    if template.id == "scrum" {
        let _ = crate::taxonomy::create_sprint(
            conn,
            &CreateSprintRequest {
                project_id: project.id.clone(),
                name: "Sprint 1".into(),
                goal: "First deliverable increment".into(),
                status: "planned".into(),
                start_date: None,
                end_date: None,
            },
        );
    }
    if template.id == "product-roadmap" {
        let _ = crate::milestones::create_milestone(
            conn,
            &CreateMilestoneRequest {
                project_id: project.id.clone(),
                name: "First release".into(),
                date: String::new(),
                color: template.color.clone(),
            },
        );
    }
    Ok(project)
}
