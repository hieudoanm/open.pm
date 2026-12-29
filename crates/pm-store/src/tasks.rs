use pm_core::{
    Comment, CreateCommentRequest, CreateTaskRequest, Result, Task, TaskListQuery,
    UpdateTaskRequest,
};
use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::{internal, now, write_error};

pub const FACTORY_STATUSES: [&str; 4] = ["backlog", "dev", "test", "release"];

/// Canonicalizes the software-factory workflow. Legacy OpenPM statuses and
/// common imported aliases are accepted so existing exports and integrations
/// converge onto the four factory columns instead of failing outright.
pub fn normalize_status(value: &str) -> Result<String> {
    let normalized = value.trim().to_lowercase().replace([' ', '-'], "_");
    match normalized.as_str() {
        "backlog" | "todo" | "to_do" | "triaged" => Ok("backlog".into()),
        "dev" | "development" | "in_progress" | "doing" | "implementing" => Ok("dev".into()),
        "test" | "testing" | "qa" | "in_review" | "review" | "verifying" => Ok("test".into()),
        "release" | "released" | "done" | "complete" | "completed" | "closed" | "cancelled"
        | "canceled" => Ok("release".into()),
        _ => Err(pm_core::AppError::BadRequest(format!(
            "status must be one of: {}; legacy statuses are converted automatically",
            FACTORY_STATUSES.join(", ")
        ))),
    }
}

pub fn is_terminal_status(status: &str) -> bool {
    status == "release"
}

const COLS: &str = "id, project_id, sprint_id, parent_id, title, description, status, priority, kind, assignee_id, reporter_id, estimate, position, start_date, due_date, recurrence, recurrence_of, created_at, updated_at, completed_at, cover_color";

fn row_to_task(row: &rusqlite::Row) -> rusqlite::Result<Task> {
    Ok(Task {
        id: row.get(0)?,
        project_id: row.get(1)?,
        sprint_id: row.get(2)?,
        parent_id: row.get(3)?,
        title: row.get(4)?,
        description: row.get(5)?,
        status: row.get(6)?,
        priority: row.get(7)?,
        kind: row.get(8)?,
        assignee_id: row.get(9)?,
        reporter_id: row.get(10)?,
        estimate: row.get(11)?,
        position: row.get(12)?,
        start_date: row.get(13)?,
        due_date: row.get(14)?,
        labels: Vec::new(),
        recurrence: row.get(15)?,
        recurrence_of: row.get(16)?,
        created_at: row.get(17)?,
        updated_at: row.get(18)?,
        completed_at: row.get(19)?,
        cover_color: row.get(20)?,
        vote_count: 0,
        voter_ids: Vec::new(),
        checklist_progress: None,
    })
}

fn completion_timestamp(status: &str, current: Option<String>) -> Option<String> {
    if is_terminal_status(status) {
        current.or_else(|| Some(now()))
    } else {
        None
    }
}

fn attach_labels(conn: &Connection, tasks: &mut [Task]) -> Result<()> {
    for task in tasks {
        let mut statement = conn
            .prepare("SELECT label_id FROM task_labels WHERE task_id = ?1 ORDER BY label_id")
            .map_err(|error| internal("prepare task labels", error))?;
        let rows = statement
            .query_map(params![task.id], |row| row.get::<_, String>(0))
            .map_err(|error| internal("query task labels", error))?;
        for row in rows {
            task.labels
                .push(row.map_err(|error| internal("read task labels", error))?);
        }
    }
    Ok(())
}

