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
