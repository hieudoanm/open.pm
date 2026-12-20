import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { WorkspaceState } from '@/lib/useWorkspace';
import {
  activity,
  dashboard,
  member,
  project,
  secondMember,
  secondProject,
  sprint,
  task,
  user,
  viewerUser,
  workspaceData,
} from '@/test/fixtures';

import WorkspaceApp from './WorkspaceApp';

const { useWorkspaceMock, apiMock, postMock, removeMock } = vi.hoisted(() => ({
  useWorkspaceMock: vi.fn(),
  apiMock: vi.fn(),
  postMock: vi.fn(),
  removeMock: vi.fn(),
}));

vi.mock('@/lib/useWorkspace', () => ({
  useWorkspace: useWorkspaceMock,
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

function workspaceState(
  overrides: Partial<WorkspaceState> = {}
): WorkspaceState {
  return {
    loading: false,
    mutating: false,
    error: null,
    members: [member, secondMember],
    projects: [project, secondProject],
    sprints: [sprint],
    labels: workspaceData.labels,
    milestones: [],
  createMilestone: vi.fn(),
  updateMilestone: vi.fn(),
  deleteMilestone: vi.fn(),
  tasks: workspaceData.tasks,
    activity: [activity],
    dashboard,
    refresh: vi.fn().mockResolvedValue(undefined),
    createProject: vi.fn().mockResolvedValue(undefined),
    updateProject: vi.fn().mockResolvedValue(undefined),
    deleteProject: vi.fn().mockResolvedValue(undefined),
    createMember: vi.fn().mockResolvedValue(undefined),
    deleteMember: vi.fn().mockResolvedValue(undefined),
    createSprint: vi.fn().mockResolvedValue(undefined),
    updateSprint: vi.fn().mockResolvedValue(undefined),
    deleteSprint: vi.fn().mockResolvedValue(undefined),
    createTask: vi.fn().mockResolvedValue(undefined),
    updateTask: vi.fn().mockResolvedValue(undefined),
    moveTask: vi.fn().mockResolvedValue(undefined),
    deleteTask: vi.fn().mockResolvedValue(undefined),
    ...overrides,
  };
}

function installBrowserMocks() {
  Object.defineProperty(window, 'matchMedia', {
    writable: true,
    value: vi.fn().mockImplementation((query: string) => ({
      matches: false,
      media: query,
      onchange: null,
      addListener: vi.fn(),
      removeListener: vi.fn(),
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
      dispatchEvent: vi.fn(),
    })),
  });
  Object.defineProperty(window, 'requestAnimationFrame', {
    writable: true,
    value: (callback: FrameRequestCallback) => {
      callback(0);
      return 1;
    },
  });
  Object.defineProperty(window, 'cancelAnimationFrame', {
    writable: true,
    value: vi.fn(),
  });
}

installBrowserMocks();

function renderWorkspace(currentUser = user) {
  return render(
    <WorkspaceApp user={currentUser} onLogout={vi.fn().mockResolvedValue(undefined)} />
  );
}

describe('WorkspaceApp', () => {
  beforeEach(() => {
    window.localStorage.clear();
    document.documentElement.dataset.theme = '';
    apiMock.mockReset();
    postMock.mockReset();
    removeMock.mockReset();
    apiMock.mockResolvedValue([]);
    useWorkspaceMock.mockReset();
    useWorkspaceMock.mockReturnValue(workspaceState());
  });

  it('renders loading, error and mutation states', () => {
    const { rerender } = renderWorkspace();
    useWorkspaceMock.mockReturnValue(
      workspaceState({ loading: true, mutating: true, error: 'offline' })
    );
    rerender(<WorkspaceApp user={user} onLogout={vi.fn()} />);

    expect(screen.getByText('Loading workspace…')).toBeTruthy();
    expect(screen.getByText('OpenPM API unavailable')).toBeTruthy();
    expect(screen.getByText('Disconnected')).toBeTruthy();
    expect(document.querySelector('progress.progress')).not.toBeNull();
  });

  it('navigates every workspace view and toggles the theme', async () => {
    renderWorkspace();

    await waitFor(() =>
      expect(document.documentElement.dataset.theme).toBe('openpm-light')
    );
    expect(screen.getByText('Delivery command center')).toBeTruthy();
    expect(screen.getByText('Connected')).toBeTruthy();

    fireEvent.click(screen.getByLabelText('Toggle theme'));
    expect(document.documentElement.dataset.theme).toBe('openpm-dark');
    expect(window.localStorage.getItem('openpm-theme')).toBe('dark');
    fireEvent.click(screen.getByLabelText('Toggle theme'));
    expect(document.documentElement.dataset.theme).toBe('openpm-light');

    fireEvent.click(screen.getByRole('button', { name: /Projects/ }));
    expect(screen.getByText('Portfolio and product areas')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: /Board/ }));
    expect(screen.getByText('Kanban board')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: /Table/ }));
    expect(screen.getByText('Operational table')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: /Roadmap/ }));
    expect(screen.getByText('Roadmap and sprint timeline')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: /Workload/ }));
    expect(screen.getByText('Capacity and workload')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: /Activity/ }));
    expect(screen.getByText('Activity and audit trail')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: /OpenPM/ }));
    expect(screen.getByText('Delivery command center')).toBeTruthy();
  });

  it('opens and closes task details from work', async () => {
    renderWorkspace();
    fireEvent.click(screen.getByText('Overdue bug'));

    expect(
      await screen.findByText(
        'No comments yet. Start the decision record here.'
      )
    ).toBeTruthy();
    fireEvent.click(screen.getAllByLabelText('Close')[0]);
    await waitFor(() =>
      expect(screen.queryByText('Workflow')).not.toBeTruthy()
    );
  });

  it('creates and edits work items through workspace mutations', async () => {
    const state = workspaceState();
    useWorkspaceMock.mockReturnValue(state);
    renderWorkspace();

    fireEvent.click(
      screen.getAllByRole('button', { name: /New work item/ })[0]
    );
    fireEvent.change(screen.getByLabelText('Title'), {
      target: { value: 'Created from shell' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Create work item' }));
    await waitFor(() =>
      expect(state.createTask).toHaveBeenCalledWith(
        expect.objectContaining({ title: 'Created from shell' })
      )
    );

    fireEvent.click(screen.getByText('Overdue bug'));
    fireEvent.click(await screen.findByLabelText('Edit task'));
    fireEvent.click(screen.getByRole('button', { name: 'Save changes' }));
    await waitFor(() =>
      expect(state.updateTask).toHaveBeenCalledWith(
        't2',
        expect.objectContaining({ title: 'Overdue bug' })
      )
    );
  });

  it('creates projects and opens a project form instead when no project exists', async () => {
    const state = workspaceState();
    useWorkspaceMock.mockReturnValue(state);
    const { unmount } = renderWorkspace();

    fireEvent.click(screen.getByRole('button', { name: /New project/ }));
    fireEvent.change(screen.getByLabelText('Key'), {
      target: { value: 'app' },
    });
    fireEvent.change(screen.getByLabelText('Name'), {
      target: { value: 'Application' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Create project' }));
    await waitFor(() =>
      expect(state.createProject).toHaveBeenCalledWith(
        expect.objectContaining({ key: 'APP', name: 'Application' })
      )
    );
    unmount();

    useWorkspaceMock.mockReturnValue(
      workspaceState({ projects: [], tasks: [] })
    );
    renderWorkspace();
    fireEvent.click(
      screen.getAllByRole('button', { name: /New work item/ })[0]
    );
    expect(screen.getByRole('heading', { name: 'New project' })).toBeTruthy();
  });

  it('forwards project archive, edit and deletion actions', async () => {
    const state = workspaceState();
    useWorkspaceMock.mockReturnValue(state);
    vi.spyOn(window, 'confirm').mockReturnValue(true);
    renderWorkspace();
    fireEvent.click(screen.getByRole('button', { name: /Projects/ }));

    fireEvent.click(screen.getAllByText('Archive')[0]);
    await waitFor(() =>
      expect(state.updateProject).toHaveBeenCalledWith(project.id, {
        status: 'archived',
      })
    );

    fireEvent.click(screen.getAllByText('Edit')[0]);
    fireEvent.click(screen.getByRole('button', { name: 'Save project' }));
    await waitFor(() =>
      expect(state.updateProject).toHaveBeenCalledWith(
        project.id,
        expect.objectContaining({ key: project.key })
      )
    );

    fireEvent.click(screen.getAllByText('Delete')[0]);
    await waitFor(() =>
      expect(state.deleteProject).toHaveBeenCalledWith(project.id)
    );
  });

  it('does not delete records when confirmation is cancelled', async () => {
    const state = workspaceState();
    useWorkspaceMock.mockReturnValue(state);
    vi.spyOn(window, 'confirm').mockReturnValue(false);
    renderWorkspace();
    fireEvent.click(screen.getByRole('button', { name: /Projects/ }));

    fireEvent.click(screen.getAllByText('Delete')[0]);
    expect(state.deleteProject).not.toHaveBeenCalled();
  });

  it('forwards board movement and table updates', async () => {
    const state = workspaceState();
    useWorkspaceMock.mockReturnValue(state);
    renderWorkspace();

    fireEvent.click(screen.getByRole('button', { name: /Board/ }));
    fireEvent.click(screen.getAllByLabelText('Move forward')[0]);
    expect(state.moveTask).toHaveBeenCalledWith(task.id, 'in_progress', 0);

    fireEvent.click(screen.getByRole('button', { name: /Table/ }));
    fireEvent.change(screen.getByDisplayValue('To do'), {
      target: { value: 'in_progress' },
    });
    expect(state.updateTask).toHaveBeenCalledWith(task.id, {
      status: 'in_progress',
    });
  });

  it('creates and edits sprints and forwards sprint deletion', async () => {
    const state = workspaceState();
    useWorkspaceMock.mockReturnValue(state);
    vi.spyOn(window, 'confirm').mockReturnValue(true);
    renderWorkspace();
    fireEvent.click(screen.getByRole('button', { name: /Roadmap/ }));

    fireEvent.click(screen.getAllByRole('button', { name: /New sprint/ })[0]);
    fireEvent.change(screen.getByLabelText('Name'), {
      target: { value: 'Sprint 99' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Create sprint' }));
    await waitFor(() =>
      expect(state.createSprint).toHaveBeenCalledWith(
        expect.objectContaining({ name: 'Sprint 99' })
      )
    );

    fireEvent.click(screen.getAllByText('Edit')[0]);
    fireEvent.click(screen.getByRole('button', { name: 'Save sprint' }));
    await waitFor(() =>
      expect(state.updateSprint).toHaveBeenCalledWith(
        sprint.id,
        expect.objectContaining({ name: sprint.name })
      )
    );

    fireEvent.click(screen.getAllByText('Delete')[0]);
    await waitFor(() =>
      expect(state.deleteSprint).toHaveBeenCalledWith(sprint.id)
    );
  });

  it('creates members and forwards member deletion', async () => {
    const state = workspaceState();
    useWorkspaceMock.mockReturnValue(state);
    vi.spyOn(window, 'confirm').mockReturnValue(true);
    renderWorkspace();
    fireEvent.click(screen.getByRole('button', { name: /Workload/ }));

    fireEvent.click(screen.getByRole('button', { name: /Add member/ }));
    fireEvent.change(screen.getByLabelText('Name'), {
      target: { value: 'New teammate' },
    });
    fireEvent.click(
      screen
        .getAllByRole('button', { name: 'Add member' })
        .at(-1) as HTMLElement
    );
    await waitFor(() =>
      expect(state.createMember).toHaveBeenCalledWith(
        expect.objectContaining({ name: 'New teammate' })
      )
    );

    fireEvent.click(screen.getAllByText('Remove')[0]);
    await waitFor(() =>
      expect(state.deleteMember).toHaveBeenCalledWith(member.id)
    );
  });

  it('deletes selected tasks after confirmation', async () => {
    const state = workspaceState();
    useWorkspaceMock.mockReturnValue(state);
    vi.spyOn(window, 'confirm').mockReturnValue(true);
    renderWorkspace();

    fireEvent.click(screen.getByText('Overdue bug'));
    fireEvent.click(await screen.findByLabelText('Delete task'));
    await waitFor(() => expect(state.deleteTask).toHaveBeenCalledWith('t2'));
    await waitFor(() =>
      expect(screen.queryByLabelText('Delete task')).not.toBeTruthy()
    );
  });

  it('applies the project scope across filtered views', () => {
    renderWorkspace();

    fireEvent.change(screen.getAllByDisplayValue('All projects')[0], {
      target: { value: project.id },
    });
    fireEvent.click(screen.getByRole('button', { name: /Board/ }));
    expect(screen.getAllByDisplayValue('CORE — Core Platform').length).toBe(2);
  });

  it('hides administration and mutation controls from viewers', async () => {
    renderWorkspace(viewerUser);

    expect(screen.queryByRole('button', { name: /Users/ })).not.toBeTruthy();
    expect(
      screen.queryByRole('button', { name: /New work item/ })
    ).not.toBeTruthy();
    expect(
      screen.queryByRole('button', { name: /New project/ })
    ).not.toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: /Projects/ }));
    expect(screen.queryByLabelText('Project actions')).not.toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: /Board/ }));
    expect(screen.queryAllByLabelText('Move forward')).toHaveLength(0);

    fireEvent.click(screen.getByRole('button', { name: /Table/ }));
    expect(screen.getByDisplayValue('To do')).toHaveProperty('disabled', true);

    fireEvent.click(screen.getByText('Overdue bug'));
    expect(await screen.findByText('Workflow')).toBeTruthy();
    expect(screen.queryByLabelText('Edit task')).not.toBeTruthy();
    expect(screen.queryByLabelText('Delete task')).not.toBeTruthy();
    expect(screen.queryByLabelText('Upload')).not.toBeTruthy();
  });

  it('exposes user administration to admins and signs out', async () => {
    const onLogout = vi.fn().mockResolvedValue(undefined);
    render(<WorkspaceApp user={user} onLogout={onLogout} />);

    fireEvent.click(screen.getByRole('button', { name: /Users/ }));
    expect(await screen.findByText('Users and roles')).toBeTruthy();
    expect(await screen.findByText('No users')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: 'Sign out' }));
    await waitFor(() => expect(onLogout).toHaveBeenCalled());
  });

});
