import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { Comment } from '@/lib/types';
import {
  attachment,
  label,
  makeTask,
  member,
  project,
  secondMember,
  sprint,
  task,
  user,
} from '@/test/fixtures';

import TaskDrawer from './TaskDrawer';

const { apiMock, postMock, removeMock } = vi.hoisted(() => ({
  apiMock: vi.fn(),
  postMock: vi.fn(),
  removeMock: vi.fn(),
}));

vi.mock('@/lib/api', () => ({
  API_URL: 'http://localhost:8080',
  api: apiMock,
  post: postMock,
  remove: removeMock,
  listChecklists: vi.fn().mockResolvedValue([]),
  voteTask: vi.fn().mockResolvedValue(undefined),
  unvoteTask: vi.fn().mockResolvedValue(undefined),
  duplicateTask: vi.fn().mockResolvedValue({}),
  attachLink: vi.fn().mockResolvedValue({}),
  heartbeatPresence: vi.fn().mockResolvedValue(undefined),
  listPresence: vi.fn().mockResolvedValue([]),
  listTemplates: vi.fn().mockResolvedValue([]),
  instantiateTemplate: vi.fn().mockResolvedValue({}),
  duplicateProject: vi.fn().mockResolvedValue({}),
  listAutomationRules: vi.fn().mockResolvedValue([]),
  automationLog: vi.fn().mockResolvedValue([]),
  createAutomationRule: vi.fn().mockResolvedValue({}),
  updateAutomationRule: vi.fn().mockResolvedValue({}),
  deleteAutomationRule: vi.fn().mockResolvedValue(undefined),
}));

const comment: Comment = {
  id: 'c1',
  task_id: task.id,
  author_id: member.id,
  body: 'A decision with **markdown**',
  created_at: '2026-01-01T12:00:00Z',
  updated_at: null,
};

const blockerTask = makeTask({
  id: 'blocker1',
  title: 'Blocking infrastructure',
  status: 'in_progress',
  position: 5,
});

function renderDrawer(
  overrides: Partial<Parameters<typeof TaskDrawer>[0]> = {}
) {
  const props: Parameters<typeof TaskDrawer>[0] = {
    task,
    tasks: [task, blockerTask],
    project,
    sprint,
    members: [member, secondMember],
    labels: [label],
    onClose: vi.fn(),
    onEdit: vi.fn(),
    onDelete: vi.fn().mockResolvedValue(undefined),
    onUpdate: vi.fn().mockResolvedValue(undefined),
    onChanged: vi.fn().mockResolvedValue(undefined),
    currentUser: user,
    canWrite: true,
    ...overrides,
  };
  render(<TaskDrawer {...props} />);
  return props;
}

function mockDrawerApi({
  blockers = [] as { id: string; title: string; status: string }[],
  blocking = [] as { id: string; title: string; status: string }[],
  watching = false,
  watchers = [] as string[],
} = {}) {
  apiMock.mockImplementation((path: string) => {
    if (path.includes('/dependencies'))
      return Promise.resolve({ blockers, blocking });
    if (path.includes('/watchers'))
      return Promise.resolve({ watching, watchers });
    if (path.includes('/comments')) return Promise.resolve([comment]);
    return Promise.resolve([attachment]);
  });
}

describe('TaskDrawer dependencies and watchers', () => {
  beforeEach(() => {
    apiMock.mockReset();
    postMock.mockReset();
    removeMock.mockReset();
    postMock.mockResolvedValue({});
    removeMock.mockResolvedValue(undefined);
  });

  it('shows empty dependency state and adds a blocker', async () => {
    mockDrawerApi();
    renderDrawer();
    expect(await screen.findByText('No dependencies.')).toBeTruthy();

    postMock.mockImplementation((path: string) => {
      if (path.includes('/dependencies')) {
        apiMock.mockImplementation((inner: string) => {
          if (inner.includes('/dependencies'))
            return Promise.resolve({
              blockers: [
                { id: blockerTask.id, title: blockerTask.title, status: 'in_progress' },
              ],
              blocking: [],
            });
          if (inner.includes('/watchers'))
            return Promise.resolve({ watching: false, watchers: [] });
          if (inner.includes('/comments')) return Promise.resolve([comment]);
          return Promise.resolve([attachment]);
        });
      }
      return Promise.resolve({});
    });

    fireEvent.change(screen.getByLabelText('Add blocking task'), {
      target: { value: blockerTask.id },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Add' }));
    await waitFor(() =>
      expect(postMock).toHaveBeenCalledWith(`/api/tasks/${task.id}/dependencies`, {
        blocker_id: blockerTask.id,
      })
    );
    expect(await screen.findByText('Blocked by')).toBeTruthy();
    expect(await screen.findByText('Blocking infrastructure')).toBeTruthy();
  });

  it('removes a blocker and renders blocking relationships', async () => {
    mockDrawerApi({
      blockers: [
        { id: blockerTask.id, title: blockerTask.title, status: 'in_progress' },
      ],
      blocking: [{ id: 'other', title: 'Downstream report', status: 'todo' }],
    });
    renderDrawer();
    expect(await screen.findByText('Blocking')).toBeTruthy();
    expect(screen.getByText('Downstream report')).toBeTruthy();

    fireEvent.click(screen.getByLabelText('Remove blocker Blocking infrastructure'));
    await waitFor(() =>
      expect(removeMock).toHaveBeenCalledWith(
        `/api/tasks/${task.id}/dependencies/${blockerTask.id}`
      )
    );
  });

  it('surfaces dependency cycle errors from the server', async () => {
    mockDrawerApi();
    postMock.mockImplementation((path: string) => {
      if (path.includes('/dependencies'))
        return Promise.reject(new Error('dependency would create a cycle'));
      return Promise.resolve({});
    });
    renderDrawer();
    await screen.findByText('No dependencies.');
    fireEvent.change(screen.getByLabelText('Add blocking task'), {
      target: { value: blockerTask.id },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Add' }));
    expect(
      await screen.findByText('dependency would create a cycle')
    ).toBeTruthy();
  });

  it('toggles watching on and off for the current member', async () => {
    mockDrawerApi({ watching: false, watchers: [] });
    renderDrawer();
    const watch = await screen.findByLabelText('Watch task');
    fireEvent.click(watch);
    await waitFor(() =>
      expect(postMock).toHaveBeenCalledWith(`/api/tasks/${task.id}/watchers`, {
        member_id: member.id,
      })
    );
  });

  it('stops watching when already subscribed', async () => {
    mockDrawerApi({ watching: true, watchers: [member.id] });
    renderDrawer();
    const watch = await screen.findByLabelText('Stop watching');
    fireEvent.click(watch);
    await waitFor(() =>
      expect(removeMock).toHaveBeenCalledWith(
        `/api/tasks/${task.id}/watchers/${member.id}`
      )
    );
  });

  it('renders recurrence and markdown comment bodies', async () => {
    mockDrawerApi();
    renderDrawer({
      task: makeTask({ recurrence: 'weekly' }),
    });
    expect((await screen.findAllByText('weekly')).length).toBeGreaterThan(0);
    // Comments render through the markdown renderer.
    expect(await screen.findByText('markdown')).toBeTruthy();
  });

  it('hides dependency editing for viewers', async () => {
    mockDrawerApi();
    renderDrawer({
      currentUser: { ...user, role: 'viewer', member_id: null },
      canWrite: false,
    });
    expect(await screen.findByText('No dependencies.')).toBeTruthy();
    expect(screen.queryByLabelText('Add blocking task')).toBeNull();
  });
});
