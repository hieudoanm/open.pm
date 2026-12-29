//! Converts foreign export formats (CSV, GitHub Issues, Jira) into OpenPM task
//! create requests so `pm import --format ...` and the API share one mapping.

use pm_core::{CreateTaskRequest, Result};

fn cell(headers: &[String], row: &[String], name: &str) -> String {
    headers
        .iter()
        .position(|header| header.eq_ignore_ascii_case(name))
        .and_then(|index| row.get(index))
        .map(String::as_str)
        .unwrap_or("")
        .to_string()
}

/// Minimal RFC-4180-style CSV parser supporting quoted cells.
fn parse_csv(input: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell_text = String::new();
    let mut chars = input.chars().peekable();
    let mut in_quotes = false;
    while let Some(character) = chars.next() {
        if in_quotes {
            if character == '"' {
                if chars.peek() == Some(&'"') {
                    cell_text.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                cell_text.push(character);
            }
        } else {
            match character {
                '"' => in_quotes = true,
                ',' => {
                    row.push(cell_text.trim().to_string());
                    cell_text.clear();
                }
                '\n' | '\r' => {
                    if character == '\r' && chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    row.push(cell_text.trim().to_string());
                    cell_text.clear();
                    if row.iter().any(|value| !value.is_empty()) {
                        rows.push(std::mem::take(&mut row));
                    } else {
                        row.clear();
                    }
                }
                _ => cell_text.push(character),
            }
        }
    }
    row.push(cell_text.trim().to_string());
    if row.iter().any(|value| !value.is_empty()) {
        rows.push(row);
    }
    rows
}

fn base_task(project_id: &str, title: &str) -> CreateTaskRequest {
    CreateTaskRequest {
        project_id: project_id.to_string(),
        title: title.to_string(),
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
        labels: Vec::new(),
        recurrence: "none".into(),
    }
}

/// CSV columns: title (required), description, status, priority, kind,
/// estimate, due_date.
pub fn tasks_from_csv(input: &str, project_id: &str) -> Result<Vec<CreateTaskRequest>> {
    let mut rows = parse_csv(input);
    if rows.is_empty() {
        return Err(pm_core::AppError::BadRequest("csv file is empty".into()));
    }
    let headers = rows.remove(0);
    if !headers
        .iter()
        .any(|header| header.eq_ignore_ascii_case("title"))
    {
        return Err(pm_core::AppError::BadRequest(
            "csv must include a title column".into(),
        ));
    }
    let mut tasks = Vec::new();
    for row in &rows {
        let title = cell(&headers, row, "title");
        if title.is_empty() {
            continue;
        }
        let mut task = base_task(project_id, &title);
        task.description = cell(&headers, row, "description");
        for (column, target) in [
            ("status", "status"),
            ("priority", "priority"),
            ("kind", "kind"),
        ] {
            let value = cell(&headers, row, column);
            if !value.is_empty() {
                let normalized = value.to_lowercase().replace(' ', "_");
                match target {
                    "status" => {
                        task.status = crate::tasks::normalize_status(&normalized)
                            .unwrap_or_else(|_| "backlog".into())
                    }
                    "priority" => task.priority = normalized,
                    _ => task.kind = normalized,
                }
            }
        }
        if let Ok(estimate) = cell(&headers, row, "estimate").parse::<f64>() {
            task.estimate = estimate;
        }
        let due = cell(&headers, row, "due_date");
        if !due.is_empty() {
            task.due_date = Some(due);
        }
        tasks.push(task);
    }
    if tasks.is_empty() {
        return Err(pm_core::AppError::BadRequest(
            "csv contains no importable rows".into(),
        ));
    }
    Ok(tasks)
}

/// Accepts the GitHub issues API/export shape: an array of issues with title,
/// body, state, labels and optionally a `due_on` milestone.
pub fn tasks_from_github(input: &str, project_id: &str) -> Result<Vec<CreateTaskRequest>> {
    let issues: Vec<serde_json::Value> = serde_json::from_str(input).map_err(|error| {
        pm_core::AppError::BadRequest(format!("invalid github export: {error}"))
    })?;
    let mut tasks = Vec::new();
    for issue in issues {
        let Some(title) = issue["title"].as_str() else {
            continue;
        };
        if issue.get("pull_request").is_some() {
            continue;
        }
        let mut task = base_task(project_id, title);
        task.description = issue["body"].as_str().unwrap_or_default().to_string();
        if issue["state"].as_str() == Some("closed") {
            task.status = "release".into();
        }
        let label_names: Vec<&str> = issue["labels"]
            .as_array()
            .map(|labels| {
                labels
                    .iter()
                    .filter_map(|label| label["name"].as_str().or_else(|| label.as_str()))
                    .collect()
            })
            .unwrap_or_default();
        if label_names
            .iter()
            .any(|name| name.eq_ignore_ascii_case("bug"))
        {
            task.kind = "bug".into();
        }
        tasks.push(task);
    }
    if tasks.is_empty() {
        return Err(pm_core::AppError::BadRequest(
            "github export contains no issues".into(),
        ));
    }
    Ok(tasks)
}

/// Accepts the Jira search/export shape: either an array or an object with an
/// `issues` array of `{ key, fields: { summary, description, status, priority,
/// issuetype, duedate } }`.
pub fn tasks_from_jira(input: &str, project_id: &str) -> Result<Vec<CreateTaskRequest>> {
    let document: serde_json::Value = serde_json::from_str(input)
        .map_err(|error| pm_core::AppError::BadRequest(format!("invalid jira export: {error}")))?;
    let issues = if let Some(array) = document.as_array() {
        array.clone()
    } else {
        document["issues"].as_array().cloned().unwrap_or_default()
    };
    let mut tasks = Vec::new();
    for issue in issues {
        let fields = &issue["fields"];
        let Some(summary) = fields["summary"].as_str() else {
            continue;
        };
        let mut task = base_task(project_id, summary);
        task.description = fields["description"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        if let Some(status) = fields["status"]["name"].as_str() {
            let normalized = status.to_lowercase();
            task.status = if normalized.contains("done") || normalized.contains("closed") {
                "release".into()
            } else if normalized.contains("progress") {
                "dev".into()
            } else if normalized.contains("review") || normalized.contains("test") {
                "test".into()
            } else {
                "backlog".into()
            };
        }
        if let Some(priority) = fields["priority"]["name"].as_str() {
            task.priority = match priority.to_lowercase().as_str() {
                "highest" | "blocker" => "urgent".into(),
                "high" => "high".into(),
                "low" | "lowest" => "low".into(),
                _ => "medium".into(),
            };
        }
        if let Some(kind) = fields["issuetype"]["name"].as_str() {
            task.kind = match kind.to_lowercase().as_str() {
                "bug" => "bug".into(),
                "epic" => "epic".into(),
                "story" => "story".into(),
                _ => "task".into(),
            };
        }
        if let Some(due) = fields["duedate"].as_str()
            && !due.is_empty()
        {
            task.due_date = Some(due.to_string());
        }
        tasks.push(task);
    }
    if tasks.is_empty() {
        return Err(pm_core::AppError::BadRequest(
            "jira export contains no issues".into(),
        ));
    }
    Ok(tasks)
}
