//! Butler-style automation: trigger/condition/action rules per project.
//!
//! Supported triggers: `status_change` (task enters a status), `task_created`,
//! `due_approaching` (within N days, periodic scan) and `schedule` (daily or
//! weekly task creation). Supported actions: `move_status`, `set_assignee`,
//! `add_label`, `notify`, `create_task`. Rules never trigger other rules —
//! actions run with automation disabled to avoid infinite loops.

use pm_core::{
    AppError, AutomationRule, CreateAutomationRuleRequest, Result, Task,
    UpdateAutomationRuleRequest,
};
use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::{internal, now, write_error};

const COLS: &str = "id, project_id, name, enabled, trigger_type, trigger_config, action_type, action_config, created_at, updated_at";

fn row_to_rule(row: &rusqlite::Row) -> rusqlite::Result<AutomationRule> {
    Ok(AutomationRule {
        id: row.get(0)?,
        project_id: row.get(1)?,
        name: row.get(2)?,
        enabled: row.get::<_, i64>(3)? != 0,
        trigger_type: row.get(4)?,
        trigger_config: serde_json::from_str(&row.get::<_, String>(5)?)
            .unwrap_or(serde_json::json!({})),
        action_type: row.get(6)?,
        action_config: serde_json::from_str(&row.get::<_, String>(7)?)
            .unwrap_or(serde_json::json!({})),
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
    })
}

const TRIGGERS: &[&str] = &[
    "status_change",
    "task_created",
    "due_approaching",
    "schedule",
];
const ACTIONS: &[&str] = &[
    "move_status",
    "set_assignee",
    "add_label",
    "notify",
    "create_task",
];

fn validate(request_trigger: &str, request_action: &str) -> Result<()> {
    if !TRIGGERS.contains(&request_trigger) {
        return Err(AppError::BadRequest(format!(
            "unknown trigger type '{request_trigger}'; expected one of: {}",
            TRIGGERS.join(", ")
        )));
    }
    if !ACTIONS.contains(&request_action) {
        return Err(AppError::BadRequest(format!(
            "unknown action type '{request_action}'; expected one of: {}",
            ACTIONS.join(", ")
        )));
    }
    Ok(())
}

pub fn create_rule(
    conn: &Connection,
    request: &CreateAutomationRuleRequest,
) -> Result<AutomationRule> {
    validate(&request.trigger_type, &request.action_type)?;
    if request.name.trim().is_empty() {
        return Err(AppError::BadRequest("rule name is required".into()));
    }
    // A schedule trigger creates work on a timer; any other action makes no sense.
    if request.trigger_type == "schedule" && request.action_type != "create_task" {
        return Err(AppError::BadRequest(
            "schedule rules must use the create_task action".into(),
        ));
    }
    let timestamp = now();
    let rule = AutomationRule {
        id: Uuid::new_v4().to_string(),
        project_id: request.project_id.clone(),
        name: request.name.trim().to_string(),
        enabled: true,
        trigger_type: request.trigger_type.clone(),
        trigger_config: request.trigger_config.clone(),
        action_type: request.action_type.clone(),
        action_config: request.action_config.clone(),
        created_at: timestamp.clone(),
        updated_at: timestamp,
    };
    conn.execute(
        &format!(
            "INSERT INTO automation_rules ({COLS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"
        ),
        params![
            rule.id,
            rule.project_id,
            rule.name,
            i64::from(rule.enabled),
            rule.trigger_type,
            serde_json::to_string(&rule.trigger_config).unwrap_or_else(|_| "{}".into()),
            rule.action_type,
            serde_json::to_string(&rule.action_config).unwrap_or_else(|_| "{}".into()),
            rule.created_at,
            rule.updated_at
        ],
    )
    .map_err(|error| write_error("create automation rule", error))?;
    Ok(rule)
}

