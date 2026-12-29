//! Agent-facing software-factory workflow. The board is intentionally small:
//! backlog → dev → test → release. These functions keep machine-consumable
//! workflow assembly, leases, recovery, evidence and operating metrics out of
//! the HTTP layer.

use std::collections::HashMap;

use chrono::{DateTime, Duration, Utc};
use pm_core::{
    AppError, FactoryAdvanceRequest, FactoryAdvanceResponse, FactoryBoard, FactoryClaimResponse,
    FactoryColumn, FactoryEvent, FactoryFailureRequest, FactoryFailureResponse,
    FactoryHeartbeatRequest, FactoryMetrics, FactoryPolicy, FactoryRequeueResponse, FactoryRun,
    FactoryTaskBrief, FactoryTaskState, FactoryTransition, FactoryVerification, Project, Result,
    Task,
};
use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

use crate::{checklists, dependencies, internal, now, projects, tasks, tokens};

const DEFAULT_LEASE_SECONDS: i64 = 1800;
const DEFAULT_MAX_ATTEMPTS: i64 = 3;
const MAX_LEASE_SECONDS: i64 = 14_400;

const COLUMN_DEFS: [(&str, &str, &str, &str); 4] = [
    (
        "backlog",
        "Backlog",
        "Specced, unblocked work waiting for an agent. Every item should contain context and acceptance criteria.",
        "Claim the highest-ranked ready item only when the requirement is clear.",
    ),
    (
        "dev",
        "Dev",
        "Implementation in progress under a timed, attributable agent lease.",
        "Implement the task, heartbeat while working, then advance it when implementation is ready for verification.",
    ),
    (
        "test",
        "Test",
        "Verification in progress: both unit tests and end-to-end tests must run and pass before release.",
        "Run the project verification commands, record structured evidence, then advance only when both pass.",
    ),
    (
        "release",
        "Release",
        "Verified work ready to ship or already shipped. This is the terminal factory column.",
        "No further factory action is required.",
    ),
];

const RUN_COLS: &str = "id, task_id, project_id, member_id, status, phase, attempt, lease_expires_at, heartbeat_at, failure_kind, failure_reason, created_at, updated_at, finished_at";
const EVENT_COLS: &str =
    "id, task_id, run_id, actor_member_id, event_type, message, payload, created_at";
const VERIFICATION_COLS: &str = "id, task_id, run_id, actor_member_id, commit_sha, unit_tests_passed, e2e_tests_passed, unit_test_command, e2e_test_command, evidence, created_at";

fn timestamp_in(seconds: i64) -> String {
    (Utc::now() + Duration::seconds(seconds)).to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn parse_time(value: &str) -> Option<DateTime<chrono::FixedOffset>> {
    DateTime::parse_from_rfc3339(value).ok()
}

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
        priority_rank(&right.priority)
            .cmp(&priority_rank(&left.priority))
            .then(left.position.cmp(&right.position))
            .then(left.created_at.cmp(&right.created_at))
            .then(left.title.cmp(&right.title))
    });
}

fn positive_i64(value: Option<&serde_json::Value>) -> Option<i64> {
    value
        .and_then(serde_json::Value::as_i64)
        .filter(|value| *value > 0)
}

fn bool_value(value: Option<&serde_json::Value>, default: bool) -> bool {
    value
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(default)
}

