export interface User {
  id: string;
  email: string;
  name: string;
  role: 'admin' | 'member' | 'viewer' | string;
  member_id: string | null;
  created_at: string;
  updated_at: string;
}

export interface AuthStatus {
  initialized: boolean;
  authenticated: boolean;
  user: User | null;
}

export interface LoginResponse {
  user: User;
  token: string;
  expires_at: string;
}

export interface Attachment {
  id: string;
  task_id: string;
  filename: string;
  content_type: string;
  size_bytes: number;
  storage_path: string;
  external_url: string | null;
  uploaded_by: string | null;
  created_at: string;
}

export interface Member {
  id: string;
  name: string;
  email: string;
  role: string;
  avatar_color: string;
  weekly_capacity: number;
  created_at: string;
  updated_at: string;
}

export interface Project {
  id: string;
  key: string;
  name: string;
  description: string;
  status: string;
  lead_id: string | null;
  color: string;
  start_date: string | null;
  due_date: string | null;
  workflow_rules?: WorkflowRules;
  created_at: string;
  updated_at: string;
}

export interface Sprint {
  id: string;
  project_id: string;
  name: string;
  goal: string;
  status: string;
  start_date: string | null;
  end_date: string | null;
  created_at: string;
  updated_at: string;
}

export interface Label {
  id: string;
  name: string;
  color: string;
  created_at: string;
  updated_at: string;
}

export interface Task {
  id: string;
  project_id: string;
  sprint_id: string | null;
  parent_id: string | null;
  title: string;
  description: string;
  status: string;
  priority: string;
  kind: string;
  assignee_id: string | null;
  reporter_id: string | null;
  estimate: number;
  position: number;
  start_date: string | null;
  due_date: string | null;
  labels: string[];
  recurrence: string;
  recurrence_of: string | null;
  cover_color: string | null;
  vote_count: number;
  voter_ids: string[];
  checklist_progress: [number, number] | null;
  created_at: string;
  updated_at: string;
  completed_at: string | null;
}

export interface Checklist {
  id: string;
  task_id: string;
  title: string;
  position: number;
  items: ChecklistItem[];
}

export interface ChecklistItem {
  id: string;
  checklist_id: string;
  title: string;
  done: boolean;
  position: number;
}

export interface AutomationRule {
  id: string;
  project_id: string;
  name: string;
  trigger_type: string;
  trigger_config: Record<string, unknown>;
  action_type: string;
  action_config: Record<string, unknown>;
  enabled: boolean;
  created_at: string;
  updated_at: string;
}

export interface AutomationLogEntry {
  id: string;
  rule_id: string;
  task_id: string | null;
  fired_at: string;
  detail: string;
}

export interface ChecklistItemUpdate {
  title?: string;
  done?: boolean;
}

export interface ProjectTemplate {
  id: string;
  name: string;
  description: string;
  key: string;
  color: string;
  labels: string[];
  starter_tasks: string[];
}

export interface PresenceEntry {
  user_id: string;
  user_name: string;
  member_id: string | null;
  view: string;
  seen_at: string;
}

export interface Comment {
  id: string;
  task_id: string;
  author_id: string | null;
  body: string;
  created_at: string;
  updated_at: string | null;
}

export interface Notification {
  id: string;
  member_id: string;
  task_id: string | null;
  kind: string;
  message: string;
  read_at: string | null;
  created_at: string;
}

export interface NotificationFeed {
  notifications: Notification[];
  unread_count: number;
}

export interface Milestone {
  id: string;
  project_id: string;
  name: string;
  date: string;
  color: string;
  created_at: string;
  updated_at: string;
}

export interface SavedView {
  id: string;
  user_id: string;
  name: string;
  view: string;
  filters: Record<string, string>;
  created_at: string;
  updated_at: string;
}

export interface ApiToken {
  id: string;
  user_id: string;
  name: string;
  token_prefix: string;
  created_at: string;
  last_used_at: string | null;
  revoked_at: string | null;
}

export interface CreatedApiToken {
  token: ApiToken;
  secret: string;
}

