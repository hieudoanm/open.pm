import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { Comment } from '@/lib/types';
import {
  attachment,
  label,
  makeTask,
  member,
  project,
  secondProject,
  sprint,
  task,
  user,
} from '@/test/fixtures';

import TaskDrawer from './TaskDrawer';
import ProjectsView from './ProjectsView';

const {
  apiMock,
  postMock,
  removeMock,
  listChecklistsMock,
  voteTaskMock,
  unvoteTaskMock,
  duplicateTaskMock,
  attachLinkMock,
  duplicateProjectMock,
  listTemplatesMock,
  listAutomationRulesMock,
  automationLogMock,
} = vi.hoisted(() => ({
  apiMock: vi.fn(),
  postMock: vi.fn(),
  removeMock: vi.fn(),
  listChecklistsMock: vi.fn(),
  voteTaskMock: vi.fn(),
  unvoteTaskMock: vi.fn(),
  duplicateTaskMock: vi.fn(),
  attachLinkMock: vi.fn(),
  duplicateProjectMock: vi.fn(),
  listTemplatesMock: vi.fn(),
  listAutomationRulesMock: vi.fn(),
  automationLogMock: vi.fn(),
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
  duplicateProject: duplicateProjectMock,
  listTemplates: listTemplatesMock,
  instantiateTemplate: vi.fn().mockResolvedValue({}),
  listAutomationRules: listAutomationRulesMock,
  automationLog: automationLogMock,
  createAutomationRule: vi.fn().mockResolvedValue({}),
  updateAutomationRule: vi.fn().mockResolvedValue({}),
  deleteAutomationRule: vi.fn().mockResolvedValue(undefined),
}));

const comment: Comment = {
  id: 'c1',
  task_id: task.id,
  author_id: member.id,
  body: 'note',
  created_at: '2026-01-01T12:00:00Z',
  updated_at: null,
};

function renderDrawer(overrides: Partial<Parameters<typeof TaskDrawer>[0]> = {}) {
  const props: Parameters<typeof TaskDrawer>[0] = {
    task,
    tasks: [task],
    project,
    sprint,
    members: [member],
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

describe('TaskDrawer trello-parity features', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    listChecklistsMock.mockResolvedValue([]);
    apiMock.mockImplementation((path: string) =>
      Promise.resolve(path.includes('/comments') ? [comment] : [attachment])
    );
  });

  it('votes and unvotes a task', async () => {
    const props = renderDrawer();
    voteTaskMock.mockResolvedValue(undefined);
    fireEvent.click(screen.getByLabelText('Vote for task'));
    await waitFor(() => expect(voteTaskMock).toHaveBeenCalledWith(task.id, user.member_id));
    await waitFor(() => expect(props.onChanged).toHaveBeenCalled());
  });

  it('removes a vote when already voted', async () => {
    const votedTask = makeTask({ voter_ids: [user.member_id ?? ''], vote_count: 1 });
    renderDrawer({ task: votedTask });
    unvoteTaskMock.mockResolvedValue(undefined);
    fireEvent.click(screen.getByLabelText('Remove vote'));
    await waitFor(() =>
      expect(unvoteTaskMock).toHaveBeenCalledWith(votedTask.id, user.member_id)
    );
  });

  it('surfaces vote errors', async () => {
    renderDrawer();
    voteTaskMock.mockRejectedValue(new Error('vote failed'));
    fireEvent.click(screen.getByLabelText('Vote for task'));
    expect(await screen.findByText('vote failed')).toBeTruthy();
  });

  it('duplicates the task and closes the drawer', async () => {
    const props = renderDrawer();
    duplicateTaskMock.mockResolvedValue(makeTask({ id: 't-copy' }));
    fireEvent.click(screen.getByLabelText('Duplicate task'));
    await waitFor(() => expect(duplicateTaskMock).toHaveBeenCalledWith(task.id));
    await waitFor(() => expect(props.onClose).toHaveBeenCalled());
  });

  it('surfaces duplicate errors without closing', async () => {
    const props = renderDrawer();
    duplicateTaskMock.mockRejectedValue(new Error('duplicate failed'));
    fireEvent.click(screen.getByLabelText('Duplicate task'));
    expect(await screen.findByText('duplicate failed')).toBeTruthy();
    expect(props.onClose).not.toHaveBeenCalled();
  });

  it('attaches a link and refreshes attachments', async () => {
    renderDrawer();
    attachLinkMock.mockResolvedValue({});
    fireEvent.change(screen.getByLabelText('Link URL'), {
      target: { value: 'https://example.com/spec' },
    });
    fireEvent.change(screen.getByLabelText('Link label'), {
      target: { value: 'Spec' },
    });
    fireEvent.click(screen.getByText('Attach link'));
    await waitFor(() =>
      expect(attachLinkMock).toHaveBeenCalledWith(task.id, 'https://example.com/spec', 'Spec')
    );
  });

  it('surfaces link errors', async () => {
    renderDrawer();
    attachLinkMock.mockRejectedValue(new Error('link failed'));
    fireEvent.change(screen.getByLabelText('Link URL'), {
      target: { value: 'https://example.com/x' },
    });
    fireEvent.click(screen.getByText('Attach link'));
    expect(await screen.findByText('link failed')).toBeTruthy();
  });

  it('renders link attachments with external links', async () => {
    const linkAttachment = {
      ...attachment,
      id: 'link1',
      external_url: 'https://example.com/design',
      filename: 'Design file',
    };
    apiMock.mockImplementation((path: string) =>
      Promise.resolve(path.includes('/comments') ? [comment] : [linkAttachment])
    );
    renderDrawer();
    expect(await screen.findByText('Design file')).toBeTruthy();
    expect(screen.getByText('https://example.com/design')).toBeTruthy();
  });

  it('selects and clears cover colors', async () => {
    const props = renderDrawer();
    fireEvent.click(screen.getByLabelText('red cover'));
    expect(props.onUpdate).toHaveBeenCalledWith(task.id, { cover_color: '#ef4444' });

    const covered = makeTask({ cover_color: '#ef4444' });
    const coveredProps = renderDrawer({ task: covered });
    const redButtons = screen.getAllByLabelText('red cover');
    fireEvent.click(redButtons[redButtons.length - 1]);
    expect(coveredProps.onUpdate).toHaveBeenCalledWith(covered.id, { cover_color: null });
  });
});