fn string_value(value: Option<&serde_json::Value>) -> String {
    value
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// Factory policy is stored in `project.workflow_rules.factory` so projects can
/// tune autonomy without another schema migration. Defaults are deliberately
/// safe for unattended work: 30-minute leases, three attempts and evidence on.
pub fn policy(project: &Project) -> FactoryPolicy {
    let rules = &project.workflow_rules;
    let factory = rules.get("factory").unwrap_or(&serde_json::Value::Null);
    let get = |key: &str| factory.get(key).or_else(|| rules.get(key));
    FactoryPolicy {
        lease_seconds: positive_i64(get("lease_seconds"))
            .unwrap_or(DEFAULT_LEASE_SECONDS)
            .clamp(60, MAX_LEASE_SECONDS),
        max_attempts: positive_i64(get("max_attempts"))
            .unwrap_or(DEFAULT_MAX_ATTEMPTS)
            .clamp(1, 20),
        dev_wip_limit: positive_i64(get("dev_wip_limit")),
        test_wip_limit: positive_i64(get("test_wip_limit")),
        require_release_approval: bool_value(get("require_release_approval"), false),
        require_evidence: bool_value(get("require_evidence"), true),
        unit_test_command: string_value(get("unit_test_command")),
        e2e_test_command: string_value(get("e2e_test_command")),
    }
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

fn task_in_workspace(
    conn: &Connection,
    workspace_id: &str,
    task_id: &str,
) -> Result<Option<(Task, Project)>> {
    let Some(task) = tasks::get_task(conn, task_id)? else {
        return Ok(None);
    };
    let Some(project) = projects::get_project(conn, &task.project_id)? else {
        return Ok(None);
    };
    if project.workspace_id != workspace_id {
        return Ok(None);
    }
    Ok(Some((task, project)))
}

fn row_to_run(row: &rusqlite::Row) -> rusqlite::Result<FactoryRun> {
    Ok(FactoryRun {
        id: row.get(0)?,
        task_id: row.get(1)?,
        project_id: row.get(2)?,
        member_id: row.get(3)?,
        status: row.get(4)?,
        phase: row.get(5)?,
        attempt: row.get(6)?,
        lease_expires_at: row.get(7)?,
        heartbeat_at: row.get(8)?,
        failure_kind: row.get(9)?,
        failure_reason: row.get(10)?,
        created_at: row.get(11)?,
        updated_at: row.get(12)?,
        finished_at: row.get(13)?,
    })
}

fn row_to_event(row: &rusqlite::Row) -> rusqlite::Result<FactoryEvent> {
    Ok(FactoryEvent {
        id: row.get(0)?,
        task_id: row.get(1)?,
        run_id: row.get(2)?,
        actor_member_id: row.get(3)?,
        event_type: row.get(4)?,
        message: row.get(5)?,
        payload: row
            .get::<_, String>(6)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or(serde_json::Value::Null),
        created_at: row.get(7)?,
    })
}

fn row_to_verification(row: &rusqlite::Row) -> rusqlite::Result<FactoryVerification> {
    Ok(FactoryVerification {
        id: row.get(0)?,
        task_id: row.get(1)?,
        run_id: row.get(2)?,
        actor_member_id: row.get(3)?,
        commit_sha: row.get(4)?,
        unit_tests_passed: row.get::<_, i64>(5)? != 0,
        e2e_tests_passed: row.get::<_, i64>(6)? != 0,
        unit_test_command: row.get(7)?,
        e2e_test_command: row.get(8)?,
        evidence: row.get(9)?,
        created_at: row.get(10)?,
    })
}

fn get_run(conn: &Connection, id: &str) -> Result<Option<FactoryRun>> {
    conn.query_row(
        &format!("SELECT {RUN_COLS} FROM factory_runs WHERE id = ?1"),
        params![id],
        row_to_run,
    )
    .optional()
    .map_err(|error| internal("get factory run", error))
}

fn active_run(conn: &Connection, task_id: &str) -> Result<Option<FactoryRun>> {
    conn.query_row(
        &format!(
            "SELECT {RUN_COLS} FROM factory_runs WHERE task_id = ?1 AND status = 'active' ORDER BY created_at DESC LIMIT 1"
        ),
        params![task_id],
        row_to_run,
    )
    .optional()
    .map_err(|error| internal("get active factory run", error))
}

fn attempt_count(conn: &Connection, task_id: &str) -> Result<i64> {
    conn.query_row(
        "SELECT COUNT(*) FROM factory_runs WHERE task_id = ?1",
        params![task_id],
        |row| row.get(0),
    )
    .map_err(|error| internal("count factory attempts", error))
}

fn control_state(conn: &Connection, task_id: &str) -> Result<(bool, String)> {
    let row: Option<(i64, String)> = conn
        .query_row(
            "SELECT needs_human, human_reason FROM factory_task_controls WHERE task_id = ?1",
            params![task_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|error| internal("read factory task control", error))?;
    Ok(row
        .map(|(needs, reason)| (needs != 0, reason))
        .unwrap_or((false, String::new())))
}

fn set_control_state(
    conn: &Connection,
    task_id: &str,
    needs_human: bool,
    reason: &str,
) -> Result<()> {
    conn.execute(
        "INSERT INTO factory_task_controls (task_id, needs_human, human_reason, updated_at)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(task_id) DO UPDATE SET needs_human = ?2, human_reason = ?3, updated_at = ?4",
        params![task_id, i64::from(needs_human), reason, now()],
    )
    .map_err(|error| internal("write factory task control", error))?;
    Ok(())
}

fn record_event(
    conn: &Connection,
    task_id: &str,
    run_id: Option<&str>,
    actor_member_id: Option<&str>,
    event_type: &str,
    message: &str,
    payload: serde_json::Value,
) -> Result<()> {
    conn.execute(
        "INSERT INTO factory_events (id, task_id, run_id, actor_member_id, event_type, message, payload, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            Uuid::new_v4().to_string(),
            task_id,
            run_id,
            actor_member_id,
            event_type,
            message,
            serde_json::to_string(&payload).unwrap_or_else(|_| "{}".into()),
            now()
        ],
    )
    .map_err(|error| internal("record factory event", error))?;
    Ok(())
}

fn list_events(conn: &Connection, task_id: &str, limit: i64) -> Result<Vec<FactoryEvent>> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT {EVENT_COLS} FROM factory_events WHERE task_id = ?1 ORDER BY created_at DESC, id DESC LIMIT ?2"
        ))
        .map_err(|error| internal("prepare factory events", error))?;
    let rows = statement
        .query_map(params![task_id, limit], row_to_event)
        .map_err(|error| internal("query factory events", error))?;
    let mut events = Vec::new();
    for row in rows {
        events.push(row.map_err(|error| internal("read factory event", error))?);
    }
    events.reverse();
    Ok(events)
}

fn list_verifications(conn: &Connection, task_id: &str) -> Result<Vec<FactoryVerification>> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT {VERIFICATION_COLS} FROM factory_verifications WHERE task_id = ?1 ORDER BY created_at DESC"
        ))
        .map_err(|error| internal("prepare factory verifications", error))?;
    let rows = statement
        .query_map(params![task_id], row_to_verification)
        .map_err(|error| internal("query factory verifications", error))?;
    let mut verifications = Vec::new();
    for row in rows {
        verifications.push(row.map_err(|error| internal("read factory verification", error))?);
    }
    Ok(verifications)
}

fn expired(run: &FactoryRun) -> bool {
    run.lease_expires_at <= now()
}

fn finish_run(
    conn: &Connection,
    run: &FactoryRun,
    status: &str,
    failure_kind: Option<&str>,
    failure_reason: Option<&str>,
) -> Result<FactoryRun> {
    let changed = conn
        .execute(
            "UPDATE factory_runs SET status = ?2, failure_kind = ?3, failure_reason = ?4, updated_at = ?5, finished_at = ?5 WHERE id = ?1 AND status = 'active'",
            params![run.id, status, failure_kind, failure_reason, now()],
        )
        .map_err(|error| internal("finish factory run", error))?;
    if changed == 0 {
        return Err(AppError::Conflict("factory run is no longer active".into()));
    }
    get_run(conn, &run.id)?.ok_or_else(|| AppError::Internal("factory run disappeared".into()))
}

fn requeue_task(conn: &Connection, task: &Task) -> Result<Task> {
    conn.execute(
        "UPDATE tasks SET status = 'backlog', assignee_id = NULL, position = 0, updated_at = ?2, completed_at = NULL WHERE id = ?1",
        params![task.id, now()],
    )
    .map_err(|error| internal("requeue factory task", error))?;
    tasks::get_task(conn, &task.id)?.ok_or_else(|| AppError::NotFound("task not found".into()))
}

