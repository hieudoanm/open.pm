use serde::{Deserialize, Serialize};

fn default_project_status() -> String {
    "active".to_string()
}

fn default_task_status() -> String {
    "backlog".to_string()
}

fn default_priority() -> String {
    "medium".to_string()
}

fn default_kind() -> String {
    "task".to_string()
}

fn default_color() -> String {
    "#2563eb".to_string()
}

fn default_sprint_status() -> String {
    "planned".to_string()
}

#[derive(Debug, Deserialize)]
pub struct CreateMemberRequest {
    pub name: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub role: String,
    #[serde(default = "default_color")]
    pub avatar_color: String,
    #[serde(default)]
    pub weekly_capacity: f64,
}

#[derive(Debug, Deserialize)]
pub struct UpdateMemberRequest {
    pub name: Option<String>,
    pub email: Option<String>,
    pub role: Option<String>,
    pub avatar_color: Option<String>,
    pub weekly_capacity: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct CreateProjectRequest {
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_project_status")]
    pub status: String,
    pub lead_id: Option<String>,
    #[serde(default = "default_color")]
    pub color: String,
    pub start_date: Option<String>,
    pub due_date: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateProjectRequest {
    pub key: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    pub status: Option<String>,
    pub lead_id: Option<Option<String>>,
    pub color: Option<String>,
    pub start_date: Option<Option<String>>,
    pub due_date: Option<Option<String>>,
    pub workflow_rules: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
pub struct CreateSprintRequest {
    pub project_id: String,
    pub name: String,
    #[serde(default)]
    pub goal: String,
    #[serde(default = "default_sprint_status")]
    pub status: String,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateSprintRequest {
    pub project_id: Option<String>,
    pub name: Option<String>,
    pub goal: Option<String>,
    pub status: Option<String>,
    pub start_date: Option<Option<String>>,
    pub end_date: Option<Option<String>>,
}

#[derive(Debug, Deserialize)]
pub struct CreateLabelRequest {
    pub name: String,
    #[serde(default = "default_color")]
    pub color: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateLabelRequest {
    pub name: Option<String>,
    pub color: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateTaskRequest {
    pub project_id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_task_status")]
    pub status: String,
    #[serde(default = "default_priority")]
    pub priority: String,
    #[serde(default = "default_kind")]
    pub kind: String,
    pub sprint_id: Option<String>,
    pub parent_id: Option<String>,
    pub assignee_id: Option<String>,
    pub reporter_id: Option<String>,
    #[serde(default)]
    pub estimate: f64,
    pub start_date: Option<String>,
    pub due_date: Option<String>,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default)]
    pub recurrence: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateTaskRequest {
    pub project_id: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    pub kind: Option<String>,
    pub sprint_id: Option<Option<String>>,
    pub parent_id: Option<Option<String>>,
    pub assignee_id: Option<Option<String>>,
    pub reporter_id: Option<Option<String>>,
    pub estimate: Option<f64>,
    pub position: Option<i64>,
    pub start_date: Option<Option<String>>,
    pub due_date: Option<Option<String>>,
    pub labels: Option<Vec<String>>,
    pub recurrence: Option<String>,
    pub cover_color: Option<Option<String>>,
}

#[derive(Debug, Deserialize)]
pub struct MoveTaskRequest {
    pub status: String,
    #[serde(default)]
    pub position: i64,
}

#[derive(Debug, Deserialize)]
pub struct CreateCommentRequest {
    pub author_id: Option<String>,
    pub body: String,
}

#[derive(Debug, Deserialize)]
pub struct TaskListQuery {
    pub project_id: Option<String>,
    pub status: Option<String>,
    pub assignee_id: Option<String>,
    pub sprint_id: Option<String>,
    pub search: Option<String>,
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct ActivityQuery {
    pub project_id: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct SetupRequest {
    pub name: String,
    pub email: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateUserRequest {
    pub name: String,
    pub email: String,
    pub password: String,
    #[serde(default = "default_user_role")]
    pub role: String,
    pub member_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateUserRequest {
    pub name: Option<String>,
    pub email: Option<String>,
    pub role: Option<String>,
    pub member_id: Option<Option<String>>,
    pub password: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

fn default_user_role() -> String {
    "member".to_string()
}

#[derive(Debug, Deserialize)]
pub struct UpdateCommentRequest {
    pub body: String,
}

#[derive(Debug, Deserialize)]
pub struct AddDependencyRequest {
    pub blocker_id: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateMilestoneRequest {
    pub project_id: String,
    pub name: String,
    pub date: String,
    #[serde(default = "default_milestone_color")]
    pub color: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateMilestoneRequest {
    pub name: Option<String>,
    pub date: Option<String>,
    pub color: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateSavedViewRequest {
    pub name: String,
    pub view: String,
    #[serde(default)]
    pub filters: serde_json::Value,
}

#[derive(Debug, Deserialize)]
pub struct UpdateSavedViewRequest {
    pub name: Option<String>,
    pub filters: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
pub struct CreateApiTokenRequest {
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateWebhookRequest {
    pub url: String,
    #[serde(default)]
    pub secret: String,
    #[serde(default = "default_webhook_events")]
    pub events: String,
    #[serde(default = "default_true")]
    pub active: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdateWebhookRequest {
    pub url: Option<String>,
    pub secret: Option<String>,
    pub events: Option<String>,
    pub active: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct NotificationQuery {
    pub unread: Option<bool>,
    pub limit: Option<i64>,
}

fn default_milestone_color() -> String {
    "#f59e0b".to_string()
}

fn default_webhook_events() -> String {
    "*".to_string()
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateWorkspaceRequest {
    pub name: String,
    #[serde(default)]
    pub slug: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateWorkspaceRequest {
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SearchQuery {
    pub q: String,
    pub project_id: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateDashboardLayoutRequest {
    pub layout: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkTaskUpdateRequest {
    pub ids: Vec<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    pub assignee_id: Option<Option<String>>,
    pub sprint_id: Option<Option<String>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PageQuery {
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct CreateChecklistRequest {
    pub title: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateChecklistItemRequest {
    pub title: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateChecklistItemRequest {
    pub title: Option<String>,
    pub done: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct CreateAutomationRuleRequest {
    pub project_id: String,
    pub name: String,
    pub trigger_type: String,
    #[serde(default)]
    pub trigger_config: serde_json::Value,
    pub action_type: String,
    #[serde(default)]
    pub action_config: serde_json::Value,
}

#[derive(Debug, Deserialize)]
pub struct UpdateAutomationRuleRequest {
    pub name: Option<String>,
    pub enabled: Option<bool>,
    pub trigger_config: Option<serde_json::Value>,
    pub action_config: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
pub struct PresenceHeartbeatRequest {
    pub view: String,
}

#[derive(Debug, Deserialize)]
pub struct LinkAttachmentRequest {
    pub url: String,
    pub label: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateFromTemplateRequest {
    pub template_id: String,
    pub key: String,
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct DuplicateTaskRequest {
    pub include_checklists: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct InboundEmailRequest {
    pub secret: String,
    pub project_key: String,
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub from: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FactoryAdvanceRequest {
    #[serde(default)]
    pub unit_tests_passed: bool,
    #[serde(default)]
    pub e2e_tests_passed: bool,
    #[serde(default)]
    pub evidence: String,
    #[serde(default)]
    pub claim_token: String,
    #[serde(default)]
    pub commit_sha: String,
    #[serde(default)]
    pub unit_test_command: String,
    #[serde(default)]
    pub e2e_test_command: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FactoryHeartbeatRequest {
    #[serde(default)]
    pub claim_token: String,
    #[serde(default)]
    pub phase: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FactoryFailureRequest {
    #[serde(default)]
    pub claim_token: String,
    #[serde(default)]
    pub failure_kind: String,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FactoryRequeueRequest {
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Deserialize)]
pub struct VoteRequest {
    pub member_id: String,
}
