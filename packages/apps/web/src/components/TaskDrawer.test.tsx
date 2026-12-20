import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { Comment } from '@/lib/types';
import {
  label,
  makeTask,
  member,
  project,
  secondLabel,
  secondMember,
  sprint,
  task,
  user,
  attachment,
} from '@/test/fixtures';

import TaskDrawer from './TaskDrawer';

const {
  apiMock,
  postMock,
  removeMock,
  listChecklistsMock,
  voteTaskMock,
  unvoteTaskMock,
  duplicateTaskMock,
  attachLinkMock,
} = vi.hoisted(() => ({
  apiMock: vi.fn(),
  postMock: vi.fn(),
  removeMock: vi.fn(),
  listChecklistsMock: vi.fn(),
  voteTaskMock: vi.fn(),
  unvoteTaskMock: vi.fn(),
  duplicateTaskMock: vi.fn(),
  attachLinkMock: vi.fn(),
}));

vi.mock('@/lib/api', () => ({
  API_URL: 'http://localhost:8080',
  api: apiMock,
  post: postMock,
  remove: removeMock,
  listChecklists: listChecklistsMock,
  voteTask: voteTaskMock,
  unvoteTask: unvoteTaskMock,
  duplicateTask: duplicateTaskMock,
  attachLink: attachLinkMock,
}));

const comment: Comment = {
  id: 'c1',
  task_id: task.id,
  author_id: member.id,
  body: 'Existing decision',
  created_at: '2026-01-01T12:00:00Z',
  updated_at: null,
};

