use pm_core::{
    Comment, CreateCommentRequest, CreateTaskRequest, Result, Task, TaskListQuery,
    UpdateTaskRequest,
};
use rusqlite::{Connection, params};
use uuid::Uuid;

use crate::{internal, now, write_error};

const COLS: &str = "id, project_id, sprint_id, parent_id, title, description, status, priority, kind, assignee_id, reporter_id, estimate, position, start_date, due_date, created_at, updated_at, completed_at";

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
        created_at: row.get(15)?,
        updated_at: row.get(16)?,
        completed_at: row.get(17)?,
    })
}

fn completion_timestamp(status: &str, current: Option<String>) -> Option<String> {
    if matches!(status, "done" | "cancelled") {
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
         assignee_id, reporter_id, estimate, position, start_date, due_date, created_at, updated_at, completed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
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
            task.created_at,
            task.updated_at,
            task.completed_at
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
    let timestamp = now();
    let position: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM tasks WHERE project_id = ?1 AND status = ?2",
            params![request.project_id, request.status],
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
        status: request.status.clone(),
        priority: request.priority.clone(),
        kind: request.kind.clone(),
        assignee_id: request.assignee_id.clone(),
        reporter_id: request.reporter_id.clone(),
        estimate: request.estimate.max(0.0),
        position,
        start_date: request.start_date.clone(),
        due_date: request.due_date.clone(),
        labels: request.labels.clone(),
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
    Ok(tasks.into_iter().next())
}

pub fn list_tasks(conn: &Connection, query: &TaskListQuery) -> Result<Vec<Task>> {
    let search = query.search.clone().unwrap_or_default();
    let mut statement = conn
        .prepare(&format!(
            "SELECT {COLS} FROM tasks
             WHERE (?1 IS NULL OR project_id = ?1)
               AND (?2 IS NULL OR status = ?2)
               AND (?3 IS NULL OR assignee_id = ?3)
               AND (?4 IS NULL OR sprint_id = ?4)
               AND (?5 = '' OR lower(title || ' ' || description) LIKE '%' || lower(?5) || '%')
             ORDER BY project_id, status, position, created_at"
        ))
        .map_err(|error| internal("prepare tasks", error))?;
    let rows = statement
        .query_map(
            params![
                query.project_id,
                query.status,
                query.assignee_id,
                query.sprint_id,
                search
            ],
            row_to_task,
        )
        .map_err(|error| internal("query tasks", error))?;
    let mut tasks = Vec::new();
    for row in rows {
        tasks.push(row.map_err(|error| internal("read tasks", error))?);
    }
    attach_labels(conn, &mut tasks)?;
    Ok(tasks)
}

pub fn update_task(
    conn: &Connection,
    id: &str,
    request: &UpdateTaskRequest,
) -> Result<Option<Task>> {
    let Some(mut task) = get_task(conn, id)? else {
        return Ok(None);
    };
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
        task.status = value.clone();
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
    task.completed_at = completion_timestamp(&task.status, task.completed_at);
    task.updated_at = now();
    conn.execute(
        "UPDATE tasks SET project_id = ?2, sprint_id = ?3, parent_id = ?4, title = ?5, description = ?6,
         status = ?7, priority = ?8, kind = ?9, assignee_id = ?10, reporter_id = ?11, estimate = ?12,
         position = ?13, start_date = ?14, due_date = ?15, updated_at = ?16, completed_at = ?17 WHERE id = ?1",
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
            task.completed_at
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
    let Some(mut task) = get_task(conn, id)? else {
        return Ok(None);
    };
    task.status = status.to_string();
    task.position = position.max(0);
    task.completed_at = completion_timestamp(status, task.completed_at);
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
            "SELECT id, task_id, author_id, body, created_at FROM comments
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
        .prepare("SELECT id, task_id, author_id, body, created_at FROM comments WHERE id = ?1")
        .map_err(|error| internal("prepare comment", error))?;
    let mut rows = statement
        .query_map(params![id], |row| {
            Ok(Comment {
                id: row.get(0)?,
                task_id: row.get(1)?,
                author_id: row.get(2)?,
                body: row.get(3)?,
                created_at: row.get(4)?,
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
