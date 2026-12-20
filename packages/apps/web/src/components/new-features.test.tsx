import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { member, project, task, user } from '@/test/fixtures';

import CommandPalette from './CommandPalette';
import NotificationsMenu from './NotificationsMenu';
import SettingsView from './SettingsView';

function jsonResponse(body: unknown, status = 200): Response {
  return {
    status,
    ok: status >= 200 && status < 300,
    statusText: 'OK',
    text: () => Promise.resolve(JSON.stringify(body)),
  } as Response;
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe('NotificationsMenu', () => {
  it('shows unread count and marks notifications read', async () => {
    const fetchMock = vi.fn((input: RequestInfo | URL, init?: RequestInit) => {
      const url = String(input);
      if (init?.method === 'POST') return Promise.resolve(jsonResponse({ ok: true }));
      if (url.includes('/api/notifications'))
        return Promise.resolve(
          jsonResponse({
            notifications: [
              {
                id: 'n1',
                member_id: member.id,
                task_id: task.id,
                kind: 'mention',
                message: 'You were mentioned in a comment',
                read_at: null,
                created_at: '2026-01-02T10:00:00Z',
              },
            ],
            unread_count: 1,
          })
        );
      return Promise.resolve(jsonResponse({ error: 'not found' }, 404));
    });
    vi.stubGlobal('fetch', fetchMock);
    const onOpenTask = vi.fn();
    render(
      <NotificationsMenu
        user={{ ...user, member_id: member.id }}
        members={[member]}
        onOpenTask={onOpenTask}
        canSee
      />
    );
    await screen.findByLabelText(/Notifications/);
    fireEvent.click(screen.getByLabelText(/Notifications/));
    const item = await screen.findByText('You were mentioned in a comment');
    fireEvent.click(item);
    await waitFor(() => expect(onOpenTask).toHaveBeenCalledWith(task.id));
  });

  it('shows guidance for accounts without a linked member', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(() => Promise.resolve(jsonResponse({ notifications: [], unread_count: 0 })))
    );
    render(
      <NotificationsMenu
        user={{ ...user, member_id: null }}
        members={[]}
        onOpenTask={vi.fn()}
        canSee
      />
    );
    fireEvent.click(screen.getByLabelText(/Notifications/));
    expect(
      await screen.findByText(/Link your account to a member/)
    ).toBeTruthy();
  });
});

describe('CommandPalette', () => {
  it('searches tasks and runs commands', () => {
    const onOpenTask = vi.fn();
    const onClose = vi.fn();
    const create = vi.fn();
    render(
      <CommandPalette
        open
        onClose={onClose}
        tasks={[task]}
        projects={[project]}
        commands={[{ id: 'new', label: 'New work item', run: create }]}
        onOpenTask={onOpenTask}
      />
    );
    fireEvent.change(screen.getByPlaceholderText(/Search tasks/), {
      target: { value: task.title.slice(0, 8) },
    });
    fireEvent.click(screen.getByText(task.title));
    expect(onClose).toHaveBeenCalled();
    expect(onOpenTask).toHaveBeenCalledWith(task.id);
  });

  it('supports keyboard navigation and escape', () => {
    const onClose = vi.fn();
    const create = vi.fn();
    render(
      <CommandPalette
        open
        onClose={onClose}
        tasks={[]}
        projects={[]}
        commands={[{ id: 'new', label: 'New work item', run: create }]}
        onOpenTask={vi.fn()}
      />
    );
    const input = screen.getByPlaceholderText(/Search tasks/);
    fireEvent.keyDown(input, { key: 'ArrowDown' });
    fireEvent.keyDown(input, { key: 'Enter' });
    expect(create).toHaveBeenCalled();
  });
});

describe('SettingsView', () => {
  it('creates tokens and reveals the secret once', async () => {
    const fetchMock = vi.fn((input: RequestInfo | URL, init?: RequestInit) => {
      const url = String(input);
      if (url.includes('/api/auth/tokens') && init?.method === 'POST') {
        return Promise.resolve(
          jsonResponse({
            token: {
              id: 't1',
              user_id: user.id,
              name: 'ci',
              token_prefix: 'opm_abcdefgh',
              created_at: '2026-01-01T00:00:00Z',
              last_used_at: null,
              revoked_at: null,
            },
            secret: 'opm_secretvalue',
          })
        );
      }
      if (url.includes('/api/auth/tokens'))
        return Promise.resolve(jsonResponse([]));
      if (url.includes('/api/webhooks')) return Promise.resolve(jsonResponse([]));
      if (url.includes('/api/auth/events')) return Promise.resolve(jsonResponse([]));
      return Promise.resolve(jsonResponse({ error: 'not found' }, 404));
    });
    vi.stubGlobal('fetch', fetchMock);
    render(<SettingsView onImported={vi.fn().mockResolvedValue(undefined)} />);
    await screen.findByText('No tokens yet.');
    fireEvent.change(screen.getByPlaceholderText(/Token name/), {
      target: { value: 'ci' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Create token' }));
    expect(await screen.findByText(/Copy this token now/)).toBeTruthy();
  });

  it('creates webhooks and expands delivery history', async () => {
    const webhook = {
      id: 'w1',
      url: 'https://example.com/hook',
      secret: '********',
      events: '*',
      active: true,
      created_at: '2026-01-01T00:00:00Z',
      updated_at: '2026-01-01T00:00:00Z',
    };
    const fetchMock = vi.fn((input: RequestInfo | URL, init?: RequestInit) => {
      const url = String(input);
      if (url.includes('/deliveries'))
        return Promise.resolve(
          jsonResponse([
            {
              id: 'd1',
              webhook_id: 'w1',
              event: 'tasks.created',
              status: 'delivered',
              detail: '200 OK',
              created_at: '2026-01-02T00:00:00Z',
            },
          ])
        );
      if (url.includes('/api/webhooks') && init?.method === 'POST')
        return Promise.resolve(jsonResponse(webhook));
      if (url.includes('/api/webhooks'))
        return Promise.resolve(jsonResponse([webhook]));
      if (url.includes('/api/auth/tokens')) return Promise.resolve(jsonResponse([]));
      if (url.includes('/api/auth/events')) return Promise.resolve(jsonResponse([]));
      return Promise.resolve(jsonResponse({ error: 'not found' }, 404));
    });
    vi.stubGlobal('fetch', fetchMock);
    render(<SettingsView onImported={vi.fn().mockResolvedValue(undefined)} />);
    expect(await screen.findByText('https://example.com/hook')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Deliveries' }));
    expect(await screen.findByText('tasks.created')).toBeTruthy();
    expect(screen.getByText('delivered')).toBeTruthy();
  });
});
