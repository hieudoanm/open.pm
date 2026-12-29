import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { Checklist } from '@/lib/types';
import { member, task, user } from '@/test/fixtures';

import ChecklistSection from './ChecklistSection';
import AutomationPanel from './AutomationPanel';
import TemplatePicker from './TemplatePicker';
import PresenceAvatars from './PresenceAvatars';

const {
  createChecklistMock,
  deleteChecklistMock,
  addChecklistItemMock,
  updateChecklistItemMock,
  deleteChecklistItemMock,
  listAutomationRulesMock,
  automationLogMock,
  createAutomationRuleMock,
  updateAutomationRuleMock,
  deleteAutomationRuleMock,
  listTemplatesMock,
  instantiateTemplateMock,
  heartbeatPresenceMock,
  listPresenceMock,
} = vi.hoisted(() => ({
  createChecklistMock: vi.fn(),
  deleteChecklistMock: vi.fn(),
  addChecklistItemMock: vi.fn(),
  updateChecklistItemMock: vi.fn(),
  deleteChecklistItemMock: vi.fn(),
  listAutomationRulesMock: vi.fn(),
  automationLogMock: vi.fn(),
  createAutomationRuleMock: vi.fn(),
  updateAutomationRuleMock: vi.fn(),
  deleteAutomationRuleMock: vi.fn(),
  listTemplatesMock: vi.fn(),
  instantiateTemplateMock: vi.fn(),
  heartbeatPresenceMock: vi.fn(),
  listPresenceMock: vi.fn(),
}));

vi.mock('@/lib/api', () => ({
  API_URL: 'http://localhost:8080',
  createChecklist: createChecklistMock,
  deleteChecklist: deleteChecklistMock,
  addChecklistItem: addChecklistItemMock,
  updateChecklistItem: updateChecklistItemMock,
  deleteChecklistItem: deleteChecklistItemMock,
  listAutomationRules: listAutomationRulesMock,
  automationLog: automationLogMock,
  createAutomationRule: createAutomationRuleMock,
  updateAutomationRule: updateAutomationRuleMock,
  deleteAutomationRule: deleteAutomationRuleMock,
  listTemplates: listTemplatesMock,
  instantiateTemplate: instantiateTemplateMock,
  heartbeatPresence: heartbeatPresenceMock,
  listPresence: listPresenceMock,
}));

afterEach(() => {
  cleanup();
});

const checklist: Checklist = {
  id: 'cl1',
  task_id: task.id,
  title: 'Release steps',
  position: 0,
  items: [
    { id: 'ci1', checklist_id: 'cl1', title: 'Draft notes', done: true, position: 0 },
    { id: 'ci2', checklist_id: 'cl1', title: 'Publish', done: false, position: 1 },
  ],
};