fn replace_task_labels(conn: &Connection, task_id: &str, labels: &[String]) -> Result<()> {
    conn.execute(
        "DELETE FROM task_labels WHERE task_id = ?1",
        params![task_id],
    )
    .map_err(|error| write_error("clear task labels", error))?;
    for label_id in labels {
        conn.execute(
            "INSERT OR IGNORE INTO task_labels (task_id, label_id) VALUES (?1, ?2)",
            params![task_id, label_id],
        )
        .map_err(|error| write_error("assign task label", error))?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn insert_task(conn: &Connection, task: &Task) -> Result<()> {
    conn.execute(
        "INSERT INTO tasks (id, project_id, sprint_id, parent_id, title, description, status, priority, kind,
         assignee_id, reporter_id, estimate, position, start_date, due_date, recurrence, recurrence_of, created_at, updated_at, completed_at, cover_color)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)",
        params![
            task.id,
            task.project_id,
            task.sprint_id,
            task.parent_id,
            task.title,
            task.description,
            task.status,
            task.priority,
            task.kind,
            task.assignee_id,
            task.reporter_id,
            task.estimate,
            task.position,
            task.start_date,
            task.due_date,
            task.recurrence,
            task.recurrence_of,
            task.created_at,
            task.updated_at,
            task.completed_at,
            task.cover_color
        ],
    )
    .map_err(|error| write_error("create task", error))?;
    Ok(())
}

pub fn create_task(conn: &Connection, request: &CreateTaskRequest) -> Result<Task> {
    if request.project_id.trim().is_empty() || request.title.trim().is_empty() {
        return Err(pm_core::AppError::BadRequest(
            "task project and title are required".into(),
        ));
    }
    let status = normalize_status(&request.status)?;
    let timestamp = now();
    let position: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM tasks WHERE project_id = ?1 AND status = ?2",
            params![request.project_id, status],
            |row| row.get(0),
        )
        .map_err(|error| internal("next task position", error))?;
    let mut task = Task {
        id: Uuid::new_v4().to_string(),
        project_id: request.project_id.clone(),
        sprint_id: request.sprint_id.clone(),
        parent_id: request.parent_id.clone(),
        title: request.title.trim().to_string(),
        description: request.description.trim().to_string(),
        status,
        priority: request.priority.clone(),
        kind: request.kind.clone(),
        assignee_id: request.assignee_id.clone(),
        reporter_id: request.reporter_id.clone(),
        estimate: request.estimate.max(0.0),
        position,
        start_date: request.start_date.clone(),
        due_date: request.due_date.clone(),
        labels: request.labels.clone(),
        recurrence: normalize_recurrence(&request.recurrence),
        recurrence_of: None,
        cover_color: None,
        vote_count: 0,
        voter_ids: Vec::new(),
        checklist_progress: None,
        created_at: timestamp.clone(),
        updated_at: timestamp,
        completed_at: None,
    };
    task.completed_at = completion_timestamp(&task.status, None);
    insert_task(conn, &task)?;
    replace_task_labels(conn, &task.id, &request.labels)?;
    Ok(task)
}

pub fn get_task(conn: &Connection, id: &str) -> Result<Option<Task>> {
    let mut statement = conn
        .prepare(&format!("SELECT {COLS} FROM tasks WHERE id = ?1"))
        .map_err(|error| internal("prepare task", error))?;
    let mut rows = statement
        .query_map(params![id], row_to_task)
        .map_err(|error| internal("query task", error))?;
    let task = match rows.next() {
        Some(Ok(task)) => task,
        Some(Err(error)) => return Err(internal("read task", error)),
        None => return Ok(None),
    };
    let mut tasks = vec![task];
    attach_labels(conn, &mut tasks)?;
    enrich_tasks(conn, &mut tasks)?;
    Ok(tasks.into_iter().next())
}

