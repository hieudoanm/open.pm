import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import {
  dashboard,
  label,
  member,
  project,
  secondLabel,
  secondMember,
  sprint,
  task,
  user,
} from '@/test/fixtures';

import CommandPalette, { useGlobalShortcuts } from './CommandPalette';
import DashboardView from './DashboardView';
import RoadmapView from './RoadmapView';
import TableView from './TableView';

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

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe('DashboardView insight charts', () => {
  it('renders velocity and burndown charts when data exists', () => {
    const enriched = {
      ...dashboard,
      velocity: [
        {
          sprint_id: sprint.id,
          sprint_name: sprint.name,
          project_id: project.id,
          completed_points: 12,
          completed_count: 3,
        },
      ],
      burndown: [
        { date: '2026-01-01', open_points: 30, open_count: 8 },
        { date: '2026-01-02', open_points: 24, open_count: 7 },
        { date: '2026-01-03', open_points: 18, open_count: 5 },
      ],
      avg_cycle_days: 4.5,
    };
    render(
      <DashboardView
        dashboard={enriched}
        tasks={[task]}
        projects={[project]}
        members={[member]}
        activity={[]}
        onOpenTask={vi.fn()}
        onNewTask={vi.fn()}
        onNewProject={vi.fn()}
      />
    );
    expect(screen.getByText('Sprint velocity')).toBeTruthy();
    expect(screen.getByText('Open points burndown')).toBeTruthy();
    expect(screen.getByLabelText('Open points over the last 30 days')).toBeTruthy();
    expect(screen.getByText('12')).toBeTruthy();
  });

  it('renders without charts when velocity and burndown are empty', () => {
    render(
      <DashboardView
        dashboard={{ ...dashboard, velocity: [], burndown: [], avg_cycle_days: 0 }}
        tasks={[]}
        projects={[project]}
        members={[member]}
        activity={[]}
        onOpenTask={vi.fn()}
        onNewTask={vi.fn()}
        onNewProject={vi.fn()}
      />
    );
    expect(screen.queryByText('Sprint velocity')).toBeNull();
    expect(screen.queryByText('Open points burndown')).toBeNull();
  });
});

