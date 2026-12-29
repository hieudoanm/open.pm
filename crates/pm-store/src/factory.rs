//! Agent-facing software-factory workflow. The board is intentionally small:
//! backlog → dev → test → release. These functions keep machine-consumable
//! workflow assembly and claim/advance mechanics out of the HTTP layer.

use pm_core::{
    AppError, FactoryAdvanceRequest, FactoryAdvanceResponse, FactoryBoard, FactoryClaimResponse,
    FactoryColumn, FactoryTransition, Project, Result, Task,
};
use rusqlite::{Connection, params};

use crate::{internal, now, projects, tasks};

const COLUMN_DEFS: [(&str, &str, &str, &str); 4] = [
    (
        "backlog",
        "Backlog",
        "Specced work waiting for an agent. Every item should contain context and acceptance criteria.",
        "Claim the highest-ranked item only when the requirement is clear.",
    ),
    (
        "dev",
        "Dev",
        "Implementation in progress. An agent owns the task and keeps changes focused on the acceptance criteria.",
        "Implement the task, then advance it when the implementation is ready for verification.",
    ),
    (
        "test",
        "Test",
        "Verification in progress: both unit tests and end-to-end tests must run and pass before release.",
        "Run unit and end-to-end tests, record evidence, then advance only when both pass.",
    ),
    (
        "release",
        "Release",
        "Verified work ready to ship or already shipped. This is the terminal factory column.",
        "No further factory action is required.",
    ),
];

fn priority_rank(priority: &str) -> i64 {
    match priority {
        "urgent" => 4,
        "high" => 3,
        "medium" => 2,
        "low" => 1,
        _ => 0,
    }
}

fn sort_tasks(items: &mut [Task]) {
    items.sort_by(|left, right| {
        left.position
            .cmp(&right.position)
            .then(priority_rank(&right.priority).cmp(&priority_rank(&left.priority)))
            .then(left.created_at.cmp(&right.created_at))
            .then(left.title.cmp(&right.title))
    });
}

/// Resolve either a project id or its human-readable key inside the current
/// tenant. Keys are the stable handles agents usually know from instructions.
pub fn project_in_workspace(
    conn: &Connection,
    workspace_id: &str,
    id_or_key: &str,
) -> Result<Option<Project>> {
    if let Some(project) = projects::get_project(conn, id_or_key)?
        && project.workspace_id == workspace_id
    {
        return Ok(Some(project));
    }
    projects::get_project_by_key(conn, workspace_id, id_or_key)
}

pub fn transitions() -> Vec<FactoryTransition> {
    vec![
        FactoryTransition {
            from: "backlog".into(),
            to: "dev".into(),
            action: "claim".into(),
            requirements: vec![
                "authenticate with a user linked to a member profile".into(),
                "the task is unassigned or already assigned to that member".into(),
            ],
        },
        FactoryTransition {
            from: "dev".into(),
            to: "test".into(),
            action: "submit_for_tests".into(),
            requirements: vec!["implementation is complete".into()],
        },
        FactoryTransition {
            from: "test".into(),
            to: "release".into(),
            action: "release".into(),
            requirements: vec![
                "unit_tests_passed must be true".into(),
                "e2e_tests_passed must be true".into(),
                "test evidence should be supplied in the evidence field".into(),
            ],
        },
    ]
}

pub fn agent_instructions() -> Vec<String> {
    vec![
        "Authenticate with Authorization: Bearer <opm_token>; the token user must be linked to a member profile.".into(),
        "Read GET /api/factory/projects/{project_id_or_key} for the machine-readable board, columns, transitions and current tasks.".into(),
        "POST /api/factory/projects/{project_id_or_key}/claim to atomically claim the highest-ranked backlog item and move it to dev.".into(),
        "Implement exactly one claimed item. Keep implementation notes and decisions in task comments.".into(),
        "POST /api/factory/tasks/{task_id}/advance with an empty JSON object to move dev → test.".into(),
        "In test, run both the unit-test suite and the end-to-end suite. Record commands and results in evidence.".into(),
        "POST /api/factory/tasks/{task_id}/advance with unit_tests_passed=true, e2e_tests_passed=true and evidence to move test → release.".into(),
        "If verification fails, use POST /api/tasks/{task_id}/move to move the item back to dev with position 0 and explain the failure in a comment.".into(),
    ]
}

/// Builds the complete factory board for agents and operators. Tasks are
/// embedded per column so one response is enough for an agent planning pass.
pub fn board(
    conn: &Connection,
    workspace_id: &str,
    id_or_key: &str,
) -> Result<Option<FactoryBoard>> {
    let Some(project) = project_in_workspace(conn, workspace_id, id_or_key)? else {
        return Ok(None);
    };
    let mut all_tasks = Vec::new();
    let mut cursor = None;
    loop {
        let page = tasks::list_tasks(
            conn,
            workspace_id,
            &pm_core::TaskListQuery {
                project_id: Some(project.id.clone()),
                status: None,
                assignee_id: None,
                sprint_id: None,
                search: None,
                limit: Some(500),
                cursor,
            },
        )?;
        let page_len = page.len();
        cursor = page.last().map(|task| task.id.clone());
        all_tasks.extend(page);
        if page_len < 500 {
            break;
        }
    }
    sort_tasks(&mut all_tasks);
    let mut columns = Vec::new();
    for (position, (id, label, description, agent_action)) in COLUMN_DEFS.iter().enumerate() {
        let tasks_for_column: Vec<Task> = all_tasks
            .iter()
            .filter(|task| task.status == *id)
            .cloned()
            .collect();
        columns.push(FactoryColumn {
            id: (*id).into(),
            label: (*label).into(),
            description: (*description).into(),
            agent_action: (*agent_action).into(),
            position: position as i64,
            task_count: tasks_for_column.len() as i64,
            tasks: tasks_for_column,
        });
    }
    Ok(Some(FactoryBoard {
        project,
        columns,
        transitions: transitions(),
        agent_instructions: agent_instructions(),
    }))
}