pub fn list_tasks(
    conn: &Connection,
    workspace_id: &str,
    query: &TaskListQuery,
) -> Result<Vec<Task>> {
    let search = query.search.clone().unwrap_or_default();
    let limit = query.limit.unwrap_or(500).clamp(1, 500);
    let cursor = query.cursor.clone().unwrap_or_default();
    let status = query.status.as_deref().map(normalize_status).transpose()?;
    let mut statement = conn
        .prepare(&format!(
            "SELECT {COLS} FROM tasks
             WHERE project_id IN (SELECT id FROM projects WHERE workspace_id = ?7)
               AND (?1 IS NULL OR project_id = ?1)
               AND (?2 IS NULL OR status = ?2)
               AND (?3 IS NULL OR assignee_id = ?3)
               AND (?4 IS NULL OR sprint_id = ?4)
               AND (?5 = '' OR lower(title || ' ' || description) LIKE '%' || lower(?5) || '%')
               AND (?8 = '' OR id > ?8)
             ORDER BY id
             LIMIT ?6"
        ))
        .map_err(|error| internal("prepare tasks", error))?;
    let rows = statement
        .query_map(
            params![
                query.project_id,
                status,
                query.assignee_id,
                query.sprint_id,
                search,
                limit,
                workspace_id,
                cursor,
            ],
            row_to_task,
        )
        .map_err(|error| internal("query tasks", error))?;
    let mut tasks = Vec::new();
    for row in rows {
        tasks.push(row.map_err(|error| internal("read tasks", error))?);
    }
    attach_labels(conn, &mut tasks)?;
    enrich_tasks(conn, &mut tasks)?;
    Ok(tasks)
}

pub(crate) fn has_active_factory_lease(conn: &Connection, task_id: &str) -> Result<bool> {
    let leased: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM factory_runs WHERE task_id = ?1 AND status = 'active'",
            params![task_id],
            |row| row.get(0),
        )
        .map_err(|error| internal("check active factory lease", error))?;
    Ok(leased > 0)
}

/// Validates project workflow rules against an incoming status transition.
/// Rules are opt-in per project: `require_assignee_to_start` blocks moving
/// unassigned work into dev, and `block_release_with_open_blockers` prevents
/// release while any blocking dependency is unfinished. The pre-factory
/// `block_done_with_open_blockers` key remains a supported alias.
fn enforce_workflow_rules(
    conn: &Connection,
    task: &Task,
    new_status: &str,
    old_status: &str,
    enforce_factory_lease: bool,
) -> Result<()> {
    if new_status == old_status {
        return Ok(());
    }
    if enforce_factory_lease && has_active_factory_lease(conn, &task.id)? {
        return Err(pm_core::AppError::Conflict(
            "task is under an active factory lease; use factory advance, fail or requeue".into(),
        ));
    }
    let rules_raw: Option<String> = conn
        .query_row(
            "SELECT workflow_rules FROM projects WHERE id = ?1",
            params![task.project_id],
            |row| row.get(0),
        )
        .ok();
    let Some(rules_raw) = rules_raw else {
        return Ok(());
    };
    let rules: serde_json::Value =
        serde_json::from_str(&rules_raw).unwrap_or(serde_json::json!({}));
    if new_status == "dev"
        && rules
            .get("require_assignee_to_start")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
        && task.assignee_id.is_none()
    {
        return Err(pm_core::AppError::BadRequest(
            "workflow rule: an assignee is required before work can start".into(),
        ));
    }
    let block_release = rules
        .get("block_release_with_open_blockers")
        .or_else(|| rules.get("block_done_with_open_blockers"))
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    if new_status == "release" && block_release {
        let open_blockers: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM task_dependencies d
                 JOIN tasks b ON b.id = d.blocker_id
                 WHERE d.blocked_id = ?1 AND b.status != 'release'",
                params![task.id],
                |row| row.get(0),
            )
            .map_err(|error| internal("check open blockers", error))?;
        if open_blockers > 0 {
            return Err(pm_core::AppError::Conflict(format!(
                "workflow rule: {open_blockers} blocking task(s) are still open"
            )));
        }
    }
    Ok(())
}

