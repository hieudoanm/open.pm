import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { member, milestone, project, secondMember, task } from '@/test/fixtures';

import CalendarView from './CalendarView';
import GalleryView from './GalleryView';
import HealthModal from './HealthModal';
import SearchView from './SearchView';
import WorkloadHeatmap from './WorkloadHeatmap';
import WorkspaceSwitcher from './WorkspaceSwitcher';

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
  window.localStorage.clear();
});

describe('SearchView', () => {
  it('debounces search input and renders results', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(
        jsonResponse([
          {
            entity_id: task.id,
            entity_type: 'task',
            project_id: project.id,
            title: task.title,
            snippet: 'matching snippet',
          },
        ])
      )
    );
    const onOpenTask = vi.fn();
    render(<SearchView projects={[project]} onOpenTask={onOpenTask} />);
    fireEvent.change(screen.getByPlaceholderText(/search tasks/i), {
      target: { value: 'dark mode' },
    });
    await waitFor(
      () => expect(screen.getByText('matching snippet')).toBeTruthy(),
      { timeout: 2000 }
    );
    fireEvent.click(screen.getByText(task.title));
    expect(onOpenTask).toHaveBeenCalledWith(task.id);
  });

  it('shows an empty state when nothing matches', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse([])));
    render(<SearchView projects={[project]} onOpenTask={vi.fn()} />);
    fireEvent.change(screen.getByPlaceholderText(/search tasks/i), {
      target: { value: 'zzzznothing' },
    });
    await waitFor(() => expect(screen.getByText(/no results/i)).toBeTruthy(), {
      timeout: 2000,
    });
  });
});

describe('CalendarView', () => {
  it('renders a month grid with tasks on due dates and milestones', () => {
    const now = new Date();
    const month = `${now.getMonth() + 1}`.padStart(2, '0');
    const dueKey = `${now.getFullYear()}-${month}-15`;
    const dated = {
      ...task,
      id: 't-cal',
      title: 'Calendar target',
      due_date: dueKey,
    };
    const milestoneDated = { ...milestone, date: dueKey, name: 'Release day' };
    render(
      <CalendarView
        tasks={[dated]}
        milestones={[milestoneDated]}
        projects={[project]}
        onOpenTask={vi.fn()}
      />
    );
    expect(screen.getByText('Calendar target')).toBeTruthy();
    expect(screen.getByText('Release day')).toBeTruthy();
  });

  it('navigates months and opens tasks', () => {
    const onOpenTask = vi.fn();
    const now = new Date();
    const month = `${now.getMonth() + 1}`.padStart(2, '0');
    const dated = {
      ...task,
      id: 't-cal2',
      title: 'Clickable cal task',
      due_date: `${now.getFullYear()}-${month}-10`,
    };
    render(
      <CalendarView
        tasks={[dated]}
        milestones={[]}
        projects={[project]}
        onOpenTask={onOpenTask}
      />
    );
    fireEvent.click(screen.getByLabelText('Next month'));
    fireEvent.click(screen.getByLabelText('Previous month'));
    fireEvent.click(screen.getByText('Today'));
    fireEvent.click(screen.getByText('Clickable cal task'));
    expect(onOpenTask).toHaveBeenCalledWith('t-cal2');
  });
});

describe('GalleryView', () => {
  it('loads attachments and groups images and files', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(
        jsonResponse([
          {
            id: 'a1',
            task_id: task.id,
            filename: 'mockup.png',
            content_type: 'image/png',
            size_bytes: 2048,
            created_at: '2026-01-01T00:00:00Z',
            task_title: task.title,
            project_id: project.id,
          },
          {
            id: 'a2',
            task_id: task.id,
            filename: 'spec.pdf',
            content_type: 'application/pdf',
            size_bytes: 3 * 1024 * 1024,
            created_at: '2026-01-01T00:00:00Z',
            task_title: task.title,
            project_id: project.id,
          },
        ])
      )
    );
    render(<GalleryView projects={[project]} />);
    await waitFor(() => expect(screen.getByText('mockup.png')).toBeTruthy());
    expect(screen.getByText('spec.pdf')).toBeTruthy();
    expect(screen.getByText(/3.0 MiB/)).toBeTruthy();
  });

  it('shows an empty state when nothing is attached', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse([])));
    render(<GalleryView projects={[project]} />);
    await waitFor(() =>
      expect(screen.getByText(/no attachments yet/i)).toBeTruthy()
    );
  });
});

describe('HealthModal', () => {
  it('renders metrics and the points trend', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(
        jsonResponse({
          project,
          task_count: 20,
          done_count: 12,
          overdue_count: 3,
          open_points: 18,
          total_points: 55,
          progress: 0.6,
          overdue_ratio: 0.15,
          points_trend: [
            { week: '2026-01-05', completed_points: 8 },
            { week: '2026-01-12', completed_points: 12 },
          ],
          generated_at: '2026-01-15T00:00:00Z',
        })
      )
    );
    render(<HealthModal project={project} onClose={vi.fn()} />);
    await waitFor(() =>
      expect(screen.getByTestId('health-report')).toBeTruthy()
    );
    expect(screen.getByText('60%')).toBeTruthy();
    expect(screen.getByText('3')).toBeTruthy();
    expect(screen.getByText('Export CSV')).toBeTruthy();
  });
});

describe('WorkloadHeatmap', () => {
  it('plots committed estimate points per member per week', () => {
    const now = new Date();
    const month = `${now.getMonth() + 1}`.padStart(2, '0');
    const dated = {
      ...task,
      assignee_id: member.id,
      estimate: 10,
      due_date: `${now.getFullYear()}-${month}-15`,
      status: 'in_progress',
    };
    render(
      <WorkloadHeatmap members={[member, secondMember]} tasks={[dated]} />
    );
    expect(screen.getByTestId('workload-heatmap')).toBeTruthy();
    expect(screen.getByText('10')).toBeTruthy();
  });
});

describe('WorkspaceSwitcher', () => {
  it('lists workspaces and switches active tenant', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(
        jsonResponse([
          { id: 'ws-default', name: 'Default', slug: 'default', created_at: '' },
          { id: 'ws-two', name: 'Second Space', slug: 'second', created_at: '' },
        ])
      )
    );
    const onSwitch = vi.fn();
    render(<WorkspaceSwitcher onSwitch={onSwitch} />);
    await waitFor(() =>
      expect(screen.getAllByText('Default').length).toBeGreaterThan(0)
    );
    // open dropdown content is always in DOM with daisyui; click the second
    fireEvent.click(screen.getByText('Second Space'));
    expect(window.localStorage.getItem('openpm-workspace')).toBe('ws-two');
    expect(onSwitch).toHaveBeenCalled();
  });
});