function renderDrawer(
  overrides: Partial<Parameters<typeof TaskDrawer>[0]> = {}
) {
  const props: Parameters<typeof TaskDrawer>[0] = {
    task,
    tasks: [task],
    project,
    sprint,
    members: [member, secondMember],
    labels: [label, secondLabel],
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

describe('TaskDrawer', () => {
  beforeEach(() => {
    apiMock.mockReset();
    postMock.mockReset();
    removeMock.mockReset();
    listChecklistsMock.mockReset().mockResolvedValue([]);
    voteTaskMock.mockReset().mockResolvedValue(undefined);
    unvoteTaskMock.mockReset().mockResolvedValue(undefined);
    duplicateTaskMock.mockReset().mockResolvedValue(task);
    attachLinkMock.mockReset().mockResolvedValue({});
    apiMock.mockImplementation((path: string, init?: { method?: string }) => {
      if (init?.method === 'POST')
        return Promise.resolve({
          ...attachment,
          id: 'file2',
          filename: 'evidence.txt',
        });
      return Promise.resolve(
        path.includes('/comments') ? [comment] : [attachment]
      );
    });
  });

  it('loads comments and forwards task actions', async () => {
    const props = renderDrawer();

    expect(screen.getByText('Loading comments…')).toBeTruthy();
    expect(await screen.findByText('Existing decision')).toBeTruthy();
    expect(apiMock).toHaveBeenCalledWith(`/api/tasks/${task.id}/comments`);

    fireEvent.click(screen.getByLabelText('Edit task'));
    expect(props.onEdit).toHaveBeenCalledWith(task);
    fireEvent.click(screen.getByLabelText('Delete task'));
    expect(props.onDelete).toHaveBeenCalledWith(task);
    fireEvent.click(screen.getAllByLabelText('Close')[0]);
    expect(props.onClose).toHaveBeenCalled();
    fireEvent.click(screen.getByLabelText('Close task details'));
    expect(props.onClose).toHaveBeenCalledTimes(2);

    fireEvent.change(screen.getByLabelText('Status'), {
      target: { value: 'in_progress' },
    });
    expect(props.onUpdate).toHaveBeenCalledWith(task.id, {
      status: 'in_progress',
    });
    fireEvent.change(screen.getByLabelText('Priority'), {
      target: { value: 'urgent' },
    });
    expect(props.onUpdate).toHaveBeenCalledWith(task.id, {
      priority: 'urgent',
    });
  });

  it('submits comments and refreshes workspace data', async () => {
    const created = {
      ...comment,
      id: 'c2',
      author_id: null,
      body: 'Ship this',
    };
    postMock.mockResolvedValue(created);
    const props = renderDrawer();
    await screen.findByText('Existing decision');

    const textarea = screen.getByPlaceholderText(
      'Write a comment — markdown supported, @mention people to notify them'
    );
    fireEvent.change(textarea, { target: { value: '   ' } });
    fireEvent.submit(textarea.closest('form') as HTMLFormElement);
    expect(postMock).not.toHaveBeenCalled();

    fireEvent.change(textarea, { target: { value: 'Ship this' } });
    fireEvent.change(screen.getByDisplayValue(member.name), {
      target: { value: '' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Comment' }));

    await waitFor(() =>
      expect(postMock).toHaveBeenCalledWith(`/api/tasks/${task.id}/comments`, {
        body: 'Ship this',
        author_id: null,
      })
    );
    await waitFor(() => expect(props.onChanged).toHaveBeenCalled());
    expect(await screen.findByText('Ship this')).toBeTruthy();
    expect(textarea).toHaveProperty('value', '');
  });

  it('surfaces comment submission failures', async () => {
    postMock.mockRejectedValue(new Error('comment failed'));
    renderDrawer();
    await screen.findByText('Existing decision');

    fireEvent.change(
      screen.getByPlaceholderText('Write a comment — markdown supported, @mention people to notify them'),
      {
        target: { value: 'Nope' },
      }
    );
    fireEvent.click(screen.getByRole('button', { name: 'Comment' }));
    expect(await screen.findByText('comment failed')).toBeTruthy();
  });

  it('surfaces loading failures and renders sparse task metadata', async () => {
    apiMock.mockRejectedValue('plain failure');
    renderDrawer({
      task: makeTask({
        description: '',
        assignee_id: null,
        reporter_id: null,
        sprint_id: null,
        labels: [],
        due_date: '2000-01-01',
      }),
      project: undefined,
      sprint: undefined,
    });

    expect(await screen.findByText('Unable to load comments')).toBeTruthy();
    expect(screen.getByText('No description yet.')).toBeTruthy();
    expect(screen.getByText('Unassigned')).toBeTruthy();
    expect(screen.getAllByText('Unknown').length).toBeGreaterThan(0);
    expect(screen.getByText('No sprint')).toBeTruthy();
    expect(screen.getByText('overdue')).toBeTruthy();
  });

  it('uploads, renders and deletes attachments', async () => {
    const props = renderDrawer();

    expect(await screen.findByText('requirements.pdf')).toBeTruthy();
    expect(screen.getByText(/2 KiB/)).toBeTruthy();
    expect(
      screen.getByLabelText('Download requirements.pdf').getAttribute('href')
    ).toBe(`http://localhost:8080/api/attachments/${attachment.id}/download`);

    const file = new File(['updated'], 'evidence.txt', { type: 'text/plain' });
    fireEvent.change(screen.getByLabelText('Upload'), {
      target: { files: [file] },
    });
    await waitFor(() =>
      expect(
        apiMock.mock.calls.some(
          (call) =>
            call[0] === `/api/tasks/${task.id}/attachments` &&
            call[1]?.method === 'POST' &&
            call[1]?.body instanceof FormData
        )
      ).toBe(true)
    );
    await waitFor(() => expect(props.onChanged).toHaveBeenCalled());

    removeMock.mockResolvedValue(undefined);
    fireEvent.click(screen.getByLabelText('Delete requirements.pdf'));
    await waitFor(() =>
      expect(removeMock).toHaveBeenCalledWith(
        `/api/attachments/${attachment.id}`
      )
    );
    await waitFor(() =>
      expect(screen.queryByText('requirements.pdf')).not.toBeTruthy()
    );
  });

  it('hides mutation controls for viewers', async () => {
    renderDrawer({
      currentUser: { ...user, role: 'viewer', member_id: null },
      canWrite: false,
    });

    expect(await screen.findByText('requirements.pdf')).toBeTruthy();
    expect(screen.queryByLabelText('Edit task')).not.toBeTruthy();
    expect(screen.queryByLabelText('Delete task')).not.toBeTruthy();
    expect(screen.queryByLabelText('Upload')).not.toBeTruthy();
    expect(screen.queryByLabelText('Delete requirements.pdf')).not.toBeTruthy();
    expect(
      screen.queryByPlaceholderText('Write a comment — markdown supported, @mention people to notify them')
    ).not.toBeTruthy();
    expect(screen.getByLabelText('Status')).toHaveProperty('disabled', true);
    expect(screen.getByLabelText('Priority')).toHaveProperty('disabled', true);
  });

});