pub fn update_task(
    conn: &Connection,
    id: &str,
    request: &UpdateTaskRequest,
) -> Result<Option<Task>> {
    let Some(mut task) = get_task(conn, id)? else {
        return Ok(None);
    };
    let original_status = task.status.clone();
    if request
        .project_id
        .as_ref()
        .is_some_and(|project_id| *project_id != task.project_id)
        && has_active_factory_lease(conn, &task.id)?
    {
        return Err(pm_core::AppError::Conflict(
            "task is under an active factory lease; finish or requeue the run before moving projects".into(),
        ));
    }
    if let Some(value) = &request.project_id {
        task.project_id = value.clone();
    }
    if let Some(value) = &request.title {
        if value.trim().is_empty() {
            return Err(pm_core::AppError::BadRequest(
                "task title cannot be empty".into(),
            ));
        }
        task.title = value.trim().to_string();
    }
    if let Some(value) = &request.description {
        task.description = value.trim().to_string();
    }
    if let Some(value) = &request.status {
        task.status = normalize_status(value)?;
    }
    if let Some(value) = &request.priority {
        task.priority = value.clone();
    }
    if let Some(value) = &request.kind {
        task.kind = value.clone();
    }
    if let Some(value) = &request.sprint_id {
        task.sprint_id = value.clone();
    }
    if let Some(value) = &request.parent_id {
        task.parent_id = value.clone();
    }
    if let Some(value) = &request.assignee_id {
        task.assignee_id = value.clone();
    }
    if let Some(value) = &request.reporter_id {
        task.reporter_id = value.clone();
    }
    if let Some(value) = request.estimate {
        task.estimate = value.max(0.0);
    }
    if let Some(value) = request.position {
        task.position = value;
    }
    if let Some(value) = &request.start_date {
        task.start_date = value.clone();
    }
    if let Some(value) = &request.due_date {
        task.due_date = value.clone();
    }
    if let Some(value) = &request.recurrence {
        task.recurrence = normalize_recurrence(value);
    }
    if let Some(value) = &request.cover_color {
        task.cover_color = value.clone();
    }
    // Validate the transition against the pre-update snapshot captured before mutation.
    enforce_workflow_rules(conn, &task, &task.status, &original_status, true)?;
    task.completed_at = completion_timestamp(&task.status, task.completed_at);
    task.updated_at = now();
    conn.execute(
        "UPDATE tasks SET project_id = ?2, sprint_id = ?3, parent_id = ?4, title = ?5, description = ?6,
         status = ?7, priority = ?8, kind = ?9, assignee_id = ?10, reporter_id = ?11, estimate = ?12,
         position = ?13, start_date = ?14, due_date = ?15, updated_at = ?16, completed_at = ?17, recurrence = ?18, cover_color = ?19 WHERE id = ?1",
        params![
            task.id,
            task.project_id,
            task.sprint_id,
            task.parent_id,
            task.title,
            task.description,
            task.status,
            task.priority,
            task.kind,
            task.assignee_id,
            task.reporter_id,
            task.estimate,
            task.position,
            task.start_date,
            task.due_date,
            task.updated_at,
            task.completed_at,
            task.recurrence,
            task.cover_color
        ],
    )
    .map_err(|error| write_error("update task", error))?;
    if let Some(labels) = &request.labels {
        replace_task_labels(conn, &task.id, labels)?;
        task.labels = labels.clone();
    }
    Ok(Some(task))
}

pub fn move_task(conn: &Connection, id: &str, status: &str, position: i64) -> Result<Option<Task>> {
    move_task_with_lease_control(conn, id, status, position, true)
}

pub(crate) fn move_task_with_lease_control(
    conn: &Connection,
    id: &str,
    status: &str,
    position: i64,
    enforce_factory_lease: bool,
) -> Result<Option<Task>> {
    let Some(mut task) = get_task(conn, id)? else {
        return Ok(None);
    };
    let status = normalize_status(status)?;
    enforce_workflow_rules(
        conn,
        &task,
        &status,
        &task.status.clone(),
        enforce_factory_lease,
    )?;
    task.status = status.clone();
    task.position = position.max(0);
    task.completed_at = completion_timestamp(&status, task.completed_at);
    task.updated_at = now();
    conn.execute(
        "UPDATE tasks SET status = ?2, position = ?3, updated_at = ?4, completed_at = ?5 WHERE id = ?1",
        params![
            task.id,
            task.status,
            task.position,
            task.updated_at,
            task.completed_at
        ],
    )
    .map_err(|error| write_error("move task", error))?;
    Ok(Some(task))
}

pub fn delete_task(conn: &Connection, id: &str) -> Result<bool> {
    let count = conn
        .execute("DELETE FROM tasks WHERE id = ?1", params![id])
        .map_err(|error| write_error("delete task", error))?;
    Ok(count > 0)
}

