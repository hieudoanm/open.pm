import type {
  Activity,
  Comment,
  Dashboard,
  Label,
  Member,
  Milestone,
  Project,
  Sprint,
  Task,
  User,
  Attachment,
} from '@/lib/types';

export const member: Member = {
  id: 'm1',
  name: 'Ada Lovelace',
  email: 'ada@example.com',
  role: 'Engineer',
  avatar_color: '#2563eb',
  weekly_capacity: 32,
  created_at: '2026-01-01T00:00:00Z',
  updated_at: '2026-01-01T00:00:00Z',
};

export const secondMember: Member = {
  ...member,
  id: 'm2',
  name: 'Grace Hopper',
  email: 'grace@example.com',
  role: 'Designer',
  avatar_color: '#16a34a',
  weekly_capacity: 20,
};


export const user: User = {
  id: 'u1',
  email: 'ada@example.com',
  name: 'Ada Lovelace',
  role: 'admin',
  member_id: member.id,
  created_at: '2026-01-01T00:00:00Z',
  updated_at: '2026-01-01T00:00:00Z',
};

export const memberUser: User = {
  ...user,
  id: 'u2',
  email: 'grace@example.com',
  name: 'Grace Hopper',
  role: 'member',
  member_id: secondMember.id,
};

export const viewerUser: User = {
  ...user,
  id: 'u3',
  email: 'viewer@example.com',
  name: 'Viewer User',
  role: 'viewer',
  member_id: null,
};

export const attachment: Attachment = {
  id: 'file1',
  task_id: 't1',
  filename: 'requirements.pdf',
  content_type: 'application/pdf',
  size_bytes: 2048,
  storage_path: 'attachments/file1',
  external_url: null,
  uploaded_by: member.id,
  created_at: '2026-01-01T12:00:00Z',
};

export const project: Project = {
  id: 'p1',
  key: 'CORE',
  name: 'Core Platform',
  description: 'Build the core platform',
  status: 'active',
  lead_id: member.id,
  color: '#2563eb',
  start_date: '2026-01-01',
  due_date: '2026-12-31',
  created_at: '2026-01-01T00:00:00Z',
  updated_at: '2026-01-01T00:00:00Z',
};

export const secondProject: Project = {
  ...project,
  id: 'p2',
  key: 'OPS',
  name: 'Operations',
  lead_id: null,
  status: 'planned',
  color: '#ea580c',
};

export const sprint: Sprint = {
  id: 's1',
  project_id: project.id,
  name: 'Sprint 1',
  goal: 'Ship coverage',
  status: 'active',
  start_date: '2026-01-01',
  end_date: '2026-01-14',
  created_at: '2026-01-01T00:00:00Z',
  updated_at: '2026-01-01T00:00:00Z',
};

export const label: Label = {
  id: 'l1',
  name: 'Backend',
  color: '#dc2626',
  created_at: '2026-01-01T00:00:00Z',
  updated_at: '2026-01-01T00:00:00Z',
};

export const secondLabel: Label = {
  ...label,
  id: 'l2',
  name: 'UX',
  color: '#7c3aed',
};

export function makeTask(overrides: Partial<Task> = {}): Task {
  return {
    id: 't1',
    project_id: project.id,
    sprint_id: sprint.id,
    parent_id: null,
    title: 'Implement coverage',
    description: 'Raise confidence in the workspace',
    status: 'todo',
    priority: 'high',
    kind: 'story',
    assignee_id: member.id,
    reporter_id: member.id,
    estimate: 5,
    position: 0,
    start_date: '2026-01-02',
    due_date: '2999-01-10',
    labels: [label.id],
    recurrence: 'none',
    recurrence_of: null,
    created_at: '2026-01-01T00:00:00Z',
    updated_at: '2026-01-01T00:00:00Z',
    completed_at: null,
    cover_color: null,
    vote_count: 0,
    voter_ids: [],
    checklist_progress: null,
    ...overrides,
  };
}

export const task = makeTask();
export const overdueTask = makeTask({
  id: 't2',
  title: 'Overdue bug',
  status: 'in_progress',
  priority: 'urgent',
  kind: 'bug',
  due_date: '2000-01-01',
  position: 1,
  labels: [label.id, secondLabel.id],
});
export const doneTask = makeTask({
  id: 't3',
  title: 'Completed chore',
  status: 'done',
  priority: 'low',
  kind: 'chore',
  assignee_id: secondMember.id,
  completed_at: '2026-01-05T00:00:00Z',
  position: 0,
  labels: [],
});

export const activity: Activity = {
  id: 'a1',
  project_id: project.id,
  task_id: task.id,
  actor_id: member.id,
  action: 'task.created',
  message: 'Created “Implement coverage”',
  created_at: '2026-01-01T12:00:00Z',
};

export const comment: Comment = {
  id: 'c1',
  task_id: task.id,
  author_id: member.id,
  body: 'This needs one more test.',
  created_at: '2026-01-01T12:30:00Z',
  updated_at: null,
};

export const dashboard: Dashboard = {
  project_count: 2,
  active_project_count: 1,
  task_count: 3,
  open_task_count: 2,
  done_task_count: 1,
  overdue_task_count: 1,
  total_points: 13,
  open_points: 10,
  velocity: [],
  burndown: [],
  avg_cycle_days: 0,
  projects: [
    {
      project,
      task_count: 3,
      done_count: 1,
      open_points: 10,
      overdue_count: 1,
    },
    {
      project: secondProject,
      task_count: 0,
      done_count: 0,
      open_points: 0,
      overdue_count: 0,
    },
  ],
  workload: [
    {
      member,
      assigned_count: 2,
      in_progress_count: 1,
      open_points: 10,
      overdue_count: 1,
    },
    {
      member: secondMember,
      assigned_count: 1,
      in_progress_count: 0,
      open_points: 0,
      overdue_count: 0,
    },
  ],
  recent_activity: [activity],
};

export const workspaceData = {
  members: [member, secondMember],
  projects: [project, secondProject],
  sprints: [sprint],
  labels: [label, secondLabel],
  tasks: [task, overdueTask, doneTask],
  activity: [activity],
  dashboard,
};

export const milestone: Milestone = {
  id: 'ms-1',
  project_id: 'proj-1',
  name: 'Beta release',
  date: '2026-03-01',
  color: '#d97706',
  created_at: '2026-01-01T00:00:00Z',
  updated_at: '2026-01-01T00:00:00Z',
};