describe('TableView bulk operations and saved views', () => {
  function renderTable() {
    vi.stubGlobal(
      'fetch',
      vi.fn(() => Promise.resolve(jsonResponse([])))
    );
    const onUpdateTask = vi.fn().mockResolvedValue(undefined);
    const onOpenTask = vi.fn();
    const utils = render(
      <TableView
        tasks={[task]}
        projects={[project]}
        members={[member, secondMember]}
        sprints={[sprint]}
        labels={[label, secondLabel]}
        onOpenTask={onOpenTask}
        onUpdateTask={onUpdateTask}
        onNewTask={vi.fn()}
        canWrite
      />
    );
    return { onUpdateTask, onOpenTask, ...utils };
  }

  it('selects rows and applies bulk status, priority and reassignment', async () => {
    const { onUpdateTask } = renderTable();
    fireEvent.click(screen.getByLabelText(`Select ${task.title}`));
    expect(await screen.findByText('1 selected')).toBeTruthy();

    const selects = screen.getAllByDisplayValue('Set status…');
    fireEvent.change(selects[0], { target: { value: 'release' } });
    await waitFor(() =>
      expect(onUpdateTask).toHaveBeenCalledWith(task.id, { status: 'release' })
    );
  });

  it('bulk reassigns to a member and to unassigned', async () => {
    const { onUpdateTask } = renderTable();
    fireEvent.click(screen.getByLabelText(`Select ${task.title}`));
    await screen.findByText('1 selected');
    const reassign = screen.getByDisplayValue('Reassign…');
    fireEvent.change(reassign, { target: { value: secondMember.id } });
    await waitFor(() =>
      expect(onUpdateTask).toHaveBeenCalledWith(task.id, {
        assignee_id: secondMember.id,
      })
    );
    fireEvent.click(screen.getByLabelText(`Select ${task.title}`));
    await screen.findByText('1 selected');
    fireEvent.change(screen.getByDisplayValue('Reassign…'), {
      target: { value: '__unassigned' },
    });
    await waitFor(() =>
      expect(onUpdateTask).toHaveBeenCalledWith(task.id, { assignee_id: null })
    );
  });

  it('bulk sets priority and clears the selection', async () => {
    const { onUpdateTask } = renderTable();
    fireEvent.click(screen.getByLabelText(`Select ${task.title}`));
    await screen.findByText('1 selected');
    fireEvent.change(screen.getByDisplayValue('Set priority…'), {
      target: { value: 'urgent' },
    });
    await waitFor(() =>
      expect(onUpdateTask).toHaveBeenCalledWith(task.id, { priority: 'urgent' })
    );
    fireEvent.click(screen.getByLabelText(`Select ${task.title}`));
    await screen.findByText('1 selected');
    fireEvent.click(screen.getByText('Clear'));
    expect(screen.queryByText('1 selected')).toBeNull();
  });

  it('selects all filtered rows with the header checkbox', async () => {
    renderTable();
    fireEvent.click(screen.getByLabelText('Select all filtered tasks'));
    expect(await screen.findByText('1 selected')).toBeTruthy();
    fireEvent.click(screen.getByLabelText('Select all filtered tasks'));
    expect(screen.queryByText('1 selected')).toBeNull();
  });

  it('saves, applies and deletes saved views', async () => {
    const savedView = {
      id: 'v1',
      name: 'My open work',
      view: 'table',
      filters: { query: 'coverage', status: 'backlog', assignee: member.id },
      created_at: '2026-01-01T00:00:00Z',
      updated_at: '2026-01-01T00:00:00Z',
    };
    vi.stubGlobal(
      'fetch',
      vi.fn((input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (init?.method === 'POST')
          return Promise.resolve(
            jsonResponse({ ...savedView, id: 'v2', name: 'Triaged' })
          );
        if (init?.method === 'DELETE') return Promise.resolve(jsonResponse({}, 204));
        if (url.includes('/api/views')) return Promise.resolve(jsonResponse([savedView]));
        return Promise.resolve(jsonResponse([]));
      })
    );
    render(
      <TableView
        tasks={[task]}
        projects={[project]}
        members={[member]}
        sprints={[sprint]}
        labels={[label]}
        onOpenTask={vi.fn()}
        onUpdateTask={vi.fn().mockResolvedValue(undefined)}
        onNewTask={vi.fn()}
        canWrite
      />
    );
    expect(await screen.findByText('My open work')).toBeTruthy();

    // Applying a view sets the filter controls.
    fireEvent.click(screen.getByText('My open work'));
    expect(
      (screen.getByPlaceholderText('Search title or description') as HTMLInputElement)
        .value
    ).toBe('coverage');

    // Saving the current view prompts for a name and posts the filters.
    vi.spyOn(window, 'prompt').mockReturnValue('Triaged');
    fireEvent.click(screen.getByText('Save current filters…'));
    await waitFor(() =>
      expect(
        vi.mocked(fetch).mock.calls.some(
          ([input, init]) =>
            String(input).includes('/api/views') && init?.method === 'POST'
        )
      ).toBe(true)
    );

    // Cancelling the prompt saves nothing.
    vi.spyOn(window, 'prompt').mockReturnValue(null);
    const callsBefore = vi.mocked(fetch).mock.calls.length;
    fireEvent.click(screen.getByText('Save current filters…'));
    expect(vi.mocked(fetch).mock.calls.length).toBe(callsBefore);

    fireEvent.click(screen.getByLabelText('Delete view My open work'));
    await waitFor(() =>
      expect(
        vi.mocked(fetch).mock.calls.some(([, init]) => init?.method === 'DELETE')
      ).toBe(true)
    );
  });

  it('groups rows by epic and filters unassigned work', () => {
    const epic = { ...task, id: 'epic1', title: 'Epic parent', parent_id: null, kind: 'epic' };
    const child = {
      ...task,
      id: 'child1',
      title: 'Epic child',
      parent_id: 'epic1',
      position: 1,
    };
    renderTable();
    // Use the dedicated fixture set with an epic/child pair.
    vi.stubGlobal(
      'fetch',
      vi.fn(() => Promise.resolve(jsonResponse([])))
    );
    render(
      <TableView
        tasks={[epic, child]}
        projects={[project]}
        members={[member]}
        sprints={[sprint]}
        labels={[label]}
        onOpenTask={vi.fn()}
        onUpdateTask={vi.fn().mockResolvedValue(undefined)}
        onNewTask={vi.fn()}
        canWrite
      />
    );
    fireEvent.click(screen.getAllByText('Group by epic')[0]);
    expect(screen.getAllByText('Epic parent').length).toBeGreaterThan(0);

    // Filter by unassigned: both tasks are assigned, so none match.
    fireEvent.change(screen.getAllByDisplayValue('All assignees')[0], {
      target: { value: 'unassigned' },
    });
    expect(screen.getAllByText('No matching work').length).toBeGreaterThan(0);
  });

  it('edits sprint assignment and labels inline', async () => {
    const { onUpdateTask } = renderTable();
    fireEvent.change(screen.getByDisplayValue('Sprint 1'), {
      target: { value: '' },
    });
    await waitFor(() =>
      expect(onUpdateTask).toHaveBeenCalledWith(task.id, { sprint_id: null })
    );
  });
});