pub fn create_comment(
    conn: &Connection,
    task_id: &str,
    request: &CreateCommentRequest,
) -> Result<Comment> {
    if request.body.trim().is_empty() {
        return Err(pm_core::AppError::BadRequest(
            "comment body is required".into(),
        ));
    }
    let comment = Comment {
        id: Uuid::new_v4().to_string(),
        task_id: task_id.to_string(),
        author_id: request.author_id.clone(),
        body: request.body.trim().to_string(),
        created_at: now(),
        updated_at: None,
    };
    conn.execute(
        "INSERT INTO comments (id, task_id, author_id, body, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            comment.id,
            comment.task_id,
            comment.author_id,
            comment.body,
            comment.created_at
        ],
    )
    .map_err(|error| write_error("create comment", error))?;
    Ok(comment)
}

pub fn list_comments(conn: &Connection, task_id: &str) -> Result<Vec<Comment>> {
    let mut statement = conn
        .prepare(
            "SELECT id, task_id, author_id, body, created_at, updated_at FROM comments
             WHERE task_id = ?1 ORDER BY created_at",
        )
        .map_err(|error| internal("prepare comments", error))?;
    let rows = statement
        .query_map(params![task_id], |row| {
            Ok(Comment {
                id: row.get(0)?,
                task_id: row.get(1)?,
                author_id: row.get(2)?,
                body: row.get(3)?,
                created_at: row.get(4)?,
                updated_at: row.get(5)?,
            })
        })
        .map_err(|error| internal("query comments", error))?;
    let mut comments = Vec::new();
    for row in rows {
        comments.push(row.map_err(|error| internal("read comments", error))?);
    }
    Ok(comments)
}

pub fn get_comment(conn: &Connection, id: &str) -> Result<Option<Comment>> {
    let mut statement = conn
        .prepare("SELECT id, task_id, author_id, body, created_at, updated_at FROM comments WHERE id = ?1")
        .map_err(|error| internal("prepare comment", error))?;
    let mut rows = statement
        .query_map(params![id], |row| {
            Ok(Comment {
                id: row.get(0)?,
                task_id: row.get(1)?,
                author_id: row.get(2)?,
                body: row.get(3)?,
                created_at: row.get(4)?,
                updated_at: row.get(5)?,
            })
        })
        .map_err(|error| internal("query comment", error))?;
    match rows.next() {
        Some(Ok(comment)) => Ok(Some(comment)),
        Some(Err(error)) => Err(internal("read comment", error)),
        None => Ok(None),
    }
}

pub fn delete_comment(conn: &Connection, id: &str) -> Result<bool> {
    let count = conn
        .execute("DELETE FROM comments WHERE id = ?1", params![id])
        .map_err(|error| write_error("delete comment", error))?;
    Ok(count > 0)
}

pub const RECURRENCE_KINDS: [&str; 4] = ["none", "daily", "weekly", "monthly"];

fn normalize_recurrence(value: &str) -> String {
    let trimmed = value.trim();
    if RECURRENCE_KINDS.contains(&trimmed) {
        trimmed.to_string()
    } else {
        "none".to_string()
    }
}

pub fn update_comment(conn: &Connection, id: &str, body: &str) -> Result<Option<Comment>> {
    if body.trim().is_empty() {
        return Err(pm_core::AppError::BadRequest(
            "comment body is required".into(),
        ));
    }
    let Some(mut comment) = get_comment(conn, id)? else {
        return Ok(None);
    };
    comment.body = body.trim().to_string();
    comment.updated_at = Some(now());
    conn.execute(
        "UPDATE comments SET body = ?2, updated_at = ?3 WHERE id = ?1",
        params![comment.id, comment.body, comment.updated_at],
    )
    .map_err(|error| write_error("update comment", error))?;
    Ok(Some(comment))
}

