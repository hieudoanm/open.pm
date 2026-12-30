import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import {
  activity,
  dashboard,
  member,
  project,
  secondMember,
  sprint,
  user,
  workspaceData,
} from '@/test/fixtures';
import type { WorkspaceState } from '@/lib/useWorkspace';

import SettingsView from './SettingsView';
import WorkspaceApp from './WorkspaceApp';

const { useWorkspaceMock, apiMock, postMock, removeMock, patchMock } = vi.hoisted(
  () => ({
    useWorkspaceMock: vi.fn(),
    apiMock: vi.fn(),
    postMock: vi.fn(),
    removeMock: vi.fn(),
    patchMock: vi.fn(),
  })
);

vi.mock('@/lib/useWorkspace', () => ({
  useWorkspace: useWorkspaceMock,
}));

vi.mock('@/lib/api', () => ({
  API_URL: 'http://localhost:8080',
  api: apiMock,
  post: postMock,
  patch: patchMock,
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

function jsonResponse(body: unknown, status = 200): Response {
  return {
    status,
    ok: status >= 200 && status < 300,
    statusText: 'OK',
    text: () => Promise.resolve(JSON.stringify(body)),
    json: () => Promise.resolve(body),
    headers: new Headers(),
  } as Response;
}

function workspaceState(
  overrides: Partial<WorkspaceState> = {}
): WorkspaceState {
  return {
    loading: false,
    mutating: false,
    error: null,
    members: [member, secondMember],
    projects: [project],
    sprints: [sprint],
    labels: workspaceData.labels,
    milestones: [],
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
    createMilestone: vi.fn().mockResolvedValue(undefined),
    updateMilestone: vi.fn().mockResolvedValue(undefined),
    deleteMilestone: vi.fn().mockResolvedValue(undefined),
    ...overrides,
  } as WorkspaceState;
}

function installBrowserMocks() {
  Object.defineProperty(window, 'matchMedia', {
    writable: true,
    value: vi.fn().mockImplementation((query: string) => ({
      matches: false,
      media: query,
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
    })),
  });
}

beforeEach(() => {
  installBrowserMocks();
  window.localStorage.clear();
  document.documentElement.dataset.theme = '';
  apiMock.mockReset().mockResolvedValue([]);
  postMock.mockReset().mockResolvedValue({});
  removeMock.mockReset().mockResolvedValue(undefined);
  patchMock.mockReset().mockResolvedValue({});
  useWorkspaceMock.mockReset();
  useWorkspaceMock.mockReturnValue(workspaceState());
});

describe('WorkspaceApp shortcuts and command palette', () => {
  it('opens the command palette with ctrl+K and closes it', async () => {
    render(<WorkspaceApp user={user} onLogout={vi.fn()} />);
    fireEvent.keyDown(window, { key: 'k', ctrlKey: true });
    expect(
      await screen.findByPlaceholderText(/Search tasks or run a command/)
    ).toBeTruthy();
    fireEvent.keyDown(screen.getByPlaceholderText(/Search tasks or run a command/), {
      key: 'Escape',
    });
    await waitFor(() =>
      expect(
        screen.queryByPlaceholderText(/Search tasks or run a command/)
      ).toBeNull()
    );
  });

  it('opens the palette from the header button and navigates to a task', async () => {
    render(<WorkspaceApp user={user} onLogout={vi.fn()} />);
    fireEvent.click(screen.getByLabelText('Open command palette'));
    const input = await screen.findByPlaceholderText(/Search tasks or run a command/);
    fireEvent.change(input, { target: { value: 'Overdue bug' } });
    const dialog = document.querySelector('[role="dialog"]') as HTMLElement;
    const paletteResult = Array.from(dialog.querySelectorAll('button')).find(
      (button) => button.textContent?.includes('Overdue bug')
    ) as HTMLElement;
    fireEvent.click(paletteResult);
    // Opening a task from the palette opens the drawer.
    expect(
      await screen.findByText(/No comments yet|Loading comments/)
    ).toBeTruthy();
  });

  it('switches views with digit shortcuts', async () => {
    render(<WorkspaceApp user={user} onLogout={vi.fn()} />);
    fireEvent.keyDown(window, { key: '3' });
    expect(await screen.findByText('Software factory board')).toBeTruthy();
    fireEvent.keyDown(window, { key: '1' });
    expect(await screen.findByText('Delivery command center')).toBeTruthy();
  });

  it('opens the new-task modal with the c shortcut', async () => {
    render(<WorkspaceApp user={user} onLogout={vi.fn()} />);
    fireEvent.keyDown(window, { key: 'c' });
    expect(
      await screen.findByText('New work item', { selector: 'h2, h3, legend, label' })
    ).toBeTruthy();
  });
});

describe('WorkspaceApp milestones', () => {
  it('creates a milestone from the roadmap', async () => {
    const state = workspaceState();
    useWorkspaceMock.mockReturnValue(state);
    render(<WorkspaceApp user={user} onLogout={vi.fn()} />);
    fireEvent.click(screen.getByRole('button', { name: /Roadmap/ }));
    fireEvent.click(await screen.findByLabelText('New milestone'));
    const nameInput = await screen.findByLabelText(/Name/);
    fireEvent.change(nameInput, { target: { value: 'GA launch' } });
    fireEvent.change(screen.getByLabelText(/Date/), {
      target: { value: '2026-06-01' },
    });
    fireEvent.click(screen.getByRole('button', { name: /Create milestone|Save/ }));
    await waitFor(() =>
      expect(state.createMilestone).toHaveBeenCalledWith(
        expect.objectContaining({ name: 'GA launch' })
      )
    );
  });

  it('edits and deletes milestones with confirmation', async () => {
    const milestone = {
      id: 'ms1',
      project_id: project.id,
      name: 'Beta release',
      date: '2026-03-15',
      color: '#f59e0b',
      created_at: '2026-01-01T00:00:00Z',
      updated_at: '2026-01-01T00:00:00Z',
    };
    const state = workspaceState({ milestones: [milestone] });
    useWorkspaceMock.mockReturnValue(state);
    vi.spyOn(window, 'confirm').mockReturnValue(true);
    render(<WorkspaceApp user={user} onLogout={vi.fn()} />);
    fireEvent.click(screen.getByRole('button', { name: /Roadmap/ }));
    fireEvent.click(await screen.findByLabelText('Delete milestone Beta release'));
    await waitFor(() =>
      expect(state.deleteMilestone).toHaveBeenCalledWith('ms1')
    );

    fireEvent.click(screen.getByLabelText('Edit milestone Beta release'));
    const nameInput = await screen.findByLabelText(/Name/);
    fireEvent.change(nameInput, { target: { value: 'Beta 2' } });
    fireEvent.click(screen.getByRole('button', { name: /Save|Update/ }));
    await waitFor(() =>
      expect(state.updateMilestone).toHaveBeenCalledWith(
        'ms1',
        expect.objectContaining({ name: 'Beta 2' })
      )
    );
  });
});

describe('SettingsView import and audit events', () => {
  function mockSettingsApi() {
    apiMock.mockImplementation((path: string) => {
      if (path.includes('/api/auth/events'))
        return Promise.resolve([
          {
            id: 'e1',
            email: 'ada@example.com',
            kind: 'login.failed',
            detail: 'wrong password',
            created_at: '2026-01-02T10:00:00Z',
          },
        ]);
      return Promise.resolve([]);
    });
    postMock.mockResolvedValue({ ok: true });
  }

  it('renders audit sign-in events', async () => {
    mockSettingsApi();
    render(<SettingsView onImported={vi.fn().mockResolvedValue(undefined)} />);
    expect(await screen.findByText('ada@example.com')).toBeTruthy();
    expect(screen.getByText('login.failed')).toBeTruthy();
  });

  it('imports a workspace export file after confirmation', async () => {
    mockSettingsApi();
    vi.spyOn(window, 'confirm').mockReturnValue(true);
    const onImported = vi.fn().mockResolvedValue(undefined);
    render(<SettingsView onImported={onImported} />);

    const fileInput = document.querySelector(
      'input[type="file"]'
    ) as HTMLInputElement;
    expect(fileInput).not.toBeNull();
    const file = new File([JSON.stringify({ exported_at: 'x' })], 'export.json', {
      type: 'application/json',
    });
    Object.defineProperty(file, 'text', {
      value: () => Promise.resolve(JSON.stringify({ exported_at: 'x' })),
    });
    fireEvent.change(fileInput, { target: { files: [file] } });
    expect(
      await screen.findByText('Workspace imported successfully.')
    ).toBeTruthy();
    expect(onImported).toHaveBeenCalled();
  });

  it('cancelling the import confirmation does nothing', async () => {
    mockSettingsApi();
    vi.spyOn(window, 'confirm').mockReturnValue(false);
    render(<SettingsView onImported={vi.fn().mockResolvedValue(undefined)} />);
    const fileInput = document.querySelector(
      'input[type="file"]'
    ) as HTMLInputElement;
    const file = new File(['{}'], 'export.json', { type: 'application/json' });
    fireEvent.change(fileInput, { target: { files: [file] } });
    await new Promise((resolve) => setTimeout(resolve, 50));
    expect(screen.queryByText('Workspace imported successfully.')).toBeNull();
  });

  it('surfaces import parse failures', async () => {
    mockSettingsApi();
    vi.spyOn(window, 'confirm').mockReturnValue(true);
    render(<SettingsView onImported={vi.fn().mockResolvedValue(undefined)} />);
    const fileInput = document.querySelector(
      'input[type="file"]'
    ) as HTMLInputElement;
    const file = new File(['not json'], 'export.json', {
      type: 'application/json',
    });
    fireEvent.change(fileInput, { target: { files: [file] } });
    expect(
      await screen.findByText(/Import failed|unexpected|JSON/i)
    ).toBeTruthy();
  });
});
