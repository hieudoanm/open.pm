use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Member {
    pub id: String,
    #[serde(default)]
    pub workspace_id: String,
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
    #[serde(default)]
    pub workspace_id: String,
    #[serde(default)]
    pub workflow_rules: serde_json::Value,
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
    #[serde(default)]
    pub workspace_id: String,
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
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default = "default_recurrence")]
    pub recurrence: String,
    #[serde(default)]
    pub recurrence_of: Option<String>,
    #[serde(default)]
    pub cover_color: Option<String>,
    #[serde(default)]
    pub vote_count: i64,
    #[serde(default)]
    pub voter_ids: Vec<String>,
    #[serde(default)]
    pub checklist_progress: Option<(i64, i64)>,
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
    #[serde(default)]
    pub updated_at: Option<String>,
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
pub struct User {
    pub id: String,
    pub email: String,
    pub name: String,
    pub role: String,
    pub member_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// Internal user representation including the password verifier. It is never
/// serialized directly to an API response.
#[derive(Debug, Clone)]
pub struct StoredUser {
    pub user: User,
    pub password_hash: String,
}

#[derive(Debug, Clone)]
pub struct Session {
    pub token: String,
    pub user_id: String,
    pub created_at: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthStatus {
    pub initialized: bool,
    pub authenticated: bool,
    pub user: Option<User>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginResponse {
    pub user: User,
    pub token: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Attachment {
    pub id: String,
    pub task_id: String,
    pub filename: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub storage_path: String,
    #[serde(default)]
    pub external_url: Option<String>,
    pub uploaded_by: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskDependency {
    pub blocker_id: String,
    pub blocked_id: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Notification {
    pub id: String,
    pub member_id: String,
    pub task_id: Option<String>,
    pub kind: String,
    pub message: String,
    pub read_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedView {
    pub id: String,
    pub user_id: String,
    pub name: String,
    pub view: String,
    pub filters: serde_json::Value,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Milestone {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub date: String,
    pub color: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiToken {
    pub id: String,
    pub user_id: String,
    pub name: String,
    pub token_prefix: String,
    pub created_at: String,
    pub last_used_at: Option<String>,
    pub revoked_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatedApiToken {
    #[serde(flatten)]
    pub token: ApiToken,
    pub secret: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Webhook {
    pub id: String,
    pub url: String,
    pub secret: String,
    pub events: String,
    pub active: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookDelivery {
    pub id: String,
    pub webhook_id: String,
    pub event: String,
    pub status: String,
    pub detail: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthEvent {
    pub id: String,
    pub email: String,
    pub kind: String,
    pub detail: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SprintVelocity {
    pub sprint_id: String,
    pub sprint_name: String,
    pub project_id: String,
    pub completed_points: f64,
    pub completed_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BurndownPoint {
    pub date: String,
    pub open_points: f64,
    pub open_count: i64,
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
    pub velocity: Vec<SprintVelocity>,
    pub burndown: Vec<BurndownPoint>,
    pub avg_cycle_days: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceExport {
    #[serde(default = "default_schema_version")]
    pub schema_version: i64,
    pub exported_at: String,
    pub members: Vec<Member>,
    pub projects: Vec<Project>,
    pub sprints: Vec<Sprint>,
    pub labels: Vec<Label>,
    pub tasks: Vec<Task>,
    pub comments: Vec<Comment>,
    pub attachments: Vec<Attachment>,
    pub users: Vec<User>,
    pub activity: Vec<Activity>,
    #[serde(default)]
    pub task_dependencies: Vec<TaskDependency>,
    #[serde(default)]
    pub task_watchers: Vec<WatcherLink>,
    #[serde(default)]
    pub milestones: Vec<Milestone>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatcherLink {
    pub task_id: String,
    pub member_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceMembership {
    pub workspace_id: String,
    pub user_id: String,
    pub role: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub entity_id: String,
    pub entity_type: String,
    pub project_id: String,
    pub title: String,
    pub snippet: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectHealth {
    pub project: Project,
    pub task_count: i64,
    pub done_count: i64,
    pub overdue_count: i64,
    pub open_points: f64,
    pub total_points: f64,
    pub progress: f64,
    pub overdue_ratio: f64,
    pub points_trend: Vec<PointsTrendPoint>,
    pub generated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PointsTrendPoint {
    pub week: String,
    pub completed_points: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardLayout {
    pub user_id: String,
    pub workspace_id: String,
    pub layout: serde_json::Value,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Checklist {
    pub id: String,
    pub task_id: String,
    pub title: String,
    pub position: i64,
    pub created_at: String,
    #[serde(default)]
    pub items: Vec<ChecklistItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChecklistItem {
    pub id: String,
    pub checklist_id: String,
    pub title: String,
    pub done: bool,
    pub position: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutomationRule {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub enabled: bool,
    pub trigger_type: String,
    pub trigger_config: serde_json::Value,
    pub action_type: String,
    pub action_config: serde_json::Value,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutomationLogEntry {
    pub id: String,
    pub rule_id: String,
    pub task_id: Option<String>,
    pub fired_at: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresenceEntry {
    pub user_id: String,
    pub user_name: String,
    pub member_id: Option<String>,
    pub view: String,
    pub seen_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectTemplate {
    pub id: String,
    pub name: String,
    pub description: String,
    pub key: String,
    pub color: String,
    pub labels: Vec<String>,
    pub starter_tasks: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactoryColumn {
    pub id: String,
    pub label: String,
    pub description: String,
    pub agent_action: String,
    pub position: i64,
    pub task_count: i64,
    pub tasks: Vec<Task>,
    #[serde(default)]
    pub task_states: Vec<FactoryTaskState>,
    #[serde(default)]
    pub wip_limit: Option<i64>,
    #[serde(default)]
    pub wip_limit_reached: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactoryTransition {
    pub from: String,
    pub to: String,
    pub action: String,
    pub requirements: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactoryBoard {
    pub project: Project,
    pub columns: Vec<FactoryColumn>,
    pub transitions: Vec<FactoryTransition>,
    pub agent_instructions: Vec<String>,
    #[serde(default)]
    pub policy: FactoryPolicy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactoryClaimResponse {
    pub task: Option<Task>,
    pub message: String,
    #[serde(default)]
    pub claim_token: Option<String>,
    #[serde(default)]
    pub run: Option<FactoryRun>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactoryAdvanceResponse {
    pub task: Task,
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub run: Option<FactoryRun>,
    #[serde(default)]
    pub verification: Option<FactoryVerification>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactoryPolicy {
    #[serde(default = "default_factory_lease_seconds")]
    pub lease_seconds: i64,
    #[serde(default = "default_factory_max_attempts")]
    pub max_attempts: i64,
    #[serde(default)]
    pub dev_wip_limit: Option<i64>,
    #[serde(default)]
    pub test_wip_limit: Option<i64>,
    #[serde(default)]
    pub require_release_approval: bool,
    #[serde(default = "default_factory_require_evidence")]
    pub require_evidence: bool,
    #[serde(default)]
    pub unit_test_command: String,
    #[serde(default)]
    pub e2e_test_command: String,
}

impl Default for FactoryPolicy {
    fn default() -> Self {
        Self {
            lease_seconds: default_factory_lease_seconds(),
            max_attempts: default_factory_max_attempts(),
            dev_wip_limit: None,
            test_wip_limit: None,
            require_release_approval: false,
            require_evidence: default_factory_require_evidence(),
            unit_test_command: String::new(),
            e2e_test_command: String::new(),
        }
    }
}

fn default_factory_lease_seconds() -> i64 {
    1800
}

fn default_factory_max_attempts() -> i64 {
    3
}

fn default_factory_require_evidence() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactoryRun {
    pub id: String,
    pub task_id: String,
    pub project_id: String,
    pub member_id: Option<String>,
    pub status: String,
    pub phase: String,
    pub attempt: i64,
    pub lease_expires_at: String,
    pub heartbeat_at: Option<String>,
    pub failure_kind: Option<String>,
    pub failure_reason: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub finished_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactoryEvent {
    pub id: String,
    pub task_id: String,
    pub run_id: Option<String>,
    pub actor_member_id: Option<String>,
    pub event_type: String,
    pub message: String,
    pub payload: serde_json::Value,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactoryVerification {
    pub id: String,
    pub task_id: String,
    pub run_id: Option<String>,
    pub actor_member_id: Option<String>,
    pub commit_sha: String,
    pub unit_tests_passed: bool,
    pub e2e_tests_passed: bool,
    pub unit_test_command: String,
    pub e2e_test_command: String,
    pub evidence: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactoryTaskState {
    pub task_id: String,
    pub claimable: bool,
    pub blocked: bool,
    pub open_blocker_ids: Vec<String>,
    pub needs_human: bool,
    pub human_reason: String,
    pub attempt_count: i64,
    pub attempts_remaining: i64,
    pub active_run: Option<FactoryRun>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactoryTaskBrief {
    pub task: Task,
    pub project: Project,
    pub policy: FactoryPolicy,
    pub state: FactoryTaskState,
    pub blockers: Vec<Task>,
    pub blocked_tasks: Vec<Task>,
    pub comments: Vec<Comment>,
    pub checklists: Vec<Checklist>,
    pub verification_history: Vec<FactoryVerification>,
    pub recent_events: Vec<FactoryEvent>,
    pub agent_instructions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactoryMetrics {
    pub project_id: String,
    pub backlog_count: i64,
    pub dev_count: i64,
    pub test_count: i64,
    pub release_count: i64,
    pub active_runs: i64,
    pub needs_human_count: i64,
    pub blocked_backlog_count: i64,
    pub total_attempts: i64,
    pub completed_runs: i64,
    pub failed_runs: i64,
    pub expired_runs: i64,
    pub requeued_runs: i64,
    pub releases_last_7d: i64,
    pub releases_last_30d: i64,
    pub mean_time_to_release_hours: Option<f64>,
    pub median_time_to_release_hours: Option<f64>,
    pub run_success_rate_percent: Option<f64>,
    pub first_pass_yield_percent: Option<f64>,
    pub verification_pass_rate_percent: Option<f64>,
    pub dev_wip_limit: Option<i64>,
    pub test_wip_limit: Option<i64>,
    pub dev_wip_limit_reached: bool,
    pub test_wip_limit_reached: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactoryFailureResponse {
    pub task: Task,
    pub run: FactoryRun,
    pub needs_human: bool,
    pub human_reason: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactoryRequeueResponse {
    pub task: Task,
    pub run: Option<FactoryRun>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Health {
    pub status: String,
    pub service: String,
    pub version: String,
}

fn default_recurrence() -> String {
    "none".to_string()
}

fn default_schema_version() -> i64 {
    1
}