export interface Webhook {
  id: string;
  url: string;
  events: string;
  active: boolean;
  created_at: string;
  updated_at: string;
}

export interface WebhookDelivery {
  id: string;
  webhook_id: string;
  event: string;
  status: string;
  detail: string;
  created_at: string;
}

export interface AuthEvent {
  id: string;
  email: string;
  kind: string;
  detail: string;
  created_at: string;
}

export interface DependencyGraph {
  blockers: Task[];
  blocking: Task[];
}

export interface WatcherState {
  watchers: string[];
  watching: boolean;
}

export interface VelocityPoint {
  sprint_id: string;
  sprint_name: string;
  project_id: string;
  completed_points: number;
  completed_count: number;
}

export interface BurndownPoint {
  date: string;
  open_points: number;
  open_count: number;
}

export interface Activity {
  id: string;
  project_id: string | null;
  task_id: string | null;
  actor_id: string | null;
  action: string;
  message: string;
  created_at: string;
}

export interface ProjectSummary {
  project: Project;
  task_count: number;
  done_count: number;
  open_points: number;
  overdue_count: number;
}

export interface MemberWorkload {
  member: Member;
  assigned_count: number;
  in_progress_count: number;
  open_points: number;
  overdue_count: number;
}

export interface Dashboard {
  project_count: number;
  active_project_count: number;
  task_count: number;
  open_task_count: number;
  done_task_count: number;
  overdue_task_count: number;
  total_points: number;
  open_points: number;
  velocity: VelocityPoint[];
  burndown: BurndownPoint[];
  avg_cycle_days: number;
  projects: ProjectSummary[];
  workload: MemberWorkload[];
  recent_activity: Activity[];
}

export interface WorkflowRules {
  require_assignee_to_start?: boolean;
  block_release_with_open_blockers?: boolean;
  /** Legacy pre-factory rule key still returned by older workspaces. */
  block_done_with_open_blockers?: boolean;
}

export interface CreateProjectInput {
  key: string;
  name: string;
  description: string;
  status: string;
  lead_id: string | null;
  color: string;
  start_date: string | null;
  due_date: string | null;
}

export type UpdateProjectInput = Partial<CreateProjectInput> & {
  workflow_rules?: WorkflowRules;
};

export interface CreateTaskInput {
  project_id: string;
  title: string;
  description: string;
  status: string;
  priority: string;
  kind: string;
  sprint_id: string | null;
  parent_id: string | null;
  assignee_id: string | null;
  reporter_id: string | null;
  estimate: number;
  start_date: string | null;
  due_date: string | null;
  labels: string[];
  recurrence: string;
}

export type UpdateTaskInput = Partial<CreateTaskInput> & {
  position?: number;
  cover_color?: string | null;
};

export interface CreateMilestoneInput {
  project_id: string;
  name: string;
  date: string;
  color: string;
}

export interface CreateMemberInput {
  name: string;
  email: string;
  role: string;
  avatar_color: string;
  weekly_capacity: number;
}

export interface CreateSprintInput {
  project_id: string;
  name: string;
  goal: string;
  status: string;
  start_date: string | null;
  end_date: string | null;
}

export interface CreateUserInput {
  name: string;
  email: string;
  password: string;
  role: string;
  member_id: string | null;
}

export type UpdateUserInput = Partial<Omit<CreateUserInput, 'password'>> & {
  password?: string;
};

export interface Workspace {
  id: string;
  name: string;
  slug: string;
  created_at: string;
}

export interface SearchResult {
  entity_id: string;
  entity_type: string;
  project_id: string;
  title: string;
  snippet: string;
}

export interface ProjectHealth {
  project: Project;
  task_count: number;
  done_count: number;
  overdue_count: number;
  open_points: number;
  total_points: number;
  progress: number;
  overdue_ratio: number;
  points_trend: Array<{ week: string; completed_points: number }>;
  generated_at: string;
}

export interface DashboardLayout {
  user_id: string;
  workspace_id: string;
  layout: { widgets?: Record<string, boolean> };
  updated_at: string;
}