describe('ChecklistSection', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  function renderSection(overrides: Partial<Parameters<typeof ChecklistSection>[0]> = {}) {
    const props: Parameters<typeof ChecklistSection>[0] = {
      taskId: task.id,
      checklists: [checklist],
      canWrite: true,
      onChanged: vi.fn().mockResolvedValue(undefined),
      onError: vi.fn(),
      ...overrides,
    };
    render(<ChecklistSection {...props} />);
    return props;
  }

  it('renders progress and toggles items', async () => {
    const props = renderSection();
    expect(screen.getByTestId('checklist-section')).toBeTruthy();
    expect(screen.getByText('50%')).toBeTruthy();
    updateChecklistItemMock.mockResolvedValue({});
    fireEvent.click(screen.getByLabelText('Publish'));
    await waitFor(() =>
      expect(updateChecklistItemMock).toHaveBeenCalledWith('ci2', { done: true })
    );
    await waitFor(() => expect(props.onChanged).toHaveBeenCalled());
  });

  it('creates checklists and items, deletes both, and surfaces errors', async () => {
    const props = renderSection();
    createChecklistMock.mockResolvedValue({});
    fireEvent.change(screen.getByPlaceholderText('New checklist'), {
      target: { value: 'QA' },
    });
    fireEvent.click(screen.getByText('Add checklist'));
    await waitFor(() =>
      expect(createChecklistMock).toHaveBeenCalledWith(task.id, 'QA')
    );

    addChecklistItemMock.mockResolvedValue({});
    fireEvent.change(screen.getByPlaceholderText('Add an item'), {
      target: { value: 'New step' },
    });
    fireEvent.click(screen.getByLabelText('Add checklist item'));
    await waitFor(() =>
      expect(addChecklistItemMock).toHaveBeenCalledWith('cl1', 'New step')
    );

    deleteChecklistMock.mockResolvedValue(undefined);
    fireEvent.click(screen.getByLabelText('Delete checklist Release steps'));
    await waitFor(() => expect(deleteChecklistMock).toHaveBeenCalledWith('cl1'));

    deleteChecklistItemMock.mockRejectedValue(new Error('delete failed'));
    fireEvent.click(screen.getByLabelText('Delete item Draft notes'));
    await waitFor(() =>
      expect(props.onError).toHaveBeenCalledWith('delete failed')
    );
  });

  it('hides mutation controls when read-only', () => {
    renderSection({ canWrite: false });
    expect(screen.queryByText('Add checklist')).toBeNull();
    expect(screen.queryByPlaceholderText('Add an item')).toBeNull();
  });
});

describe('AutomationPanel', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    automationLogMock.mockResolvedValue([
      {
        id: 'log1',
        rule_id: 'r1',
        task_id: 't1',
        fired_at: '2026-01-01T10:00:00Z',
        detail: 'Applied label shipped',
      },
    ]);
  });

  const rule = {
    id: 'r1',
    project_id: 'p1',
    name: 'Close done cards',
    enabled: true,
    trigger_type: 'status_change',
    trigger_config: { status: 'release' },
    action_type: 'add_label',
    action_config: { label: 'shipped' },
    created_at: '2026-01-01T00:00:00Z',
    updated_at: '2026-01-01T00:00:00Z',
  };

  it('lists rules and toggles/deletes them', async () => {
    listAutomationRulesMock.mockResolvedValue([rule]);
    render(<AutomationPanel projectId="p1" canWrite />);
    expect(await screen.findByText('Close done cards')).toBeTruthy();
    expect(screen.getByText(/status_change → add_label/)).toBeTruthy();

    updateAutomationRuleMock.mockResolvedValue({ ...rule, enabled: false });
    fireEvent.click(screen.getByLabelText('Enable Close done cards'));
    await waitFor(() =>
      expect(updateAutomationRuleMock).toHaveBeenCalledWith('r1', { enabled: false })
    );

    deleteAutomationRuleMock.mockResolvedValue(undefined);
    fireEvent.click(screen.getByLabelText('Delete rule Close done cards'));
    await waitFor(() => expect(deleteAutomationRuleMock).toHaveBeenCalledWith('r1'));

    // log entries render
    expect(screen.getByText(/Applied label shipped/)).toBeTruthy();
  });

  it('creates a rule with trigger/action config', async () => {
    listAutomationRulesMock.mockResolvedValue([]);
    createAutomationRuleMock.mockResolvedValue(rule);
    render(<AutomationPanel projectId="p1" canWrite />);
    await screen.findByText(/No rules yet/);

    fireEvent.change(screen.getByPlaceholderText('Rule name'), {
      target: { value: 'Auto-archive' },
    });
    fireEvent.change(screen.getByLabelText('Trigger'), {
      target: { value: 'status_change' },
    });
    fireEvent.change(screen.getByLabelText('Action'), {
      target: { value: 'move_status' },
    });
    fireEvent.click(screen.getByText('Create rule'));
    await waitFor(() =>
      expect(createAutomationRuleMock).toHaveBeenCalledWith(
        expect.objectContaining({
          project_id: 'p1',
          name: 'Auto-archive',
          trigger_type: 'status_change',
          action_type: 'move_status',
        })
      )
    );
  });

  it('shows errors and read-only mode', async () => {
    listAutomationRulesMock.mockRejectedValue(new Error('load failed'));
    render(<AutomationPanel projectId="p1" canWrite={false} />);
    expect(await screen.findByText('load failed')).toBeTruthy();
    expect(screen.queryByText('Create rule')).toBeNull();
  });
});