/// Lazily recover expired leases. No daemon is required: board reads, claims,
/// heartbeats and advancements all act as the recovery tick for the project.
fn recover_expired(conn: &Connection, project: &Project) -> Result<()> {
    let factory_policy = policy(project);
    let mut statement = conn
        .prepare(&format!(
            "SELECT {RUN_COLS} FROM factory_runs WHERE project_id = ?1 AND status = 'active' AND lease_expires_at <= ?2"
        ))
        .map_err(|error| internal("prepare expired factory runs", error))?;
    let rows = statement
        .query_map(params![project.id, now()], row_to_run)
        .map_err(|error| internal("query expired factory runs", error))?;
    let mut expired_runs = Vec::new();
    for row in rows {
        expired_runs.push(row.map_err(|error| internal("read expired factory run", error))?);
    }
    for run in expired_runs {
        let finished = finish_run(
            conn,
            &run,
            "expired",
            Some("lease_expired"),
            Some("factory claim lease expired"),
        )?;
        let Some(task) = tasks::get_task(conn, &run.task_id)? else {
            continue;
        };
        let attempts = attempt_count(conn, &task.id)?;
        let needs_human = attempts >= factory_policy.max_attempts;
        let human_reason = if needs_human {
            format!("factory attempt limit reached after {attempts} attempts")
        } else {
            String::new()
        };
        if needs_human {
            set_control_state(conn, &task.id, true, &human_reason)?;
        }
        if matches!(task.status.as_str(), "dev" | "test") {
            let requeued = requeue_task(conn, &task)?;
            tasks::create_comment(
                conn,
                &task.id,
                &pm_core::CreateCommentRequest {
                    author_id: run.member_id.clone(),
                    body: format!(
                        "Factory recovery: lease expired; task returned to backlog. Attempt {attempts}/{}.",
                        factory_policy.max_attempts
                    ),
                },
            )?;
            record_event(
                conn,
                &task.id,
                Some(&finished.id),
                run.member_id.as_deref(),
                "factory.expired",
                &format!(
                    "Lease expired for “{}”; task returned to backlog",
                    requeued.title
                ),
                serde_json::json!({ "attempt": attempts, "needs_human": needs_human }),
            )?;
        }
    }
    Ok(())
}

fn ensure_live_run(conn: &Connection, run: &FactoryRun) -> Result<()> {
    if expired(run) {
        if let Some(project) = projects::get_project(conn, &run.project_id)? {
            recover_expired(conn, &project)?;
        }
        return Err(AppError::Conflict(
            "factory claim lease expired; claim the task again".into(),
        ));
    }
    Ok(())
}