pub fn list_rules(conn: &Connection, project_id: &str) -> Result<Vec<AutomationRule>> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT {COLS} FROM automation_rules WHERE project_id = ?1 ORDER BY created_at"
        ))
        .map_err(|error| internal("prepare automation rules", error))?;
    let rows = statement
        .query_map(params![project_id], row_to_rule)
        .map_err(|error| internal("query automation rules", error))?;
    let mut rules = Vec::new();
    for row in rows {
        rules.push(row.map_err(|error| internal("read automation rules", error))?);
    }
    Ok(rules)
}

pub fn update_rule(
    conn: &Connection,
    id: &str,
    request: &UpdateAutomationRuleRequest,
) -> Result<Option<AutomationRule>> {
    let Some(mut rule) = get_rule(conn, id)? else {
        return Ok(None);
    };
    if let Some(name) = &request.name {
        rule.name = name.trim().to_string();
    }
    if let Some(enabled) = request.enabled {
        rule.enabled = enabled;
    }
    if let Some(config) = &request.trigger_config {
        rule.trigger_config = config.clone();
    }
    if let Some(config) = &request.action_config {
        rule.action_config = config.clone();
    }
    rule.updated_at = now();
    conn.execute(
        "UPDATE automation_rules SET name = ?2, enabled = ?3, trigger_config = ?4, action_config = ?5, updated_at = ?6 WHERE id = ?1",
        params![
            rule.id,
            rule.name,
            i64::from(rule.enabled),
            serde_json::to_string(&rule.trigger_config).unwrap_or_else(|_| "{}".into()),
            serde_json::to_string(&rule.action_config).unwrap_or_else(|_| "{}".into()),
            rule.updated_at
        ],
    )
    .map_err(|error| write_error("update automation rule", error))?;
    Ok(Some(rule))
}

pub fn delete_rule(conn: &Connection, id: &str) -> Result<bool> {
    let count = conn
        .execute("DELETE FROM automation_rules WHERE id = ?1", params![id])
        .map_err(|error| write_error("delete automation rule", error))?;
    Ok(count > 0)
}

fn get_rule(conn: &Connection, id: &str) -> Result<Option<AutomationRule>> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT {COLS} FROM automation_rules WHERE id = ?1"
        ))
        .map_err(|error| internal("prepare automation rule", error))?;
    let mut rows = statement
        .query_map(params![id], row_to_rule)
        .map_err(|error| internal("query automation rule", error))?;
    match rows.next() {
        Some(Ok(rule)) => Ok(Some(rule)),
        Some(Err(error)) => Err(internal("read automation rule", error)),
        None => Ok(None),
    }
}

fn log_firing(conn: &Connection, rule_id: &str, task_id: Option<&str>, detail: &str) {
    let _ = conn.execute(
        "INSERT INTO automation_log (id, rule_id, task_id, fired_at, detail) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![Uuid::new_v4().to_string(), rule_id, task_id, now(), detail],
    );
}

pub fn already_fired_for(conn: &Connection, rule_id: &str, task_id: &str) -> Result<bool> {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM automation_log WHERE rule_id = ?1 AND task_id = ?2",
            params![rule_id, task_id],
            |row| row.get(0),
        )
        .map_err(|error| internal("check automation log", error))?;
    Ok(count > 0)
}

