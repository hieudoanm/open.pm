import { useCallback, useEffect, useState, type ReactNode } from 'react';
import {
  PiArrowRight,
  PiCheckCircle,
  PiClock,
  PiFolderOpen,
  PiPlus,
  PiSliders,
  PiWarning,
} from 'react-icons/pi';

import { api } from '@/lib/api';

import type { Activity, Dashboard, Member, Project, Task } from '@/lib/types';
import {
  formatDate,
  formatDateTime,
  isOverdue,
  memberById,
  priorityRank,
  progress,
} from '@/lib/workflow';

import {
  Avatar,
  EmptyState,
  PageHeader,
  PriorityBadge,
  StatusBadge,
} from './ui';

function VelocityChart({ points }: { points: Dashboard['velocity'] }) {
  if (!points.length) return null;
  const max = Math.max(...points.map((point) => point.completed_points), 1);
  return (
    <div className="card bg-base-100">
      <div className="card-body p-5">
        <h3 className="text-sm font-semibold">Sprint velocity</h3>
        <p className="text-base-content/50 text-xs">
          Completed points per sprint
        </p>
        <div className="mt-4 flex h-32 items-end gap-2">
          {points.map((point) => (
            <div key={point.sprint_id} className="group flex min-w-0 flex-1 flex-col items-center gap-1">
              <span className="text-base-content/50 text-[10px] tabular-nums">
                {point.completed_points}
              </span>
              <div
                className="bg-primary/80 group-hover:bg-primary w-full rounded-t transition"
                style={{
                  height: `${Math.max((point.completed_points / max) * 100, 2)}%`,
                }}
                title={`${point.sprint_name}: ${point.completed_points} points across ${point.completed_count} items`}
              />
              <span className="text-base-content/40 max-w-full truncate text-[10px]">
                {point.sprint_name}
              </span>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}

function BurndownChart({ points }: { points: Dashboard['burndown'] }) {
  if (points.length < 2) return null;
  const width = 560;
  const height = 140;
  const max = Math.max(...points.map((point) => point.open_points), 1);
  const step = width / (points.length - 1);
  const coordinates = points
    .map(
      (point, index) =>
        `${index * step},${height - (point.open_points / max) * (height - 12)}`
    )
    .join(' ');
  return (
    <div className="card bg-base-100">
      <div className="card-body p-5">
        <div className="flex items-center justify-between">
          <div>
            <h3 className="text-sm font-semibold">Open points burndown</h3>
            <p className="text-base-content/50 text-xs">Last 30 days</p>
          </div>
          <span className="text-base-content/60 text-2xl font-semibold tabular-nums">
            {points[points.length - 1]?.open_points ?? 0}
          </span>
        </div>
        <svg
          viewBox={`0 0 ${width} ${height}`}
          className="mt-3 h-32 w-full"
          preserveAspectRatio="none"
          role="img"
          aria-label="Open points over the last 30 days">
          <polyline
            points={coordinates}
            fill="none"
            stroke="currentColor"
            strokeWidth="2"
            className="text-primary"
            vectorEffect="non-scaling-stroke"
          />
        </svg>
      </div>
    </div>
  );
}

function Metric({
  label,
  value,
  detail,
  icon,
}: {
  label: string;
  value: string | number;
  detail: string;
  icon: ReactNode;
}) {
  return (
    <div className="card bg-base-100">
      <div className="card-body p-5">
        <div className="flex items-start justify-between gap-4">
          <div>
            <p className="text-base-content/50 text-xs font-medium tracking-wide uppercase">
              {label}
            </p>
            <p className="mt-2 text-3xl font-semibold tabular-nums">{value}</p>
            <p className="text-base-content/55 mt-1 text-xs">{detail}</p>
          </div>
          <div className="bg-base-200 text-base-content/60 rounded-full p-2">
            {icon}
          </div>
        </div>
      </div>
    </div>
  );
}

const WIDGETS = [
  { id: 'metrics', label: 'Portfolio metrics' },
  { id: 'charts', label: 'Velocity and burndown' },
  { id: 'projects', label: 'Project health' },
  { id: 'attention', label: 'Needs attention and activity' },
] as const;

type WidgetId = (typeof WIDGETS)[number]['id'];

function useDashboardLayout() {
  const [widgets, setWidgets] = useState<Record<WidgetId, boolean>>({
    metrics: true,
    charts: true,
    projects: true,
    attention: true,
  });

  useEffect(() => {
    let cancelled = false;
    api<{ layout: { widgets?: Record<string, boolean> } | null }>(
      '/api/dashboard/layout'
    )
      .then((response) => {
        if (cancelled || !response.layout?.widgets) {
          return;
        }
        setWidgets((current) => ({
          ...current,
          ...response.layout!.widgets,
        }));
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);

  const toggle = useCallback((id: WidgetId) => {
    setWidgets((current) => {
      const next = { ...current, [id]: !current[id] };
      void api('/api/dashboard/layout', {
        method: 'PUT',
        body: JSON.stringify({ layout: { widgets: next } }),
      }).catch(() => undefined);
      return next;
    });
  }, []);

  return { widgets, toggle };
}

export function LayoutMenu({
  widgets,
  toggle,
}: {
  widgets: Record<WidgetId, boolean>;
  toggle: (id: WidgetId) => void;
}) {
  return (
    <div className="dropdown dropdown-end">
      <button
        type="button"
        tabIndex={0}
        className="btn btn-ghost btn-sm"
        aria-label="Customize dashboard">
        <PiSliders /> Customize
      </button>
      <ul
        tabIndex={0}
        className="dropdown-content menu rounded-box border-base-300 bg-base-100 z-20 w-56 border p-2 shadow-lg">
        {WIDGETS.map((widget) => (
          <li key={widget.id}>
            <label className="flex cursor-pointer items-center gap-2">
              <input
                type="checkbox"
                className="checkbox checkbox-sm"
                checked={widgets[widget.id]}
                onChange={() => toggle(widget.id)}
              />
              {widget.label}
            </label>
          </li>
        ))}
      </ul>
    </div>
  );
}

export default function DashboardView({
  dashboard,
  projects,
  tasks,
  members,
  activity,
  onOpenTask,
  onNewTask,
  onNewProject,
  canWrite = true,
  canAdmin = true,
}: {
  dashboard: Dashboard | null;
  projects: Project[];
  tasks: Task[];
  members: Member[];
  activity: Activity[];
  onOpenTask: (task: Task) => void;
  onNewTask: () => void;
  onNewProject: () => void;
  canWrite?: boolean;
  canAdmin?: boolean;
}) {
  const { widgets, toggle } = useDashboardLayout();
  if (!dashboard) {
    return (
      <EmptyState
        title="Dashboard unavailable"
        body="The API did not return workspace metrics yet."
      />
    );
  }
  const attention = tasks
    .filter((task) => task.status !== 'done' && task.status !== 'cancelled')
    .sort(
      (a, b) =>
        Number(isOverdue(b)) - Number(isOverdue(a)) ||
        priorityRank(b.priority) - priorityRank(a.priority)
    )
    .slice(0, 7);

  return (
    <div>
      <PageHeader
        eyebrow="Portfolio"
        title="Delivery command center"
        description="A concise operational view of projects, open work, capacity and recent decisions."
        actions={
          <>
            <LayoutMenu widgets={widgets} toggle={toggle} />
            {canAdmin ? (
              <button className="btn btn-outline" onClick={onNewProject}>
                <PiFolderOpen /> New project
              </button>
            ) : null}
            {canWrite ? (
              <button className="btn btn-primary" onClick={onNewTask}>
                <PiPlus /> New work item
              </button>
            ) : null}
          </>
        }
      />
      {widgets.metrics ? (
      <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <Metric
          label="Active projects"
          value={dashboard.active_project_count}
          detail={`${dashboard.project_count} total projects`}
          icon={<PiFolderOpen className="size-5" />}
        />
        <Metric
          label="Open work"
          value={dashboard.open_task_count}
          detail={`${dashboard.done_task_count} completed`}
          icon={<PiCheckCircle className="size-5" />}
        />
        <Metric
          label="Open points"
          value={dashboard.open_points}
          detail={`${dashboard.total_points} total estimated`}
          icon={<PiClock className="size-5" />}
        />
        <Metric
          label="Overdue"
          value={dashboard.overdue_task_count}
          detail="items need attention"
          icon={<PiWarning className="size-5" />}
        />
      </div>
      ) : null}

      {widgets.charts &&
      (dashboard.velocity.length || dashboard.burndown.length > 1) ? (
        <div className="mt-4 grid gap-4 lg:grid-cols-2">
          <VelocityChart points={dashboard.velocity} />
          <div className="space-y-4">
            <BurndownChart points={dashboard.burndown} />
            {dashboard.avg_cycle_days > 0 ? (
              <div className="card bg-base-100">
                <div className="card-body flex-row items-center justify-between p-5">
                  <div>
                    <h3 className="text-sm font-semibold">Average cycle time</h3>
                    <p className="text-base-content/50 text-xs">
                      Creation to completion, completed items
                    </p>
                  </div>
                  <span className="text-2xl font-semibold tabular-nums">
                    {dashboard.avg_cycle_days}
                    <span className="text-base-content/50 ml-1 text-sm font-normal">days</span>
                  </span>
                </div>
              </div>
            ) : null}
          </div>
        </div>
      ) : null}

      <div className="mt-6 grid gap-6 xl:grid-cols-[1.5fr_1fr]">
        {widgets.projects ? (
        <section className="space-y-4">
          <div className="flex items-center justify-between">
            <h2 className="text-lg font-semibold">Project health</h2>
            <span className="text-base-content/50 text-xs">
              {projects.length} projects
            </span>
          </div>
          <div className="grid gap-4 lg:grid-cols-2">
            {dashboard.projects.map((summary) => {
              const percent = progress(summary);
              const lead = memberById(members, summary.project.lead_id);
              return (
                <article key={summary.project.id} className="card bg-base-100">
                  <div className="card-body p-5">
                    <div className="flex items-start justify-between gap-3">
                      <div>
                        <div className="flex items-center gap-2">
                          <span
                            className="size-2.5 rounded-full"
                            style={{ backgroundColor: summary.project.color }}
                          />
                          <span className="text-base-content/50 text-xs font-semibold">
                            {summary.project.key}
                          </span>
                        </div>
                        <h3 className="mt-1 font-semibold">
                          {summary.project.name}
                        </h3>
                      </div>
                      <Avatar member={lead} />
                    </div>
                    <div className="text-base-content/55 mt-4 flex items-center justify-between text-xs">
                      <span>
                        {summary.done_count}/{summary.task_count} done
                      </span>
                      <span>{summary.open_points} open pts</span>
                      <span
                        className={
                          summary.overdue_count ? 'text-error font-medium' : ''
                        }>
                        {summary.overdue_count} overdue
                      </span>
                    </div>
                    <progress
                      className="progress progress-primary mt-2 w-full"
                      value={percent}
                      max="100"
                    />
                    <div className="text-base-content/50 mt-3 flex items-center justify-between text-xs">
                      <span>{percent}% complete</span>
                      <span>Due {formatDate(summary.project.due_date)}</span>
                    </div>
                  </div>
                </article>
              );
            })}
          </div>
        </section>
        ) : null}

        {widgets.attention ? (
        <section className="space-y-4">
          <h2 className="text-lg font-semibold">Needs attention</h2>
          <div className="card bg-base-100">
            <div className="card-body p-3">
              {attention.length ? (
                attention.map((task) => {
                  const project = projects.find(
                    (item) => item.id === task.project_id
                  );
                  return (
                    <button
                      key={task.id}
                      className="group rounded-box hover:bg-base-200 flex items-center gap-3 p-3 text-left transition"
                      onClick={() => onOpenTask(task)}>
                      <div className="min-w-0 flex-1">
                        <div className="flex items-center gap-2">
                          <span className="text-base-content/45 text-[11px] font-semibold">
                            {project?.key}
                          </span>
                          {isOverdue(task) ? (
                            <span className="badge badge-error badge-xs">
                              overdue
                            </span>
                          ) : null}
                        </div>
                        <p className="truncate text-sm font-medium">
                          {task.title}
                        </p>
                        <p className="text-base-content/50 mt-0.5 text-xs">
                          Due {formatDate(task.due_date)} · {task.estimate} pts
                        </p>
                      </div>
                      <div className="hidden flex-col items-end gap-1 sm:flex">
                        <PriorityBadge priority={task.priority} />
                        <StatusBadge status={task.status} />
                      </div>
                      <PiArrowRight className="text-base-content/30 group-hover:text-base-content size-4 transition group-hover:translate-x-0.5" />
                    </button>
                  );
                })
              ) : (
                <p className="text-base-content/55 p-5 text-sm">
                  No open work requires attention.
                </p>
              )}
            </div>
          </div>

          <h2 className="pt-2 text-lg font-semibold">Recent activity</h2>
          <div className="card bg-base-100">
            <div className="card-body p-4">
              <div className="space-y-3">
                {(dashboard.recent_activity.length
                  ? dashboard.recent_activity
                  : activity
                )
                  .slice(0, 7)
                  .map((item) => {
                    const actor = memberById(members, item.actor_id);
                    return (
                      <div key={item.id} className="flex gap-3">
                        <Avatar member={actor} size="size-6" />
                        <div className="min-w-0">
                          <p className="text-sm leading-5">{item.message}</p>
                          <p className="text-base-content/45 text-xs">
                            {formatDateTime(item.created_at)}
                          </p>
                        </div>
                      </div>
                    );
                  })}
              </div>
            </div>
          </div>
        </section>
        ) : null}
      </div>
    </div>
  );
}