fn require_authorized_run(conn: &Connection, task: &Task, token: &str) -> Result<FactoryRun> {
    let Some(run) = active_run(conn, &task.id)? else {
        return Err(AppError::Conflict(
            "task has no active factory claim; claim or requeue it first".into(),
        ));
    };
    ensure_live_run(conn, &run)?;
    if token.trim().is_empty() {
        return Err(AppError::BadRequest(
            "claim_token is required for an active factory run".into(),
        ));
    }
    let expected: Option<String> = conn
        .query_row(
            "SELECT claim_token_hash FROM factory_runs WHERE id = ?1",
            params![run.id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| internal("read factory claim verifier", error))?;
    if Some(tokens::hash_token(token.trim())) != expected {
        return Err(AppError::Conflict(
            "stale or foreign factory claim token".into(),
        ));
    }
    Ok(run)
}

fn status_count(conn: &Connection, project_id: &str, status: &str) -> Result<i64> {
    conn.query_row(
        "SELECT COUNT(*) FROM tasks WHERE project_id = ?1 AND status = ?2",
        params![project_id, status],
        |row| row.get(0),
    )
    .map_err(|error| internal("count factory column", error))
}

fn wip_limit_reached(
    conn: &Connection,
    project_id: &str,
    status: &str,
    limit: Option<i64>,
) -> Result<bool> {
    let Some(limit) = limit else {
        return Ok(false);
    };
    Ok(status_count(conn, project_id, status)? >= limit)
}

fn task_state(
    conn: &Connection,
    task: &Task,
    factory_policy: &FactoryPolicy,
) -> Result<FactoryTaskState> {
    let blockers = dependencies::list_blockers(conn, &task.id)?;
    let open_blocker_ids: Vec<String> = blockers
        .iter()
        .filter(|blocker| blocker.status != "release")
        .map(|blocker| blocker.id.clone())
        .collect();
    let (needs_human, human_reason) = control_state(conn, &task.id)?;
    let attempts = attempt_count(conn, &task.id)?;
    let run = active_run(conn, &task.id)?;
    Ok(FactoryTaskState {
        task_id: task.id.clone(),
        claimable: task.status == "backlog"
            && open_blocker_ids.is_empty()
            && !needs_human
            && run.is_none(),
        blocked: !open_blocker_ids.is_empty(),
        open_blocker_ids,
        needs_human,
        human_reason,
        attempt_count: attempts,
        attempts_remaining: (factory_policy.max_attempts - attempts).max(0),
        active_run: run,
    })
}

pub fn transitions() -> Vec<FactoryTransition> {
    vec![
        FactoryTransition {
            from: "backlog".into(),
            to: "dev".into(),
            action: "claim".into(),
            requirements: vec![
                "authenticate with a user linked to a member profile".into(),
                "the task is unblocked, unassigned or assigned to that member, and not marked needs-human".into(),
                "the dev work-in-progress limit has capacity".into(),
                "keep the returned claim token and heartbeat before the lease expires".into(),
            ],
        },
        FactoryTransition {
            from: "dev".into(),
            to: "test".into(),
            action: "submit_for_tests".into(),
            requirements: vec![
                "implementation is complete".into(),
                "the active claim token is supplied".into(),
                "the test work-in-progress limit has capacity".into(),
            ],
        },
        FactoryTransition {
            from: "test".into(),
            to: "release".into(),
            action: "release".into(),
            requirements: vec![
                "unit_tests_passed must be true".into(),
                "e2e_tests_passed must be true".into(),
                "evidence is required unless disabled by project policy".into(),
                "commit SHA and verification commands should be supplied for traceability".into(),
                "projects may require approval by a different member than the claimant".into(),
            ],
        },
    ]
}

pub fn agent_instructions() -> Vec<String> {
    vec![
        "Authenticate with Authorization: Bearer <opm_token>; the token user must be linked to a member profile.".into(),
        "Read GET /api/factory/projects/{project_id_or_key}/board for the board, policy, states, transitions and current tasks.".into(),
        "Read GET /api/factory/tasks/{task_id}/brief before implementing; it contains the task, checklists, blockers, comments, evidence history and project verification commands.".into(),
        "POST /api/factory/projects/{project_id_or_key}/claim to atomically claim the highest-ranked ready backlog item and move it to dev.".into(),
        "Store the returned claim_token and lease_expires_at. Send POST /api/factory/tasks/{task_id}/heartbeat with that token while implementation or verification is running.".into(),
        "POST /api/factory/tasks/{task_id}/advance with the claim token to move dev → test when implementation is complete.".into(),
        "In test, run both the project unit-test and end-to-end-test commands. Record command output, commit SHA and results in evidence.".into(),
        "POST /api/factory/tasks/{task_id}/advance with claim_token, unit_tests_passed=true, e2e_tests_passed=true and evidence to move test → release.".into(),
        "If the work cannot proceed, POST /api/factory/tasks/{task_id}/fail with the claim token, failure_kind and reason. The factory requeues it or marks it needs-human after the attempt cap.".into(),
        "Never claim work marked needs-human or blocked by unfinished dependencies; a human can requeue it after resolving the issue.".into(),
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
    recover_expired(conn, &project)?;
    let factory_policy = policy(&project);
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
    let mut states = HashMap::new();
    for task in &all_tasks {
        states.insert(task.id.clone(), task_state(conn, task, &factory_policy)?);
    }
    let mut columns = Vec::new();
    for (position, (id, label, description, agent_action)) in COLUMN_DEFS.iter().enumerate() {
        let tasks_for_column: Vec<Task> = all_tasks
            .iter()
            .filter(|task| task.status == *id)
            .cloned()
            .collect();
        let wip_limit = match *id {
            "dev" => factory_policy.dev_wip_limit,
            "test" => factory_policy.test_wip_limit,
            _ => None,
        };
        let task_states: Vec<FactoryTaskState> = tasks_for_column
            .iter()
            .filter_map(|task| states.get(&task.id).cloned())
            .collect();
        let column_count = tasks_for_column.len() as i64;
        columns.push(FactoryColumn {
            id: (*id).into(),
            label: (*label).into(),
            description: (*description).into(),
            agent_action: (*agent_action).into(),
            position: position as i64,
            task_count: column_count,
            tasks: tasks_for_column,
            task_states,
            wip_limit,
            wip_limit_reached: wip_limit.is_some_and(|limit| column_count >= limit),
        });
    }
    Ok(Some(FactoryBoard {
        project,
        columns,
        transitions: transitions(),
        agent_instructions: agent_instructions(),
        policy: factory_policy,
    }))
}

/// Atomically claims the best ready backlog item for an agent member. The
/// update is conditional on the item still being in backlog, so competing
/// agents cannot claim the same task; contention retries a small number of times.
pub fn claim_next(
    conn: &Connection,
    workspace_id: &str,
    id_or_key: &str,
    agent_member_id: &str,
) -> Result<Option<FactoryClaimResponse>> {
    let Some(project) = project_in_workspace(conn, workspace_id, id_or_key)? else {
        return Ok(None);
    };
    recover_expired(conn, &project)?;
    let factory_policy = policy(&project);
    if wip_limit_reached(conn, &project.id, "dev", factory_policy.dev_wip_limit)? {
        return Ok(Some(FactoryClaimResponse {
            task: None,
            message: "dev work-in-progress limit reached".into(),
            claim_token: None,
            run: None,
        }));
    }
    for _ in 0..3 {
        let candidate: Option<String> = conn
            .query_row(
                "SELECT id FROM tasks
                 WHERE project_id = ?1 AND status = 'backlog'
                   AND (assignee_id IS NULL OR assignee_id = ?2)
                   AND NOT EXISTS (
                     SELECT 1 FROM factory_task_controls c
                     WHERE c.task_id = tasks.id AND c.needs_human = 1
                   )
                   AND NOT EXISTS (
                     SELECT 1 FROM factory_runs r
                     WHERE r.task_id = tasks.id AND r.status = 'active'
                   )
                   AND NOT EXISTS (
                     SELECT 1 FROM task_dependencies d
                     JOIN tasks blocker ON blocker.id = d.blocker_id
                     WHERE d.blocked_id = tasks.id AND blocker.status != 'release'
                   )
                 ORDER BY CASE priority WHEN 'urgent' THEN 4 WHEN 'high' THEN 3 WHEN 'medium' THEN 2 WHEN 'low' THEN 1 ELSE 0 END DESC,
                          position ASC,
                          created_at ASC
                 LIMIT 1",
                params![project.id, agent_member_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| internal("select factory claim candidate", error))?;
        let Some(task_id) = candidate else {
            return Ok(Some(FactoryClaimResponse {
                task: None,
                message: "no claimable backlog work".into(),
                claim_token: None,
                run: None,
            }));
        };
        let changed = conn
            .execute(
                "UPDATE tasks
                 SET status = 'dev', assignee_id = ?2,
                     position = (SELECT COALESCE(MAX(position) + 1, 0) FROM tasks WHERE project_id = ?3 AND status = 'dev'),
                     updated_at = ?4, completed_at = NULL
                 WHERE id = ?1 AND status = 'backlog'
                   AND (assignee_id IS NULL OR assignee_id = ?2)
                   AND (?5 IS NULL OR (
                     SELECT COUNT(*) FROM tasks WHERE project_id = ?3 AND status = 'dev'
                   ) < ?5)",
                params![task_id, agent_member_id, project.id, now(), factory_policy.dev_wip_limit],
            )
            .map_err(|error| internal("claim factory task", error))?;
        if changed == 0 {
            continue;
        }
        let task = tasks::get_task(conn, &task_id)?;
        let attempt = attempt_count(conn, &task_id)? + 1;
        let timestamp = now();
        let run = FactoryRun {
            id: Uuid::new_v4().to_string(),
            task_id: task_id.clone(),
            project_id: project.id.clone(),
            member_id: Some(agent_member_id.into()),
            status: "active".into(),
            phase: "dev".into(),
            attempt,
            lease_expires_at: timestamp_in(factory_policy.lease_seconds),
            heartbeat_at: Some(timestamp.clone()),
            failure_kind: None,
            failure_reason: None,
            created_at: timestamp.clone(),
            updated_at: timestamp,
            finished_at: None,
        };
        let claim_token = format!("fc_{}", Uuid::new_v4().simple());
        conn.execute(
            "INSERT INTO factory_runs (id, task_id, project_id, member_id, claim_token_hash, status, phase, attempt, lease_expires_at, heartbeat_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 'active', ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                run.id,
                run.task_id,
                run.project_id,
                run.member_id,
                tokens::hash_token(&claim_token),
                run.phase,
                run.attempt,
                run.lease_expires_at,
                run.heartbeat_at,
                run.created_at,
                run.updated_at
            ],
        )
        .map_err(|error| internal("create factory run", error))?;
        record_event(
            conn,
            &task_id,
            Some(&run.id),
            Some(agent_member_id),
            "factory.claimed",
            "Task claimed into dev",
            serde_json::json!({ "attempt": attempt, "lease_expires_at": run.lease_expires_at }),
        )?;
        return Ok(Some(FactoryClaimResponse {
            message: task
                .as_ref()
                .map(|item| format!("claimed “{}” in dev", item.title))
                .unwrap_or_else(|| "claimed task".into()),
            task,
            claim_token: Some(claim_token),
            run: Some(run),
        }));
    }
    Err(AppError::Conflict(
        "backlog contention; retry the factory claim".into(),
    ))
}

fn next_status(status: &str) -> Result<&'static str> {
    match status {
        "backlog" => Err(AppError::BadRequest(
            "backlog work must be claimed atomically through the factory claim endpoint".into(),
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

fn update_run_phase(conn: &Connection, run: &FactoryRun, phase: &str) -> Result<FactoryRun> {
    let changed = conn
        .execute(
            "UPDATE factory_runs SET phase = ?2, updated_at = ?3 WHERE id = ?1 AND status = 'active'",
            params![run.id, phase, now()],
        )
        .map_err(|error| internal("update factory run phase", error))?;
    if changed == 0 {
        return Err(AppError::Conflict("factory run is no longer active".into()));
    }
    get_run(conn, &run.id)?.ok_or_else(|| AppError::Internal("factory run disappeared".into()))
}

fn insert_verification(
    conn: &Connection,
    task_id: &str,
    run_id: Option<&str>,
    actor_member_id: Option<&str>,
    request: &FactoryAdvanceRequest,
    factory_policy: &FactoryPolicy,
) -> Result<FactoryVerification> {
    let verification = FactoryVerification {
        id: Uuid::new_v4().to_string(),
        task_id: task_id.into(),
        run_id: run_id.map(str::to_string),
        actor_member_id: actor_member_id.map(str::to_string),
        commit_sha: request.commit_sha.trim().into(),
        unit_tests_passed: request.unit_tests_passed,
        e2e_tests_passed: request.e2e_tests_passed,
        unit_test_command: if request.unit_test_command.trim().is_empty() {
            factory_policy.unit_test_command.clone()
        } else {
            request.unit_test_command.trim().into()
        },
        e2e_test_command: if request.e2e_test_command.trim().is_empty() {
            factory_policy.e2e_test_command.clone()
        } else {
            request.e2e_test_command.trim().into()
        },
        evidence: request.evidence.trim().into(),
        created_at: now(),
    };
    conn.execute(
        "INSERT INTO factory_verifications (id, task_id, run_id, actor_member_id, commit_sha, unit_tests_passed, e2e_tests_passed, unit_test_command, e2e_test_command, evidence, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            verification.id,
            verification.task_id,
            verification.run_id,
            verification.actor_member_id,
            verification.commit_sha,
            i64::from(verification.unit_tests_passed),
            i64::from(verification.e2e_tests_passed),
            verification.unit_test_command,
            verification.e2e_test_command,
            verification.evidence,
            verification.created_at
        ],
    )
    .map_err(|error| internal("insert factory verification", error))?;
    Ok(verification)
}

/// Advances one task exactly one factory stage. Releasing from test is the
/// quality gate: tests must pass, evidence is policy-controlled, and active
/// claims must prove possession of the current lease token.
pub fn advance(
    conn: &Connection,
    workspace_id: &str,
    task_id: &str,
    request: &FactoryAdvanceRequest,
    actor_member_id: Option<&str>,
) -> Result<Option<FactoryAdvanceResponse>> {
    let Some((task, project)) = task_in_workspace(conn, workspace_id, task_id)? else {
        return Ok(None);
    };
    recover_expired(conn, &project)?;
    let factory_policy = policy(&project);
    let from = task.status.clone();
    let to = next_status(&from)?;
    let Some(active_run) = active_run(conn, &task.id)? else {
        return Err(AppError::Conflict(
            "task has no active factory claim; claim or requeue it first".into(),
        ));
    };
    ensure_live_run(conn, &active_run)?;
    let independent_release_approval = from == "test"
        && factory_policy.require_release_approval
        && actor_member_id.is_some_and(|actor| active_run.member_id.as_deref() != Some(actor));
    let run = Some(if independent_release_approval {
        active_run
    } else {
        require_authorized_run(conn, &task, &request.claim_token)?
    });
    if from == "dev" && wip_limit_reached(conn, &project.id, "test", factory_policy.test_wip_limit)?
    {
        return Err(AppError::Conflict(
            "test work-in-progress limit reached".into(),
        ));
    }
    if from == "test" {
        if !request.unit_tests_passed || !request.e2e_tests_passed {
            return Err(AppError::BadRequest(
                "release requires unit_tests_passed=true and e2e_tests_passed=true".into(),
            ));
        }
        if factory_policy.require_evidence && request.evidence.trim().is_empty() {
            return Err(AppError::BadRequest(
                "release requires verification evidence".into(),
            ));
        }
        if factory_policy.require_release_approval {
            let claimant = run
                .as_ref()
                .and_then(|active| active.member_id.as_deref())
                .or(task.assignee_id.as_deref());
            if actor_member_id.is_none() || actor_member_id == claimant {
                return Err(AppError::BadRequest(
                    "project policy requires release approval by a different member".into(),
                ));
            }
        }
    }
    let position: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM tasks WHERE project_id = ?1 AND status = ?2",
            params![task.project_id, to],
            |row| row.get(0),
        )
        .map_err(|error| internal("next factory position", error))?;
    let task = tasks::move_task_with_lease_control(conn, task_id, to, position, false)?
        .ok_or_else(|| AppError::NotFound("task not found".into()))?;
    let mut response_run = run;
    if let Some(active) = response_run.clone() {
        response_run = Some(if to == "release" {
            finish_run(conn, &active, "completed", None, None)?
        } else {
            update_run_phase(conn, &active, to)?
        });
    }
    let evidence = request.evidence.trim();
    if !evidence.is_empty() {
        let mut body = format!("Factory verification evidence:\n{evidence}");
        if !request.commit_sha.trim().is_empty() {
            body.push_str(&format!("\nCommit: {}", request.commit_sha.trim()));
        }
        tasks::create_comment(
            conn,
            &task.id,
            &pm_core::CreateCommentRequest {
                author_id: actor_member_id.map(str::to_string),
                body,
            },
        )?;
    }
    let verification = if from == "test" {
        let verification = insert_verification(
            conn,
            &task.id,
            response_run.as_ref().map(|run| run.id.as_str()),
            actor_member_id,
            request,
            &factory_policy,
        )?;
        record_event(
            conn,
            &task.id,
            response_run.as_ref().map(|run| run.id.as_str()),
            actor_member_id,
            "factory.verified",
            "Verification evidence recorded",
            serde_json::json!({
                "commit_sha": verification.commit_sha,
                "unit_tests_passed": verification.unit_tests_passed,
                "e2e_tests_passed": verification.e2e_tests_passed,
            }),
        )?;
        Some(verification)
    } else {
        None
    };
    record_event(
        conn,
        &task.id,
        response_run.as_ref().map(|run| run.id.as_str()),
        actor_member_id,
        "factory.advanced",
        &format!("Task advanced from {from} to {to}"),
        serde_json::json!({ "from": from, "to": to }),
    )?;
    Ok(Some(FactoryAdvanceResponse {
        task,
        from,
        to: to.into(),
        run: response_run,
        verification,
    }))
}

/// Renews the active lease. Heartbeats are also phase/progress events, so a
/// crashed or stalled agent leaves an operational trail instead of a mystery.
pub fn heartbeat(
    conn: &Connection,
    workspace_id: &str,
    task_id: &str,
    request: &FactoryHeartbeatRequest,
    actor_member_id: Option<&str>,
) -> Result<Option<FactoryRun>> {
    let Some((task, project)) = task_in_workspace(conn, workspace_id, task_id)? else {
        return Ok(None);
    };
    recover_expired(conn, &project)?;
    let factory_policy = policy(&project);
    let run = require_authorized_run(conn, &task, &request.claim_token)?;
    let phase = if request.phase.trim().is_empty() {
        run.phase.clone()
    } else {
        request.phase.trim().chars().take(80).collect()
    };
    let lease_expires_at = timestamp_in(factory_policy.lease_seconds);
    let changed = conn
        .execute(
            "UPDATE factory_runs SET phase = ?2, lease_expires_at = ?3, heartbeat_at = ?4, updated_at = ?4 WHERE id = ?1 AND status = 'active'",
            params![run.id, phase, lease_expires_at, now()],
        )
        .map_err(|error| internal("heartbeat factory run", error))?;
    if changed == 0 {
        return Err(AppError::Conflict("factory run is no longer active".into()));
    }
    let updated = get_run(conn, &run.id)?
        .ok_or_else(|| AppError::Internal("factory run disappeared".into()))?;
    record_event(
        conn,
        &task.id,
        Some(&run.id),
        actor_member_id.or(run.member_id.as_deref()),
        "factory.heartbeat",
        if request.note.trim().is_empty() {
            "Factory heartbeat"
        } else {
            request.note.trim()
        },
        serde_json::json!({ "phase": updated.phase, "lease_expires_at": updated.lease_expires_at }),
    )?;
    Ok(Some(updated))
}

/// Ends the current attempt as failed and returns the task to the backlog.
/// Human-needing failure modes and the attempt cap prevent poison tasks from
/// being retried forever by unattended agents.
pub fn fail(
    conn: &Connection,
    workspace_id: &str,
    task_id: &str,
    request: &FactoryFailureRequest,
    actor_member_id: Option<&str>,
) -> Result<Option<FactoryFailureResponse>> {
    let Some((task, project)) = task_in_workspace(conn, workspace_id, task_id)? else {
        return Ok(None);
    };
    recover_expired(conn, &project)?;
    let factory_policy = policy(&project);
    let run = require_authorized_run(conn, &task, &request.claim_token)?;
    let failure_kind = request
        .failure_kind
        .trim()
        .to_lowercase()
        .replace([' ', '-'], "_");
    let reason = request.reason.trim().to_string();
    if failure_kind.is_empty() || reason.is_empty() {
        return Err(AppError::BadRequest(
            "failure_kind and reason are required".into(),
        ));
    }
    let attempts = attempt_count(conn, &task.id)?;
    let explicit_human = matches!(
        failure_kind.as_str(),
        "spec_gap" | "design_conflict" | "dependency_blocked" | "human_required"
    );
    let needs_human = explicit_human || attempts >= factory_policy.max_attempts;
    let human_reason = if explicit_human {
        format!("{failure_kind}: {reason}")
    } else if needs_human {
        format!("factory attempt limit reached after {attempts} attempts")
    } else {
        String::new()
    };
    if needs_human {
        set_control_state(conn, &task.id, true, &human_reason)?;
    }
    let finished = finish_run(conn, &run, "failed", Some(&failure_kind), Some(&reason))?;
    let requeued = if task.status == "release" {
        task.clone()
    } else {
        requeue_task(conn, &task)?
    };
    tasks::create_comment(
        conn,
        &task.id,
        &pm_core::CreateCommentRequest {
            author_id: actor_member_id.map(str::to_string),
            body: format!(
                "Factory failure ({failure_kind}): {reason}\nAttempt {attempts}/{}.",
                factory_policy.max_attempts
            ),
        },
    )?;
    record_event(
        conn,
        &task.id,
        Some(&run.id),
        actor_member_id.or(run.member_id.as_deref()),
        "factory.failed",
        &format!("Factory attempt failed: {failure_kind}"),
        serde_json::json!({
            "failure_kind": failure_kind,
            "reason": reason,
            "attempt": attempts,
            "needs_human": needs_human,
        }),
    )?;
    Ok(Some(FactoryFailureResponse {
        task: requeued,
        run: finished,
        needs_human,
        human_reason: human_reason.clone(),
        message: if needs_human {
            format!("task marked needs-human: {human_reason}")
        } else {
            "task returned to backlog for another factory attempt".into()
        },
    }))
}

/// Human/operator recovery path: clear needs-human state, finish any stale
/// active run as requeued, and put the task back into the claimable backlog.
pub fn requeue(
    conn: &Connection,
    workspace_id: &str,
    task_id: &str,
    reason: &str,
    actor_member_id: Option<&str>,
) -> Result<Option<FactoryRequeueResponse>> {
    let Some((task, project)) = task_in_workspace(conn, workspace_id, task_id)? else {
        return Ok(None);
    };
    recover_expired(conn, &project)?;
    let active = active_run(conn, &task.id)?;
    let finished = if let Some(run) = active {
        Some(finish_run(
            conn,
            &run,
            "requeued",
            Some("manual_requeue"),
            Some(reason),
        )?)
    } else {
        None
    };
    set_control_state(conn, &task.id, false, "")?;
    let requeued = if task.status == "backlog" {
        tasks::get_task(conn, &task.id)?
            .ok_or_else(|| AppError::NotFound("task not found".into()))?
    } else {
        requeue_task(conn, &task)?
    };
    if !reason.trim().is_empty() {
        tasks::create_comment(
            conn,
            &task.id,
            &pm_core::CreateCommentRequest {
                author_id: actor_member_id.map(str::to_string),
                body: format!("Factory requeue: {}", reason.trim()),
            },
        )?;
    }
    record_event(
        conn,
        &task.id,
        finished.as_ref().map(|run| run.id.as_str()),
        actor_member_id,
        "factory.requeued",
        "Task requeued by operator",
        serde_json::json!({ "reason": reason.trim() }),
    )?;
    Ok(Some(FactoryRequeueResponse {
        task: requeued,
        run: finished,
        message: "task requeued and needs-human state cleared".into(),
    }))
}

/// Returns the operational event trail for a task in chronological order.
pub fn events(
    conn: &Connection,
    workspace_id: &str,
    task_id: &str,
) -> Result<Option<Vec<FactoryEvent>>> {
    let Some((_task, project)) = task_in_workspace(conn, workspace_id, task_id)? else {
        return Ok(None);
    };
    recover_expired(conn, &project)?;
    list_events(conn, task_id, 100).map(Some)
}

/// One compact machine-readable contract for a run: requirement context,
/// dependencies, project verification commands, current lease state and prior
/// evidence. Agents should read this before implementing.
pub fn brief(
    conn: &Connection,
    workspace_id: &str,
    task_id: &str,
) -> Result<Option<FactoryTaskBrief>> {
    let Some((task, project)) = task_in_workspace(conn, workspace_id, task_id)? else {
        return Ok(None);
    };
    recover_expired(conn, &project)?;
    let factory_policy = policy(&project);
    let state = task_state(conn, &task, &factory_policy)?;
    Ok(Some(FactoryTaskBrief {
        blockers: dependencies::list_blockers(conn, &task.id)?,
        blocked_tasks: dependencies::list_blocked(conn, &task.id)?,
        comments: tasks::list_comments(conn, &task.id)?,
        checklists: checklists::list_checklists(conn, &task.id)?,
        verification_history: list_verifications(conn, &task.id)?,
        recent_events: list_events(conn, &task.id, 30)?,
        task,
        project,
        policy: factory_policy,
        state,
        agent_instructions: agent_instructions(),
    }))
}

fn scalar_i64(conn: &Connection, sql: &str, project_id: &str) -> Result<i64> {
    conn.query_row(sql, params![project_id], |row| row.get(0))
        .map_err(|error| internal("factory metric", error))
}

fn hours_between(start: &str, end: &str) -> Option<f64> {
    let start = parse_time(start)?;
    let end = parse_time(end)?;
    Some((end - start).num_seconds() as f64 / 3600.0)
}

fn percent(numerator: i64, denominator: i64) -> Option<f64> {
    (denominator > 0).then_some(numerator as f64 * 100.0 / denominator as f64)
}

/// Operational scorecard for the factory. Metrics intentionally measure flow,
/// recovery and first-pass quality rather than raw agent activity.
pub fn metrics(
    conn: &Connection,
    workspace_id: &str,
    id_or_key: &str,
) -> Result<Option<FactoryMetrics>> {
    let Some(project) = project_in_workspace(conn, workspace_id, id_or_key)? else {
        return Ok(None);
    };
    recover_expired(conn, &project)?;
    let factory_policy = policy(&project);
    let project_id = project.id.clone();
    let backlog_count = status_count(conn, &project_id, "backlog")?;
    let dev_count = status_count(conn, &project_id, "dev")?;
    let test_count = status_count(conn, &project_id, "test")?;
    let release_count = status_count(conn, &project_id, "release")?;
    let active_runs = scalar_i64(
        conn,
        "SELECT COUNT(*) FROM factory_runs WHERE project_id = ?1 AND status = 'active'",
        &project_id,
    )?;
    let needs_human_count = scalar_i64(
        conn,
        "SELECT COUNT(*) FROM factory_task_controls c JOIN tasks t ON t.id = c.task_id WHERE t.project_id = ?1 AND c.needs_human = 1",
        &project_id,
    )?;
    let blocked_backlog_count = scalar_i64(
        conn,
        "SELECT COUNT(DISTINCT t.id) FROM tasks t
         JOIN task_dependencies d ON d.blocked_id = t.id
         JOIN tasks blocker ON blocker.id = d.blocker_id
         WHERE t.project_id = ?1 AND t.status = 'backlog' AND blocker.status != 'release'",
        &project_id,
    )?;
    let total_attempts = scalar_i64(
        conn,
        "SELECT COUNT(*) FROM factory_runs WHERE project_id = ?1",
        &project_id,
    )?;
    let completed_runs = scalar_i64(
        conn,
        "SELECT COUNT(*) FROM factory_runs WHERE project_id = ?1 AND status = 'completed'",
        &project_id,
    )?;
    let failed_runs = scalar_i64(
        conn,
        "SELECT COUNT(*) FROM factory_runs WHERE project_id = ?1 AND status = 'failed'",
        &project_id,
    )?;
    let expired_runs = scalar_i64(
        conn,
        "SELECT COUNT(*) FROM factory_runs WHERE project_id = ?1 AND status = 'expired'",
        &project_id,
    )?;
    let requeued_runs = scalar_i64(
        conn,
        "SELECT COUNT(*) FROM factory_runs WHERE project_id = ?1 AND status = 'requeued'",
        &project_id,
    )?;
    let cutoff_7d = timestamp_in(-7 * 24 * 3600);
    let cutoff_30d = timestamp_in(-30 * 24 * 3600);
    let releases_last_7d: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM tasks WHERE project_id = ?1 AND status = 'release' AND completed_at >= ?2",
            params![project_id, cutoff_7d],
            |row| row.get(0),
        )
        .map_err(|error| internal("count weekly releases", error))?;
    let releases_last_30d: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM tasks WHERE project_id = ?1 AND status = 'release' AND completed_at >= ?2",
            params![project_id, cutoff_30d],
            |row| row.get(0),
        )
        .map_err(|error| internal("count monthly releases", error))?;

    let mut statement = conn
        .prepare(
            "SELECT first.created_at, t.completed_at FROM tasks t
             JOIN (SELECT task_id, MIN(created_at) AS created_at FROM factory_runs WHERE project_id = ?1 GROUP BY task_id) first
               ON first.task_id = t.id
             WHERE t.project_id = ?1 AND t.status = 'release' AND t.completed_at IS NOT NULL",
        )
        .map_err(|error| internal("prepare factory lead times", error))?;
    let rows = statement
        .query_map(params![project_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|error| internal("query factory lead times", error))?;
    let mut lead_times = Vec::new();
    for row in rows {
        let (start, end) = row.map_err(|error| internal("read factory lead time", error))?;
        if let Some(hours) = hours_between(&start, &end) {
            lead_times.push(hours);
        }
    }
    lead_times.sort_by(|left, right| left.total_cmp(right));
    let mean_time_to_release_hours =
        (!lead_times.is_empty()).then(|| lead_times.iter().sum::<f64>() / lead_times.len() as f64);
    let median_time_to_release_hours = (!lead_times.is_empty()).then(|| {
        let middle = lead_times.len() / 2;
        if lead_times.len() % 2 == 0 {
            (lead_times[middle - 1] + lead_times[middle]) / 2.0
        } else {
            lead_times[middle]
        }
    });

    let finished_runs = completed_runs + failed_runs + expired_runs + requeued_runs;
    let run_success_rate_percent = percent(completed_runs, finished_runs);

    let mut statement = conn
        .prepare(
            "SELECT t.id, COUNT(r.id), SUM(CASE WHEN r.status != 'completed' THEN 1 ELSE 0 END)
             FROM tasks t JOIN factory_runs r ON r.task_id = t.id
             WHERE t.project_id = ?1 AND t.status = 'release'
             GROUP BY t.id",
        )
        .map_err(|error| internal("prepare first-pass yield", error))?;
    let rows = statement
        .query_map(params![project_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })
        .map_err(|error| internal("query first-pass yield", error))?;
    let mut first_pass = 0;
    let mut released_with_runs = 0;
    for row in rows {
        let (_task_id, attempts, unsuccessful) =
            row.map_err(|error| internal("read first-pass yield", error))?;
        released_with_runs += 1;
        if attempts == 1 && unsuccessful == 0 {
            first_pass += 1;
        }
    }
    let first_pass_yield_percent = percent(first_pass, released_with_runs);

    let verification_passes = scalar_i64(
        conn,
        "SELECT COUNT(*) FROM factory_verifications v JOIN tasks t ON t.id = v.task_id WHERE t.project_id = ?1 AND v.unit_tests_passed = 1 AND v.e2e_tests_passed = 1",
        &project_id,
    )?;
    let verification_failures = scalar_i64(
        conn,
        "SELECT COUNT(*) FROM factory_events e JOIN tasks t ON t.id = e.task_id WHERE t.project_id = ?1 AND e.event_type = 'factory.failed' AND e.payload LIKE '%verification_failed%'",
        &project_id,
    )?;
    let verification_pass_rate_percent = percent(
        verification_passes,
        verification_passes + verification_failures,
    );

    Ok(Some(FactoryMetrics {
        project_id,
        backlog_count,
        dev_count,
        test_count,
        release_count,
        active_runs,
        needs_human_count,
        blocked_backlog_count,
        total_attempts,
        completed_runs,
        failed_runs,
        expired_runs,
        requeued_runs,
        releases_last_7d,
        releases_last_30d,
        mean_time_to_release_hours,
        median_time_to_release_hours,
        run_success_rate_percent,
        first_pass_yield_percent,
        verification_pass_rate_percent,
        dev_wip_limit: factory_policy.dev_wip_limit,
        test_wip_limit: factory_policy.test_wip_limit,
        dev_wip_limit_reached: factory_policy
            .dev_wip_limit
            .is_some_and(|limit| dev_count >= limit),
        test_wip_limit_reached: factory_policy
            .test_wip_limit
            .is_some_and(|limit| test_count >= limit),
    }))
}