/// Applies one rule's action to a task. Returns a human-readable detail line.
fn apply_action(
    conn: &Connection,
    workspace_id: &str,
    rule: &AutomationRule,
    task: &Task,
) -> Result<String> {
    match rule.action_type.as_str() {
        "move_status" => {
            let status = rule
                .action_config
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("done");
            crate::tasks::update_task(
                conn,
                &task.id,
                &pm_core::UpdateTaskRequest {
                    status: Some(status.to_string()),
                    ..empty_update()
                },
            )?;
            Ok(format!("moved to {status}"))
        }
        "set_assignee" => {
            let assignee = rule
                .action_config
                .get("assignee_id")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            crate::tasks::update_task(
                conn,
                &task.id,
                &pm_core::UpdateTaskRequest {
                    assignee_id: Some(assignee.clone()),
                    ..empty_update()
                },
            )?;
            Ok(format!(
                "assigned to {}",
                assignee.as_deref().unwrap_or("nobody")
            ))
        }
        "add_label" => {
            let label_id = rule
                .action_config
                .get("label_id")
                .and_then(|v| v.as_str())
                .unwrap_or_default();
            conn.execute(
                "INSERT OR IGNORE INTO task_labels (task_id, label_id) VALUES (?1, ?2)",
                params![task.id, label_id],
            )
            .map_err(|error| write_error("automation add label", error))?;
            Ok("label added".to_string())
        }
        "notify" => {
            let message = rule
                .action_config
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("automation fired");
            crate::notifications::notify_task_participants(
                conn,
                &task.id,
                &format!("automation: {}", rule.name),
                message,
            )?;
            Ok("participants notified".to_string())
        }
        "create_task" => {
            let title = rule
                .action_config
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("Scheduled task");
            let status = rule
                .action_config
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("backlog");
            crate::tasks::create_task(
                conn,
                &pm_core::CreateTaskRequest {
                    project_id: rule.project_id.clone(),
                    title: title.to_string(),
                    description: rule
                        .action_config
                        .get("description")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                    status: status.to_string(),
                    priority: rule
                        .action_config
                        .get("priority")
                        .and_then(|v| v.as_str())
                        .unwrap_or("medium")
                        .to_string(),
                    kind: "task".to_string(),
                    sprint_id: None,
                    parent_id: None,
                    assignee_id: rule
                        .action_config
                        .get("assignee_id")
                        .and_then(|v| v.as_str())
                        .map(str::to_string),
                    reporter_id: None,
                    estimate: 0.0,
                    start_date: None,
                    due_date: None,
                    labels: vec![],
                    recurrence: "none".to_string(),
                },
            )?;
            let _ = workspace_id;
            Ok(format!("created '{title}'"))
        }
        other => Err(AppError::Internal(format!("unknown action '{other}'"))),
    }
}

fn empty_update() -> pm_core::UpdateTaskRequest {
    serde_json::from_value(serde_json::json!({}))
        .unwrap_or_else(|_| unreachable!("empty update deserializes"))
}

/// Evaluates event-triggered rules (`status_change`, `task_created`) against
/// one task after a mutation. Called from handlers after the write succeeds.
pub fn evaluate_task_event(
    conn: &Connection,
    workspace_id: &str,
    task: &Task,
    event: &str,
) -> Result<()> {
    let rules = list_rules(conn, &task.project_id)?;
    for rule in rules.into_iter().filter(|rule| rule.enabled) {
        let matches = match (rule.trigger_type.as_str(), event) {
            ("status_change", "status_change") => {
                let target = rule
                    .trigger_config
                    .get("to")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                !target.is_empty() && task.status == target
            }
            ("task_created", "task_created") => true,
            _ => false,
        };
        if !matches || already_fired_for(conn, &rule.id, &task.id)? {
            continue;
        }
        match apply_action(conn, workspace_id, &rule, task) {
            Ok(detail) => log_firing(conn, &rule.id, Some(&task.id), &detail),
            Err(error) => log_firing(conn, &rule.id, Some(&task.id), &format!("error: {error}")),
        }
    }
    Ok(())
}

