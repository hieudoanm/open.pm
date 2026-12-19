import { act, renderHook, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { dashboard, workspaceData } from '@/test/fixtures';

import { useWorkspace } from './useWorkspace';

function jsonResponse(body: unknown, status = 200): Response {
  return {
    status,
    ok: status >= 200 && status < 300,
    statusText: status === 200 ? 'OK' : 'Error',
    text: () => Promise.resolve(JSON.stringify(body)),
  } as Response;
}

function emptyResponse(): Response {
  return {
    status: 204,
    ok: true,
    statusText: 'No Content',
    text: () => Promise.resolve(''),
  } as Response;
}

function installWorkspaceFetch() {
  const fetchMock = vi.fn((input: RequestInfo | URL, init?: RequestInit) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    if (method !== 'GET') {
      return Promise.resolve(
        method === 'DELETE' ? emptyResponse() : jsonResponse({ ok: true })
      );
    }
    if (url.includes('/api/members'))
      return Promise.resolve(jsonResponse(workspaceData.members));
    if (url.includes('/api/projects'))
      return Promise.resolve(jsonResponse(workspaceData.projects));
    if (url.includes('/api/sprints'))
      return Promise.resolve(jsonResponse(workspaceData.sprints));
    if (url.includes('/api/labels'))
      return Promise.resolve(jsonResponse(workspaceData.labels));
    if (url.includes('/api/tasks'))
      return Promise.resolve(jsonResponse(workspaceData.tasks));
    if (url.includes('/api/activity'))
      return Promise.resolve(jsonResponse(workspaceData.activity));
    if (url.includes('/api/dashboard'))
      return Promise.resolve(jsonResponse(dashboard));
    return Promise.resolve(jsonResponse({ error: 'not found' }, 404));
  });
  vi.stubGlobal('fetch', fetchMock);
  return fetchMock;
}

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('useWorkspace', () => {
  it('loads workspace collections and exposes mutation helpers', async () => {
    const fetchMock = installWorkspaceFetch();
    const { result } = renderHook(() => useWorkspace());

    expect(result.current.loading).toBe(true);
    await waitFor(() => expect(result.current.loading).toBe(false));
    expect(result.current.error).toBeNull();
    expect(result.current.members).toHaveLength(2);
    expect(result.current.projects).toHaveLength(2);
    expect(result.current.sprints).toHaveLength(1);
    expect(result.current.labels).toHaveLength(2);
    expect(result.current.tasks).toHaveLength(3);
    expect(result.current.activity).toHaveLength(1);
    expect(result.current.dashboard?.project_count).toBe(2);

    await act(async () => {
      await result.current.refresh();
    });
    await act(async () => {
      await result.current.createProject({
        key: 'new',
        name: 'New',
        description: '',
        status: 'active',
        lead_id: null,
        color: '#000000',
        start_date: null,
        due_date: null,
      });
    });
    await act(async () => {
      await result.current.updateProject('p1', { name: 'Updated' });
    });
    await act(async () => {
      await result.current.deleteProject('p1');
    });
    await act(async () => {
      await result.current.createMember({
        name: 'New member',
        email: '',
        role: '',
        avatar_color: '#000000',
        weekly_capacity: 40,
      });
    });
    await act(async () => {
      await result.current.deleteMember('m1');
    });
    await act(async () => {
      await result.current.createSprint({
        project_id: 'p1',
        name: 'Sprint',
        goal: '',
        status: 'planned',
        start_date: null,
        end_date: null,
      });
    });
    await act(async () => {
      await result.current.updateSprint('s1', { status: 'completed' });
    });
    await act(async () => {
      await result.current.deleteSprint('s1');
    });
    await act(async () => {
      await result.current.createTask({
        project_id: 'p1',
        title: 'Task',
        description: '',
        status: 'todo',
        priority: 'medium',
        kind: 'task',
        sprint_id: null,
        parent_id: null,
        assignee_id: null,
        reporter_id: null,
        estimate: 1,
        start_date: null,
        due_date: null,
        labels: [],
      });
    });
    await act(async () => {
      await result.current.updateTask('t1', { title: 'Updated' });
    });
    await act(async () => {
      await result.current.moveTask('t1', 'done', 0);
    });
    await act(async () => {
      await result.current.deleteTask('t1');
    });

    const methods = fetchMock.mock.calls.map(
      (call) => (call[1] as RequestInit | undefined)?.method ?? 'GET'
    );
    for (const method of ['POST', 'PATCH', 'DELETE']) {
      expect(methods).toContain(method);
    }
    expect(result.current.mutating).toBe(false);
  });

  it('surfaces initial load failures', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(jsonResponse({ error: 'API offline' }, 500))
    );
    const { result } = renderHook(() => useWorkspace());

    await waitFor(() => expect(result.current.loading).toBe(false));
    expect(result.current.error).toBe('API offline');
  });

  it('surfaces mutation failures and resets mutating state', async () => {
    installWorkspaceFetch();
    const { result } = renderHook(() => useWorkspace());
    await waitFor(() => expect(result.current.loading).toBe(false));

    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(jsonResponse({ error: 'write failed' }, 400))
    );
    await act(async () => {
      await expect(result.current.deleteTask('t1')).rejects.toThrow(
        'write failed'
      );
    });
    expect(result.current.error).toBe('write failed');
    expect(result.current.mutating).toBe(false);
  });
});