/// Creates the next instance of a recurring task when one completes. The new
/// task starts in the backlog with dates shifted by the recurrence interval.
pub fn spawn_recurrence(conn: &Connection, completed: &Task) -> Result<Option<Task>> {
    if completed.recurrence == "none" || !is_terminal_status(&completed.status) {
        return Ok(None);
    }
    let shift = |date: &Option<String>| -> Option<String> {
        let raw = date.as_ref()?;
        let parsed = chrono::NaiveDate::parse_from_str(raw, "%Y-%m-%d").ok()?;
        let next = match completed.recurrence.as_str() {
            "daily" => parsed + chrono::Duration::days(1),
            "weekly" => parsed + chrono::Duration::weeks(1),
            "monthly" => parsed.checked_add_months(chrono::Months::new(1))?,
            _ => return None,
        };
        Some(next.format("%Y-%m-%d").to_string())
    };
    let request = CreateTaskRequest {
        project_id: completed.project_id.clone(),
        title: completed.title.clone(),
        description: completed.description.clone(),
        status: "backlog".into(),
        priority: completed.priority.clone(),
        kind: completed.kind.clone(),
        sprint_id: completed.sprint_id.clone(),
        parent_id: completed.parent_id.clone(),
        assignee_id: completed.assignee_id.clone(),
        reporter_id: completed.reporter_id.clone(),
        estimate: completed.estimate,
        start_date: shift(&completed.start_date),
        due_date: shift(&completed.due_date),
        labels: completed.labels.clone(),
        recurrence: completed.recurrence.clone(),
    };
    let mut task = create_task(conn, &request)?;
    task.recurrence_of = Some(
        completed
            .recurrence_of
            .clone()
            .unwrap_or(completed.id.clone()),
    );
    conn.execute(
        "UPDATE tasks SET recurrence_of = ?2 WHERE id = ?1",
        params![task.id, task.recurrence_of],
    )
    .map_err(|error| write_error("link recurrence", error))?;
    Ok(Some(task))
}

/// Deep-copies a task into the same project: labels, checklists and checklist
/// items come along; votes, watchers, comments and dependencies do not —
/// copies start their own social life.
pub fn duplicate_task(conn: &Connection, id: &str) -> Result<Option<Task>> {
    let Some(source) = get_task(conn, id)? else {
        return Ok(None);
    };
    let copy = create_task(
        conn,
        &CreateTaskRequest {
            project_id: source.project_id.clone(),
            title: format!("{} (copy)", source.title),
            description: source.description.clone(),
            status: source.status.clone(),
            priority: source.priority.clone(),
            kind: source.kind.clone(),
            sprint_id: source.sprint_id.clone(),
            parent_id: source.parent_id.clone(),
            assignee_id: source.assignee_id.clone(),
            reporter_id: source.reporter_id.clone(),
            estimate: source.estimate,
            start_date: source.start_date.clone(),
            due_date: source.due_date.clone(),
            labels: source.labels.clone(),
            recurrence: source.recurrence.clone(),
        },
    )?;
    for checklist in crate::checklists::list_checklists(conn, &source.id)? {
        let new_checklist = crate::checklists::create_checklist(conn, &copy.id, &checklist.title)?;
        for item in checklist.items {
            let new_item = crate::checklists::add_item(conn, &new_checklist.id, &item.title)?;
            if item.done {
                crate::checklists::update_item(conn, &new_item.id, None, Some(true))?;
            }
        }
    }
    Ok(Some(copy))
}

/// Decorates listed tasks with vote tallies and checklist progress so board
/// and table views render badges without per-card round trips.
pub fn enrich_tasks(conn: &Connection, tasks: &mut [Task]) -> Result<()> {
    let ids: Vec<String> = tasks.iter().map(|task| task.id.clone()).collect();
    let votes = crate::votes::counts_for_tasks(conn, &ids)?;
    let progress = crate::checklists::progress_for_tasks(conn, &ids)?;
    for task in tasks {
        if let Some((count, voters)) = votes.get(&task.id) {
            task.vote_count = *count;
            task.voter_ids = voters.clone();
        }
        task.checklist_progress = progress.get(&task.id).copied();
    }
    Ok(())
}
