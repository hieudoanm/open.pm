import { PiDiamond, PiPencilSimple, PiPlus, PiTrash } from 'react-icons/pi';

import type { Milestone, Project, Sprint, Task } from '@/lib/types';
import { clamp, dateValue, formatDate } from '@/lib/workflow';

import { EmptyState, PageHeader, StatusBadge } from './ui';

const DAY = 24 * 60 * 60 * 1000;
const LOADED_AT = Date.now();

function barStyle(start: number, end: number, min: number, span: number) {
  const left = clamp(((start - min) / span) * 100, 0, 100);
  const width = clamp(((end - start) / span) * 100, 1.25, 100 - left);
  return { left: `${left}%`, width: `${width}%` };
}

export default function RoadmapView({
  projects,
  tasks,
  sprints,
  milestones = [],
  onOpenTask,
  onNewSprint,
  onEditSprint,
  onDeleteSprint,
  onNewMilestone = () => undefined,
  onEditMilestone = () => undefined,
  onDeleteMilestone = async () => undefined,
  canAdmin = true,
  canWrite = true,
}: {
  projects: Project[];
  tasks: Task[];
  sprints: Sprint[];
  milestones?: Milestone[];
  onOpenTask: (task: Task) => void;
  onNewSprint: () => void;
  onEditSprint: (sprint: Sprint) => void;
  onDeleteSprint: (sprint: Sprint) => Promise<void>;
  onNewMilestone?: () => void;
  onEditMilestone?: (milestone: Milestone) => void;
  onDeleteMilestone?: (milestone: Milestone) => Promise<void>;
  canAdmin?: boolean;
  canWrite?: boolean;
}) {
  const now = LOADED_AT;
  const dates = [
    ...projects.flatMap((project) => [project.start_date, project.due_date]),
    ...tasks.flatMap((task) => [task.start_date, task.due_date]),
    ...sprints.flatMap((sprint) => [sprint.start_date, sprint.end_date]),
    ...milestones.map((milestone) => milestone.date),
  ]
    .map(dateValue)
    .filter((value): value is number => value !== null);
  const min = dates.length ? Math.min(...dates) - 5 * DAY : now - 30 * DAY;
  const max = dates.length ? Math.max(...dates) + 5 * DAY : now + 60 * DAY;
  const span = Math.max(max - min, DAY);
  const todayLeft = clamp(((now - min) / span) * 100, 0, 100);

  return (
    <div>
      <PageHeader
        eyebrow="Planning"
        title="Roadmap and sprint timeline"
        description="See project windows, sprint cadence and dated deliverables in one portfolio timeline."
        actions={
          canAdmin ? (
            <button className="btn btn-primary" onClick={onNewSprint}>
              <PiPlus /> New sprint
            </button>
          ) : null
        }
      />
      {!projects.length ? (
        <EmptyState
          title="Nothing to schedule"
          body="Create projects and work items with dates to build a roadmap."
        />
      ) : (
        <div className="grid gap-6 xl:grid-cols-[1fr_320px]">
          <div className="rounded-box border-base-300 bg-base-100 overflow-x-auto border">
            <div className="min-w-[860px]">
              <div className="border-base-300 bg-base-200/60 text-base-content/55 grid grid-cols-[220px_1fr] border-b text-xs font-semibold">
                <div className="p-3">Initiative</div>
                <div className="relative p-3">
                  <span>
                    {formatDate(new Date(min).toISOString().slice(0, 10))}
                  </span>
                  <span className="absolute right-3">
                    {formatDate(new Date(max).toISOString().slice(0, 10))}
                  </span>
                </div>
              </div>
              {projects.map((project) => {
                const projectTasks = tasks.filter(
                  (task) =>
                    task.project_id === project.id &&
                    (task.start_date || task.due_date)
                );
                const projectStart =
                  dateValue(project.start_date) ?? now - 14 * DAY;
                const projectEnd =
                  dateValue(project.due_date) ?? projectStart + 45 * DAY;
                return (
                  <div
                    key={project.id}
                    className="border-base-200 border-b last:border-b-0">
                    <div className="grid grid-cols-[220px_1fr] items-center">
                      <div className="p-3">
                        <div className="flex items-center gap-2">
                          <span
                            className="size-2.5 rounded-full"
                            style={{ backgroundColor: project.color }}
                          />
                          <span className="text-base-content/45 text-xs font-bold">
                            {project.key}
                          </span>
                        </div>
                        <p className="mt-1 truncate text-sm font-semibold">
                          {project.name}
                        </p>
                      </div>
                      <div className="timeline-grid border-base-200 relative h-16 overflow-hidden border-l">
                        <div
                          className="absolute top-2 h-5 rounded-full opacity-90"
                          style={{
                            ...barStyle(projectStart, projectEnd, min, span),
                            backgroundColor: project.color,
                          }}
                          title={`${project.name}: ${formatDate(project.start_date)} — ${formatDate(project.due_date)}`}
                        />
                        <div
                          className="bg-error/70 absolute top-8 bottom-1 w-px"
                          style={{ left: `${todayLeft}%` }}
                          title="Today"
                        />
                        {milestones
                          .filter((milestone) => milestone.project_id === project.id)
                          .map((milestone) => {
                            const position = dateValue(milestone.date);
                            if (position === null) return null;
                            const left = clamp(((position - min) / span) * 100, 0, 100);
                            return (
                              <span
                                key={milestone.id}
                                className="absolute top-9 z-10 -translate-x-1/2"
                                style={{ left: `${left}%`, color: milestone.color }}
                                title={`${milestone.name} · ${formatDate(milestone.date)}`}>
                                <PiDiamond className="size-3.5" />
                              </span>
                            );
                          })}
                      </div>
                    </div>
                    {projectTasks.slice(0, 6).map((task) => {
                      const due =
                        dateValue(task.due_date) ??
                        dateValue(task.start_date) ??
                        now;
                      const start = dateValue(task.start_date) ?? due - 7 * DAY;
                      return (
                        <div
                          key={task.id}
                          className="border-base-200/70 grid grid-cols-[220px_1fr] items-center border-t">
                          <button
                            className="text-base-content/65 hover:text-base-content truncate p-2 pl-8 text-left text-xs"
                            onClick={() => onOpenTask(task)}>
                            {task.title}
                          </button>
                          <div className="timeline-grid border-base-200 relative h-8 border-l">
                            <button
                              className="bg-base-content/75 hover:bg-base-content absolute top-1.5 h-4 rounded-full"
                              style={barStyle(start, due, min, span)}
                              onClick={() => onOpenTask(task)}
                              title={`${task.title} · due ${formatDate(task.due_date)}`}
                            />
                          </div>
                        </div>
                      );
                    })}
                  </div>
                );
              })}
            </div>
          </div>

          <aside className="space-y-4">
            <div className="card bg-base-100">
              <div className="card-body p-5">
                <div className="flex items-center justify-between">
                  <h2 className="font-semibold">Sprints</h2>
                  {canAdmin ? (
                    <button
                      className="btn btn-xs btn-primary"
                      onClick={onNewSprint}>
                      <PiPlus /> New
                    </button>
                  ) : null}
                </div>
                <div className="mt-4 space-y-3">
                  {sprints.map((sprint) => {
                    const project = projects.find(
                      (item) => item.id === sprint.project_id
                    );
                    return (
                      <div
                        key={sprint.id}
                        className="rounded-box border-base-300 border p-3">
                        <div className="flex items-start justify-between gap-2">
                          <div>
                            <p className="text-base-content/45 text-xs font-semibold">
                              {project?.key}
                            </p>
                            <h3 className="text-sm font-semibold">
                              {sprint.name}
                            </h3>
                          </div>
                          <StatusBadge
                            status={
                              sprint.status === 'completed'
                                ? 'done'
                                : sprint.status === 'active'
                                  ? 'in_progress'
                                  : 'backlog'
                            }
                          />
                        </div>
                        <p className="text-base-content/55 mt-2 line-clamp-2 text-xs leading-5">
                          {sprint.goal}
                        </p>
                        <p className="text-base-content/45 mt-2 text-xs">
                          {formatDate(sprint.start_date)} —{' '}
                          {formatDate(sprint.end_date)}
                        </p>
                        {(() => {
                          const sprintTasks = tasks.filter(
                            (task) =>
                              task.sprint_id === sprint.id &&
                              task.status !== 'done' &&
                              task.status !== 'cancelled'
                          );
                          const points = sprintTasks.reduce(
                            (sum, task) => sum + task.estimate,
                            0
                          );
                          return points ? (
                            <p className="text-base-content/55 mt-1 text-xs tabular-nums">
                              {points} open points across {sprintTasks.length} items
                            </p>
                          ) : null;
                        })()}
                        {canAdmin ? (
                          <div className="mt-3 flex justify-end gap-1">
                            <button
                              className="btn btn-xs btn-ghost"
                              onClick={() => onEditSprint(sprint)}>
                              <PiPencilSimple /> Edit
                            </button>
                            <button
                              className="btn btn-xs btn-ghost text-error"
                              onClick={() => void onDeleteSprint(sprint)}>
                              <PiTrash /> Delete
                            </button>
                          </div>
                        ) : null}
                      </div>
                    );
                  })}
                  {!sprints.length ? (
                    <p className="text-base-content/50 text-sm">
                      No sprints yet.
                    </p>
                  ) : null}
                </div>
              </div>
            </div>
            <div className="card bg-base-100">
              <div className="card-body p-5">
                <div className="flex items-center justify-between">
                  <h2 className="font-semibold">Milestones</h2>
                  {canWrite ? (
                    <button
                      className="btn btn-xs btn-primary"
                      aria-label="New milestone"
                      onClick={onNewMilestone}>
                      <PiPlus /> New
                    </button>
                  ) : null}
                </div>
                <div className="mt-4 space-y-2">
                  {[...milestones]
                    .sort((a, b) => a.date.localeCompare(b.date))
                    .map((milestone) => {
                      const project = projects.find(
                        (item) => item.id === milestone.project_id
                      );
                      return (
                        <div
                          key={milestone.id}
                          className="rounded-box border-base-300 flex items-center justify-between gap-2 border p-3">
                          <div className="flex min-w-0 items-center gap-2">
                            <PiDiamond
                              className="size-4 shrink-0"
                             
                              style={{ color: milestone.color }}
                            />
                            <div className="min-w-0">
                              <p className="truncate text-sm font-semibold">
                                {milestone.name}
                              </p>
                              <p className="text-base-content/45 text-xs">
                                {project?.key} · {formatDate(milestone.date)}
                              </p>
                            </div>
                          </div>
                          {canWrite ? (
                            <div className="flex shrink-0 gap-1">
                              <button
                                className="btn btn-xs btn-circle btn-ghost"
                                aria-label={`Edit milestone ${milestone.name}`}
                                onClick={() => onEditMilestone(milestone)}>
                                <PiPencilSimple />
                              </button>
                              <button
                                className="btn btn-xs btn-circle btn-ghost text-error"
                                aria-label={`Delete milestone ${milestone.name}`}
                                onClick={() => void onDeleteMilestone(milestone)}>
                                <PiTrash />
                              </button>
                            </div>
                          ) : null}
                        </div>
                      );
                    })}
                  {!milestones.length ? (
                    <p className="text-base-content/50 text-sm">
                      No milestones yet. Mark releases and deadlines on the roadmap.
                    </p>
                  ) : null}
                </div>
              </div>
            </div>
            <div className="card bg-base-100">
              <div className="card-body text-base-content/60 p-5 text-sm">
                <h2 className="text-base-content font-semibold">
                  Planning convention
                </h2>
                <p className="mt-2 leading-6">
                  Project bars use project start and target dates. Work-item
                  bars default to a seven-day window ending on their due date
                  when no explicit start date is set.
                </p>
              </div>
            </div>
          </aside>
        </div>
      )}
    </div>
  );
}