/// Periodic pass for time-based rules: `due_approaching` scans open tasks
/// inside the configured horizon, `schedule` creates the day's task at most
/// once per rule per day.
pub fn run_scheduled(conn: &Connection, workspace_id: &str) -> Result<()> {
    let mut statement = conn
        .prepare(&format!(
            "SELECT {COLS} FROM automation_rules WHERE enabled = 1 AND trigger_type IN ('due_approaching', 'schedule')"
        ))
        .map_err(|error| internal("prepare scheduled rules", error))?;
    let rows = statement
        .query_map([], row_to_rule)
        .map_err(|error| internal("query scheduled rules", error))?;
    let mut rules = Vec::new();
    for row in rows {
        rules.push(row.map_err(|error| internal("read scheduled rules", error))?);
    }

    for rule in rules {
        match rule.trigger_type.as_str() {
            "due_approaching" => {
                let days = rule
                    .trigger_config
                    .get("days")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(1);
                let mut task_statement = conn
                    .prepare(
                        "SELECT id FROM tasks
                         WHERE project_id = ?1 AND due_date IS NOT NULL
                           AND status NOT IN ('done', 'cancelled')
                           AND date(due_date) <= date('now', '+' || ?2 || ' days')",
                    )
                    .map_err(|error| internal("prepare due scan", error))?;
                let ids = task_statement
                    .query_map(params![rule.project_id, days], |row| {
                        row.get::<_, String>(0)
                    })
                    .map_err(|error| internal("query due scan", error))?
                    .filter_map(std::result::Result::ok)
                    .collect::<Vec<_>>();
                for task_id in ids {
                    if already_fired_for(conn, &rule.id, &task_id)? {
                        continue;
                    }
                    if let Some(task) = crate::tasks::get_task(conn, &task_id)? {
                        match apply_action(conn, workspace_id, &rule, &task) {
                            Ok(detail) => log_firing(conn, &rule.id, Some(&task_id), &detail),
                            Err(error) => log_firing(
                                conn,
                                &rule.id,
                                Some(&task_id),
                                &format!("error: {error}"),
                            ),
                        }
                    }
                }
            }
            "schedule" => {
                // Fire at most once per day; weekly rules additionally check the weekday.
                let kind = rule
                    .trigger_config
                    .get("kind")
                    .and_then(|v| v.as_str())
                    .unwrap_or("daily");
                if kind == "weekly" {
                    let weekday = rule
                        .trigger_config
                        .get("weekday")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(1);
                    let today: i64 = conn
                        .query_row("SELECT CAST(strftime('%w', 'now') AS INTEGER)", [], |row| {
                            row.get(0)
                        })
                        .unwrap_or(-1);
                    // SQLite %w: 0=Sunday..6=Saturday; config uses 1=Monday..7=Sunday
                    let today_iso = if today == 0 { 7 } else { today };
                    if today_iso != weekday {
                        continue;
                    }
                }
                let fired_today: i64 = conn
                    .query_row(
                        "SELECT COUNT(*) FROM automation_log WHERE rule_id = ?1 AND date(fired_at) = date('now')",
                        params![rule.id],
                        |row| row.get(0),
                    )
                    .unwrap_or(0);
                if fired_today > 0 {
                    continue;
                }
                // The action is always create_task for schedules; a throwaway
                // task shell carries no data into the action.
                let shell = Task {
                    id: String::new(),
                    project_id: rule.project_id.clone(),
                    sprint_id: None,
                    parent_id: None,
                    title: String::new(),
                    description: String::new(),
                    status: "backlog".into(),
                    priority: "medium".into(),
                    kind: "task".into(),
                    assignee_id: None,
                    reporter_id: None,
                    estimate: 0.0,
                    position: 0,
                    start_date: None,
                    due_date: None,
                    labels: vec![],
                    recurrence: "none".into(),
                    recurrence_of: None,
                    cover_color: None,
                    vote_count: 0,
                    voter_ids: vec![],
                    checklist_progress: None,
                    created_at: now(),
                    updated_at: now(),
                    completed_at: None,
                };
                match apply_action(conn, workspace_id, &rule, &shell) {
                    Ok(detail) => log_firing(conn, &rule.id, None, &detail),
                    Err(error) => log_firing(conn, &rule.id, None, &format!("error: {error}")),
                }
            }
            _ => {}
        }
    }
    Ok(())
}
