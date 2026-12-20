import type { Member, ProjectSummary, Task } from './types';

export const STATUSES = [
  { id: 'backlog', label: 'Backlog', short: 'Backlog', tone: 'neutral' },
  { id: 'todo', label: 'To do', short: 'Todo', tone: 'info' },
  { id: 'in_progress', label: 'In progress', short: 'Doing', tone: 'warning' },
  { id: 'in_review', label: 'In review', short: 'Review', tone: 'accent' },
  { id: 'done', label: 'Done', short: 'Done', tone: 'success' },
  { id: 'cancelled', label: 'Cancelled', short: 'Cancelled', tone: 'neutral' },
] as const;

export const PRIORITIES = [
  { id: 'urgent', label: 'Urgent', rank: 4 },
  { id: 'high', label: 'High', rank: 3 },
  { id: 'medium', label: 'Medium', rank: 2 },
  { id: 'low', label: 'Low', rank: 1 },
  { id: 'none', label: 'No priority', rank: 0 },
] as const;

export const KINDS = ['epic', 'story', 'task', 'bug', 'chore'] as const;

export function statusLabel(status: string): string {
  return (
    STATUSES.find((item) => item.id === status)?.label ??
    status.replaceAll('_', ' ')
  );
}

export function priorityLabel(priority: string): string {
  return PRIORITIES.find((item) => item.id === priority)?.label ?? priority;
}

export function priorityRank(priority: string): number {
  return PRIORITIES.find((item) => item.id === priority)?.rank ?? 0;
}

export function statusTone(status: string): string {
  switch (status) {
    case 'done':
      return 'badge-success';
    case 'in_progress':
      return 'badge-warning';
    case 'in_review':
      return 'badge-info';
    case 'todo':
      return 'badge-primary';
    case 'cancelled':
      return 'badge-error';
    default:
      return 'badge-neutral';
  }
}

export function priorityTone(priority: string): string {
  switch (priority) {
    case 'urgent':
      return 'badge-error';
    case 'high':
      return 'badge-warning';
    case 'medium':
      return 'badge-info';
    case 'low':
      return 'badge-neutral';
    default:
      return 'badge-ghost';
  }
}

export function formatDate(value: string | null | undefined): string {
  if (!value) return 'No date';
  const date = new Date(value.includes('T') ? value : `${value}T00:00:00Z`);
  if (Number.isNaN(date.getTime())) return value;
  return new Intl.DateTimeFormat('en', {
    month: 'short',
    day: 'numeric',
    year:
      date.getUTCFullYear() === new Date().getUTCFullYear()
        ? undefined
        : 'numeric',
    timeZone: 'UTC',
  }).format(date);
}

export function formatDateTime(value: string): string {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value;
  return new Intl.DateTimeFormat('en', {
    month: 'short',
    day: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
  }).format(date);
}

export function isOverdue(task: Task): boolean {
  if (!task.due_date || task.status === 'done' || task.status === 'cancelled')
    return false;
  const today = new Date().toISOString().slice(0, 10);
  return task.due_date < today;
}

export function progress(
  summary: Pick<ProjectSummary, 'task_count' | 'done_count'>
): number {
  if (!summary.task_count) return 0;
  return Math.round((summary.done_count / summary.task_count) * 100);
}

export function initials(name: string): string {
  return name
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((part) => part[0]?.toUpperCase())
    .join('');
}

export function memberById(
  members: Member[],
  id: string | null | undefined
): Member | undefined {
  return members.find((member) => member.id === id);
}

export function compareTasks(a: Task, b: Task): number {
  return (
    a.position - b.position ||
    priorityRank(b.priority) - priorityRank(a.priority) ||
    a.title.localeCompare(b.title)
  );
}

export function dateValue(value: string | null | undefined): number | null {
  if (!value) return null;
  const time = new Date(
    value.includes('T') ? value : `${value}T00:00:00Z`
  ).getTime();
  return Number.isNaN(time) ? null : time;
}

export function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}