describe('ProjectsView templates duplication and automation', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    listTemplatesMock.mockResolvedValue([
      {
        id: 'kanban',
        name: 'Kanban',
        description: 'Flow',
        key: 'KAN',
        color: '#3b82f6',
        labels: [],
        starter_tasks: ['One'],
      },
    ]);
    listAutomationRulesMock.mockResolvedValue([]);
    automationLogMock.mockResolvedValue([]);
  });

  function renderView(overrides: Partial<Parameters<typeof ProjectsView>[0]> = {}) {
    const props: Parameters<typeof ProjectsView>[0] = {
      projects: [project, secondProject],
      members: [member],
      dashboard: null,
      onNewProject: vi.fn(),
      onEditProject: vi.fn(),
      onArchiveProject: vi.fn().mockResolvedValue(undefined),
      onDeleteProject: vi.fn().mockResolvedValue(undefined),
      onChanged: vi.fn().mockResolvedValue(undefined),
      canAdmin: true,
      ...overrides,
    };
    render(<ProjectsView {...props} />);
    return props;
  }

  it('opens the template picker from the header', async () => {
    renderView();
    fireEvent.click(screen.getByText('From template'));
    expect(await screen.findByText('New project from template')).toBeTruthy();
    expect(await screen.findByText('Kanban')).toBeTruthy();
    fireEvent.click(screen.getByLabelText('Close'));
    await waitFor(() =>
      expect(screen.queryByText('New project from template')).toBeNull()
    );
  });

  it('duplicates a project from the card menu', async () => {
    const props = renderView();
    duplicateProjectMock.mockResolvedValue(secondProject);
    const duplicateButtons = await screen.findAllByText('Duplicate');
    fireEvent.click(duplicateButtons[0]);
    await waitFor(() => expect(duplicateProjectMock).toHaveBeenCalledWith(project.id));
    await waitFor(() => expect(props.onChanged).toHaveBeenCalled());
  });

  it('surfaces duplicate errors', async () => {
    renderView();
    duplicateProjectMock.mockRejectedValue(new Error('duplicate failed'));
    const duplicateButtons = await screen.findAllByText('Duplicate');
    fireEvent.click(duplicateButtons[0]);
    expect(await screen.findByText('duplicate failed')).toBeTruthy();
  });

  it('opens the automation modal from the card menu', async () => {
    renderView();
    const automationButtons = await screen.findAllByText('Automation');
    fireEvent.click(automationButtons[0]);
    expect(
      await screen.findByText(`${project.name} — automation`)
    ).toBeTruthy();
    expect(await screen.findByTestId('automation-panel')).toBeTruthy();
    fireEvent.click(screen.getByLabelText('Close automation'));
    await waitFor(() =>
      expect(screen.queryByText(`${project.name} — automation`)).toBeNull()
    );
  });

  it('hides admin actions for non-admins', () => {
    renderView({ canAdmin: false });
    expect(screen.queryByText('From template')).toBeNull();
    expect(screen.queryByText('New project')).toBeNull();
  });
});
