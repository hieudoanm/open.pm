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
} from '@/test/fixtures';

import TaskDrawer from './TaskDrawer';

const { apiMock, postMock } = vi.hoisted(() => ({
  apiMock: vi.fn(),
  postMock: vi.fn(),
}));

vi.mock('@/lib/api', () => ({
  api: apiMock,
  post: postMock,
}));

const comment: Comment = {
  id: 'c1',
  task_id: task.id,
  author_id: member.id,
  body: 'Existing decision',
  created_at: '2026-01-01T12:00:00Z',
};

function renderDrawer(
  overrides: Partial<Parameters<typeof TaskDrawer>[0]> = {}
) {
  const props: Parameters<typeof TaskDrawer>[0] = {
    task,
    project,
    sprint,
    members: [member, secondMember],
    labels: [label, secondLabel],
    onClose: vi.fn(),
    onEdit: vi.fn(),
    onDelete: vi.fn().mockResolvedValue(undefined),
    onUpdate: vi.fn().mockResolvedValue(undefined),
    onChanged: vi.fn().mockResolvedValue(undefined),
    ...overrides,
  };
  render(<TaskDrawer {...props} />);
  return props;
}

describe('TaskDrawer', () => {
  beforeEach(() => {
    apiMock.mockReset();
    postMock.mockReset();
    apiMock.mockResolvedValue([comment]);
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
      'Write a comment, decision or status update'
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
      screen.getByPlaceholderText('Write a comment, decision or status update'),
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
});