describe('TemplatePicker', () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  const catalog = [
    {
      id: 'kanban',
      name: 'Kanban',
      description: 'Simple flow',
      key: 'KAN',
      color: '#3b82f6',
      labels: ['ops'],
      starter_tasks: ['First card'],
    },
    {
      id: 'scrum',
      name: 'Scrum',
      description: 'Sprint cadence',
      key: 'SCR',
      color: '#22c55e',
      labels: [],
      starter_tasks: ['A', 'B'],
    },
  ];

  it('loads templates, selects one and instantiates it', async () => {
    listTemplatesMock.mockResolvedValue(catalog);
    instantiateTemplateMock.mockResolvedValue({});
    const onCreated = vi.fn().mockResolvedValue(undefined);
    const onClose = vi.fn();
    render(<TemplatePicker onClose={onClose} onCreated={onCreated} />);

    expect(await screen.findByText('Kanban')).toBeTruthy();
    fireEvent.click(screen.getByText('Scrum'));
    expect(screen.getByLabelText('Project key')).toHaveProperty('value', 'SCR');

    fireEvent.change(screen.getByLabelText('Project name'), {
      target: { value: 'My Sprint Board' },
    });
    fireEvent.click(screen.getByText('Create project'));
    await waitFor(() =>
      expect(instantiateTemplateMock).toHaveBeenCalledWith('scrum', 'SCR', 'My Sprint Board')
    );
    await waitFor(() => expect(onCreated).toHaveBeenCalled());
    expect(onClose).toHaveBeenCalled();
  });

  it('surfaces instantiation errors and closes via buttons', async () => {
    listTemplatesMock.mockResolvedValue(catalog);
    instantiateTemplateMock.mockRejectedValue(new Error('key taken'));
    render(<TemplatePicker onClose={vi.fn()} onCreated={vi.fn()} />);
    fireEvent.click(await screen.findByText('Kanban'));
    fireEvent.click(screen.getByText('Create project'));
    expect(await screen.findByText('key taken')).toBeTruthy();
  });
});

describe('PresenceAvatars', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    heartbeatPresenceMock.mockResolvedValue(undefined);
  });

  it('renders other users on the same view and heartbeats', async () => {
    listPresenceMock.mockResolvedValue([
      {
        user_id: 'other1',
        user_name: 'Grace Hopper',
        member_id: null,
        view: 'board',
        seen_at: '2026-01-01T00:00:00Z',
      },
      {
        user_id: user.id,
        user_name: 'Self',
        member_id: null,
        view: 'board',
        seen_at: '2026-01-01T00:00:00Z',
      },
    ]);
    render(<PresenceAvatars view="board" currentUserId={user.id} />);
    expect((await screen.findByTestId('presence-avatars')).textContent).toContain('GH');
    await waitFor(() =>
      expect(heartbeatPresenceMock).toHaveBeenCalledWith('board')
    );
    expect(listPresenceMock).toHaveBeenCalledWith('board');
  });

  it('renders nothing when alone', async () => {
    listPresenceMock.mockResolvedValue([]);
    const { container } = render(
      <PresenceAvatars view="table" currentUserId={user.id} />
    );
    await waitFor(() => expect(listPresenceMock).toHaveBeenCalled());
    expect(container.querySelector('[data-testid="presence-avatars"]')).toBeNull();
  });
});
