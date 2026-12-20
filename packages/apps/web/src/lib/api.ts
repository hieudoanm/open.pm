export const API_URL =
  process.env.NEXT_PUBLIC_PM_API_URL ??
  (process.env.NODE_ENV === 'development' ? 'http://localhost:8080' : '');

interface ApiErrorBody {
  error?: string;
}

export function currentWorkspaceId(): string | null {
  if (typeof window === 'undefined') {
    return null;
  }
  return window.localStorage.getItem('openpm-workspace');
}

export function setCurrentWorkspaceId(id: string) {
  window.localStorage.setItem('openpm-workspace', id);
}

export async function api<T>(path: string, init: RequestInit = {}): Promise<T> {
  const headers = new Headers(init.headers);
  if (typeof init.body === 'string' && !headers.has('Content-Type')) {
    headers.set('Content-Type', 'application/json');
  }
  const workspaceId = currentWorkspaceId();
  if (workspaceId && !headers.has('x-workspace-id')) {
    headers.set('x-workspace-id', workspaceId);
  }
  const response = await fetch(`${API_URL}${path}`, {
    ...init,
    headers,
    cache: 'no-store',
    credentials: 'include',
  });
  if (response.status === 204) {
    return undefined as T;
  }
  const text = await response.text();
  const body: unknown = text ? JSON.parse(text) : undefined;
  if (!response.ok) {
    const message =
      body && typeof body === 'object' && 'error' in body
        ? (body as ApiErrorBody).error
        : `${response.status} ${response.statusText}`;
    throw new Error(message ?? 'API request failed');
  }
  return body as T;
}

export function post<T>(path: string, payload: unknown): Promise<T> {
  return api<T>(path, { method: 'POST', body: JSON.stringify(payload) });
}

export function patch<T>(path: string, payload: unknown): Promise<T> {
  return api<T>(path, { method: 'PATCH', body: JSON.stringify(payload) });
}

export function remove(path: string): Promise<void> {
  return api<void>(path, { method: 'DELETE' });
}

// ---- Trello-parity features: checklists, votes, automation, templates, presence ----

import type {
  AutomationLogEntry,
  AutomationRule,
  Checklist,
  ChecklistItem,
  PresenceEntry,
  Project,
  ProjectTemplate,
  Task,
} from './types';

export function listChecklists(taskId: string): Promise<Checklist[]> {
  return api<Checklist[]>(`/api/tasks/${taskId}/checklists`);
}

export function createChecklist(taskId: string, title: string): Promise<Checklist> {
  return post<Checklist>(`/api/tasks/${taskId}/checklists`, { title });
}

export function deleteChecklist(id: string): Promise<void> {
  return remove(`/api/checklists/${id}`);
}

export function addChecklistItem(checklistId: string, title: string): Promise<ChecklistItem> {
  return post<ChecklistItem>(`/api/checklists/${checklistId}/items`, { title });
}

export function updateChecklistItem(
  id: string,
  payload: { title?: string; done?: boolean },
): Promise<ChecklistItem> {
  return patch<ChecklistItem>(`/api/checklist-items/${id}`, payload);
}

export function deleteChecklistItem(id: string): Promise<void> {
  return remove(`/api/checklist-items/${id}`);
}

export function voteTask(taskId: string, memberId: string): Promise<void> {
  return post<void>(`/api/tasks/${taskId}/vote`, { member_id: memberId });
}

export function unvoteTask(taskId: string, memberId: string): Promise<void> {
  return remove(`/api/tasks/${taskId}/vote/${memberId}`);
}

export function duplicateTask(taskId: string): Promise<Task> {
  return post<Task>(`/api/tasks/${taskId}/duplicate`, {});
}

export function duplicateProject(projectId: string): Promise<Project> {
  return post<Project>(`/api/projects/${projectId}/duplicate`, {});
}

export function attachLink(taskId: string, url: string, label?: string): Promise<unknown> {
  return post(`/api/tasks/${taskId}/link-attachment`, { url, label: label ?? null });
}

export function listAutomationRules(projectId: string): Promise<AutomationRule[]> {
  return api<AutomationRule[]>(`/api/projects/${projectId}/automation`);
}

export function automationLog(projectId: string): Promise<AutomationLogEntry[]> {
  return api<AutomationLogEntry[]>(`/api/projects/${projectId}/automation/log`);
}

export function createAutomationRule(payload: {
  project_id: string;
  name: string;
  trigger_type: string;
  trigger_config: Record<string, unknown>;
  action_type: string;
  action_config: Record<string, unknown>;
}): Promise<AutomationRule> {
  return post<AutomationRule>('/api/automation', payload);
}

export function updateAutomationRule(
  id: string,
  payload: { name?: string; enabled?: boolean },
): Promise<AutomationRule> {
  return patch<AutomationRule>(`/api/automation/${id}`, payload);
}

export function deleteAutomationRule(id: string): Promise<void> {
  return remove(`/api/automation/${id}`);
}

export function listTemplates(): Promise<ProjectTemplate[]> {
  return api<ProjectTemplate[]>('/api/templates');
}

export function instantiateTemplate(
  templateId: string,
  key: string,
  name: string,
): Promise<Project> {
  return post<Project>('/api/templates/instantiate', { template_id: templateId, key, name });
}

export function heartbeatPresence(view: string): Promise<void> {
  return post<void>('/api/presence', { view });
}

export function listPresence(view?: string): Promise<PresenceEntry[]> {
  const suffix = view ? `?view=${encodeURIComponent(view)}` : '';
  return api<PresenceEntry[]>(`/api/presence${suffix}`);
}
