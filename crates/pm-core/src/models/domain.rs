use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Member {
    pub id: String,
    pub name: String,
    pub email: String,
    pub role: String,
    pub avatar_color: String,
    pub weekly_capacity: f64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub key: String,
    pub name: String,
    pub description: String,
    pub status: String,
    pub lead_id: Option<String>,
    pub color: String,
    pub start_date: Option<String>,
    pub due_date: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sprint {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub goal: String,
    pub status: String,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Label {
    pub id: String,
    pub name: String,
    pub color: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub project_id: String,
    pub sprint_id: Option<String>,
    pub parent_id: Option<String>,
    pub title: String,
    pub description: String,
    pub status: String,
    pub priority: String,
    pub kind: String,
    pub assignee_id: Option<String>,
    pub reporter_id: Option<String>,
    pub estimate: f64,
    pub position: i64,
    pub start_date: Option<String>,
    pub due_date: Option<String>,
    pub labels: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Comment {
    pub id: String,
    pub task_id: String,
    pub author_id: Option<String>,
    pub body: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Activity {
    pub id: String,
    pub project_id: Option<String>,
    pub task_id: Option<String>,
    pub actor_id: Option<String>,
    pub action: String,
    pub message: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectSummary {
    pub project: Project,
    pub task_count: i64,
    pub done_count: i64,
    pub open_points: f64,
    pub overdue_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemberWorkload {
    pub member: Member,
    pub assigned_count: i64,
    pub in_progress_count: i64,
    pub open_points: f64,
    pub overdue_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dashboard {
    pub project_count: i64,
    pub active_project_count: i64,
    pub task_count: i64,
    pub open_task_count: i64,
    pub done_task_count: i64,
    pub overdue_task_count: i64,
    pub total_points: f64,
    pub open_points: f64,
    pub projects: Vec<ProjectSummary>,
    pub workload: Vec<MemberWorkload>,
    pub recent_activity: Vec<Activity>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceExport {
    pub exported_at: String,
    pub members: Vec<Member>,
    pub projects: Vec<Project>,
    pub sprints: Vec<Sprint>,
    pub labels: Vec<Label>,
    pub tasks: Vec<Task>,
    pub comments: Vec<Comment>,
    pub activity: Vec<Activity>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Health {
    pub status: String,
    pub service: String,
    pub version: String,
}