/// Atomically claims the best backlog item for an agent member. The update is
/// conditional on the item still being in backlog, so competing agents cannot
/// claim the same task; contention retries a small number of times.
pub fn claim_next(
    conn: &Connection,
    workspace_id: &str,
    id_or_key: &str,
    agent_member_id: &str,
) -> Result<Option<FactoryClaimResponse>> {
    let Some(project) = project_in_workspace(conn, workspace_id, id_or_key)? else {
        return Ok(None);
    };
    for _ in 0..3 {
        let candidate: Option<String> = conn
            .query_row(
                "SELECT id FROM tasks
                 WHERE project_id = ?1 AND status = 'backlog'
                   AND (assignee_id IS NULL OR assignee_id = ?2)
                 ORDER BY CASE priority WHEN 'urgent' THEN 4 WHEN 'high' THEN 3 WHEN 'medium' THEN 2 WHEN 'low' THEN 1 ELSE 0 END DESC,
                          position ASC,
                          created_at ASC
                 LIMIT 1",
                params![project.id, agent_member_id],
                |row| row.get(0),
            )
            .ok();
        let Some(task_id) = candidate else {
            return Ok(Some(FactoryClaimResponse {
                task: None,
                message: "no claimable backlog work".into(),
            }));
        };
        let changed = conn
            .execute(
                "UPDATE tasks
                 SET status = 'dev', assignee_id = ?2,
                     position = (SELECT COALESCE(MAX(position) + 1, 0) FROM tasks WHERE project_id = ?3 AND status = 'dev'),
                     updated_at = ?4, completed_at = NULL
                 WHERE id = ?1 AND status = 'backlog'
                   AND (assignee_id IS NULL OR assignee_id = ?2)",
                params![task_id, agent_member_id, project.id, now()],
            )
            .map_err(|error| internal("claim factory task", error))?;
        if changed == 0 {
            continue;
        }
        let task = tasks::get_task(conn, &task_id)?;
        return Ok(Some(FactoryClaimResponse {
            message: task
                .as_ref()
                .map(|item| format!("claimed “{}” in dev", item.title))
                .unwrap_or_else(|| "claimed task".into()),
            task,
        }));
    }
    Err(AppError::Conflict(
        "backlog contention; retry the factory claim".into(),
    ))
}

fn next_status(status: &str) -> Result<&'static str> {
    match status {
        "backlog" => Err(AppError::BadRequest(
            "use the factory claim endpoint to move backlog work into dev".into(),
        )),
        "dev" => Ok("test"),
        "test" => Ok("release"),
        "release" => Err(AppError::Conflict(
            "task is already in the terminal release column".into(),
        )),
        _ => Err(AppError::BadRequest(format!(
            "task status '{status}' is outside the factory workflow"
        ))),
    }
}

/// Advances one task exactly one factory stage. Releasing from test is the
/// quality gate: agents must explicitly attest that both unit and end-to-end
/// tests passed, with optional evidence persisted as a task comment.
pub fn advance(
    conn: &Connection,
    workspace_id: &str,
    task_id: &str,
    request: &FactoryAdvanceRequest,
    actor_member_id: Option<&str>,
) -> Result<Option<FactoryAdvanceResponse>> {
    let Some(task) = tasks::get_task(conn, task_id)? else {
        return Ok(None);
    };
    let Some(project) = projects::get_project(conn, &task.project_id)? else {
        return Ok(None);
    };
    if project.workspace_id != workspace_id {
        return Ok(None);
    }
    let from = task.status.clone();
    let to = next_status(&from)?;
    if from == "test" && (!request.unit_tests_passed || !request.e2e_tests_passed) {
        return Err(AppError::BadRequest(
            "release requires unit_tests_passed=true and e2e_tests_passed=true".into(),
        ));
    }
    let position: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM tasks WHERE project_id = ?1 AND status = ?2",
            params![task.project_id, to],
            |row| row.get(0),
        )
        .map_err(|error| internal("next factory position", error))?;
    let task = tasks::move_task(conn, task_id, to, position)?
        .ok_or_else(|| AppError::NotFound("task not found".into()))?;
    let evidence = request.evidence.trim();
    if !evidence.is_empty() {
        tasks::create_comment(
            conn,
            &task.id,
            &pm_core::CreateCommentRequest {
                author_id: actor_member_id.map(str::to_string),
                body: format!("Factory verification evidence:\n{evidence}"),
            },
        )?;
    }
    Ok(Some(FactoryAdvanceResponse {
        task,
        from,
        to: to.into(),
    }))
}