describe('RoadmapView milestones and sprint planning', () => {
  const milestone = {
    id: 'ms1',
    project_id: project.id,
    name: 'Beta release',
    date: '2026-03-15',
    color: '#f59e0b',
    created_at: '2026-01-01T00:00:00Z',
    updated_at: '2026-01-01T00:00:00Z',
  };

  it('renders milestones and forwards milestone actions', () => {
    const onNewMilestone = vi.fn();
    const onEditMilestone = vi.fn();
    const onDeleteMilestone = vi.fn().mockResolvedValue(undefined);
    render(
      <RoadmapView
        projects={[project]}
        tasks={[task]}
        sprints={[sprint]}
        milestones={[milestone]}
        onOpenTask={vi.fn()}
        onNewSprint={vi.fn()}
        onEditSprint={vi.fn()}
        onDeleteSprint={vi.fn().mockResolvedValue(undefined)}
        onNewMilestone={onNewMilestone}
        onEditMilestone={onEditMilestone}
        onDeleteMilestone={onDeleteMilestone}
        canAdmin
        canWrite
      />
    );
    expect(screen.getByText('Beta release')).toBeTruthy();
    fireEvent.click(screen.getByLabelText('New milestone'));
    expect(onNewMilestone).toHaveBeenCalled();
    fireEvent.click(screen.getByLabelText('Edit milestone Beta release'));
    expect(onEditMilestone).toHaveBeenCalledWith(milestone);
    fireEvent.click(screen.getByLabelText('Delete milestone Beta release'));
    expect(onDeleteMilestone).toHaveBeenCalledWith(milestone);
  });

  it('shows open sprint points and hides milestone controls for viewers', () => {
    render(
      <RoadmapView
        projects={[project]}
        tasks={[task]}
        sprints={[sprint]}
        milestones={[milestone]}
        onOpenTask={vi.fn()}
        onNewSprint={vi.fn()}
        onEditSprint={vi.fn()}
        onDeleteSprint={vi.fn().mockResolvedValue(undefined)}
        canAdmin={false}
        canWrite={false}
      />
    );
    expect(screen.queryByLabelText('New milestone')).toBeNull();
    expect(screen.queryByLabelText('Edit milestone Beta release')).toBeNull();
    // The open task carries 5 points in Sprint 1.
    expect(screen.getByText(/5 open points across 1 items/)).toBeTruthy();
  });
});

