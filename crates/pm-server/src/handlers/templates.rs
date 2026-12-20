//! Project template catalog and instantiation, plus inbound email-to-task.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Json;
use pm_core::{
    AppError, CreateFromTemplateRequest, CreateTaskRequest, InboundEmailRequest, Project,
    ProjectTemplate, Result, Task,
};

use super::connection;
use crate::auth::CurrentWorkspace;
use crate::state::AppState;

pub async fn list_templates() -> Json<Vec<ProjectTemplate>> {
    Json(pm_store::templates::list_templates())
}

pub async fn instantiate(
    State(state): State<Arc<AppState>>,
    axum::Extension(workspace): axum::Extension<CurrentWorkspace>,
    Json(request): Json<CreateFromTemplateRequest>,
) -> Result<Json<Project>> {
    let conn = connection(&state).await?;
    let project = pm_store::templates::instantiate_template(
        &conn,
        &workspace.0,
        &request.template_id,
        &request.key,
        &request.name,
    )?;
    state.publish_workspace_change();
    Ok(Json(project))
}

/// Inbound email webhook: a mail provider (Mailgun, Postal, a forwarding
/// lambda — anything that can POST a JSON body) files a message as a task in
/// the target project. Authentication is a shared secret in the body matching
/// `PM_INBOUND_EMAIL_TOKEN`, since these calls do not come from interactive
/// users.
pub async fn inbound_email(
    State(state): State<Arc<AppState>>,
    Json(request): Json<InboundEmailRequest>,
) -> Result<(StatusCode, Json<Task>)> {
    let configured = std::env::var("PM_INBOUND_EMAIL_TOKEN").unwrap_or_default();
    if configured.is_empty() {
        return Err(AppError::BadRequest(
            "inbound email is not configured on this server".into(),
        ));
    }
    if request.secret != configured {
        return Err(AppError::Unauthorized(
            "invalid inbound email secret".into(),
        ));
    }
    let title = request.title.trim();
    if title.is_empty() {
        return Err(AppError::BadRequest("title must not be empty".into()));
    }
    let conn = connection(&state).await?;
    let project_id: String = conn
        .query_row(
            "SELECT id FROM projects WHERE key = ?1",
            rusqlite::params![request.project_key.trim()],
            |row| row.get(0),
        )
        .map_err(|_| AppError::NotFound(format!("project '{}'", request.project_key)))?;
    let body = request.body.trim();
    let description = format!(
        "From: {}\n\n{}",
        request.from.trim(),
        if body.is_empty() { "(no body)" } else { body }
    );
    let task = pm_store::tasks::create_task(
        &conn,
        &CreateTaskRequest {
            project_id,
            title: title.chars().take(200).collect(),
            description,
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
            recurrence: String::new(),
        },
    )?;
    state.publish_workspace_change();
    Ok((StatusCode::CREATED, Json(task)))
}