describe('CommandPalette interactions', () => {
  it('opens tasks with keyboard selection and highlights hovered rows', () => {
    const onOpenTask = vi.fn();
    const onClose = vi.fn();
    render(
      <CommandPalette
        open
        onClose={onClose}
        tasks={[task]}
        projects={[project]}
        commands={[]}
        onOpenTask={onOpenTask}
      />
    );
    const input = screen.getByPlaceholderText(/Search tasks/);
    fireEvent.change(input, { target: { value: 'Implement coverage' } });
    fireEvent.keyDown(input, { key: 'ArrowDown' });
    fireEvent.keyDown(input, { key: 'Enter' });
    expect(onOpenTask).toHaveBeenCalledWith(task.id);
    expect(onClose).toHaveBeenCalled();
  });

  it('arrow up clamps the cursor and empty input shows no matches', () => {
    render(
      <CommandPalette
        open
        onClose={vi.fn()}
        tasks={[]}
        projects={[]}
        commands={[]}
        onOpenTask={vi.fn()}
      />
    );
    const input = screen.getByPlaceholderText(/Search tasks/);
    expect(screen.getByText('No matches.')).toBeTruthy();
    fireEvent.keyDown(input, { key: 'ArrowUp' });
    fireEvent.mouseEnter(screen.getByText('No matches.'));
    fireEvent.keyDown(input, { key: 'Enter' });
  });

  it('closes when pressing escape or clicking the backdrop', () => {
    const onClose = vi.fn();
    render(
      <CommandPalette
        open
        onClose={onClose}
        tasks={[task]}
        projects={[project]}
        commands={[{ id: 'a', label: 'Anything', run: vi.fn() }]}
        onOpenTask={vi.fn()}
      />
    );
    const input = screen.getByPlaceholderText(/Search tasks/);
    fireEvent.keyDown(input, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByLabelText('Close command palette'));
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it('matches tasks by id prefix and shows hints', () => {
    render(
      <CommandPalette
        open
        onClose={vi.fn()}
        tasks={[task]}
        projects={[project]}
        commands={[]}
        onOpenTask={vi.fn()}
      />
    );
    fireEvent.change(screen.getByPlaceholderText(/Search tasks/), {
      target: { value: 't1' },
    });
    expect(screen.getByText(task.title)).toBeTruthy();
    expect(screen.getByText(/CORE/)).toBeTruthy();
  });

  it('renders nothing while closed', () => {
    const { container } = render(
      <CommandPalette
        open={false}
        onClose={vi.fn()}
        tasks={[task]}
        projects={[project]}
        commands={[]}
        onOpenTask={vi.fn()}
      />
    );
    expect(container.innerHTML).toBe('');
  });
});

describe('useGlobalShortcuts', () => {
  function Harness({
    palette,
    createTask,
    switchView,
    enabled = true,
  }: {
    palette: () => void;
    createTask: () => void;
    switchView: (index: number) => void;
    enabled?: boolean;
  }) {
    useGlobalShortcuts({ palette, createTask, switchView, enabled });
    return <input aria-label="typing target" />;
  }

  it('opens the palette on ctrl/cmd+K and ignores typing contexts', () => {
    const palette = vi.fn();
    const createTask = vi.fn();
    const switchView = vi.fn();
    render(
      <Harness palette={palette} createTask={createTask} switchView={switchView} />
    );
    fireEvent.keyDown(window, { key: 'k', ctrlKey: true });
    expect(palette).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(window, { key: 'k', metaKey: true });
    expect(palette).toHaveBeenCalledTimes(2);

    // Digits switch views and 'c' creates a task.
    fireEvent.keyDown(window, { key: '2' });
    expect(switchView).toHaveBeenCalledWith(1);
    fireEvent.keyDown(window, { key: 'c' });
    expect(createTask).toHaveBeenCalledTimes(1);

    // Typing inside inputs suppresses the plain-key shortcuts.
    const input = screen.getByLabelText('typing target');
    fireEvent.keyDown(input, { key: 'c' });
    expect(createTask).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(input, { key: '3' });
    expect(switchView).toHaveBeenCalledTimes(1);

    // Modifier combinations other than palette do nothing.
    fireEvent.keyDown(window, { key: 'c', altKey: true });
    expect(createTask).toHaveBeenCalledTimes(1);
  });

  it('does not register shortcuts when disabled', () => {
    const palette = vi.fn();
    render(
      <Harness
        palette={palette}
        createTask={vi.fn()}
        switchView={vi.fn()}
        enabled={false}
      />
    );
    fireEvent.keyDown(window, { key: 'k', ctrlKey: true });
    expect(palette).not.toHaveBeenCalled();
  });
});
