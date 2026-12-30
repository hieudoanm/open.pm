'use client';

import { DragEvent, useState } from 'react';
import { PiCaretLeft, PiCaretRight, PiPlus } from 'react-icons/pi';

import type { Label, Member, Project, Task } from '@/lib/types';
import {
  compareTasks,
  formatDate,
  isOverdue,
  memberById,
  STATUSES,
} from '@/lib/workflow';

import { Avatar, EmptyState, PageHeader, PriorityBadge } from './ui';

function TaskCard({
  task,
  project,
  member,
  labels,
  onOpen,
  onMove,
  canWrite,
}: {
  task: Task;
  project?: Project;
  member?: Member;
  labels: Label[];
  onOpen: (task: Task) => void;
  onMove: (id: string, status: string, position: number) => Promise<void>;
  canWrite: boolean;
}) {
  const statusIndex = STATUSES.findIndex((status) => status.id === task.status);
  const taskLabels = labels.filter((label) => task.labels.includes(label.id));
  return (
    <article
      draggable={canWrite}
      onDragStart={(event) => {
        event.dataTransfer.setData('text/openpm-task', task.id);
        event.dataTransfer.effectAllowed = 'move';
      }}
      className="group rounded-box border-base-300 bg-base-100 hover:border-base-content/25 cursor-grab overflow-hidden border shadow-none transition active:cursor-grabbing">
      {task.cover_color ? (
        <div
          className="h-2 w-full"
          style={{ backgroundColor: task.cover_color }}
          data-testid="card-cover"
        />
      ) : null}
      <div className="p-3">
      <button className="block w-full text-left" onClick={() => onOpen(task)}>
        <div className="flex items-start justify-between gap-2">
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-1.5">
              <span className="text-base-content/45 text-[11px] font-bold">
                {project?.key}
              </span>
              <span className="badge badge-ghost badge-xs capitalize">
                {task.kind}
              </span>
              {isOverdue(task) ? (
                <span className="badge badge-error badge-xs">overdue</span>
              ) : null}
            </div>
            <h3 className="mt-1 line-clamp-2 text-sm leading-5 font-medium">
              {task.title}
            </h3>
          </div>
          <PriorityBadge priority={task.priority} />
        </div>
        {taskLabels.length ? (
          <div className="mt-2 flex flex-wrap gap-1">
            {taskLabels.slice(0, 3).map((label) => (
              <span
                key={label.id}
                className="rounded-full px-2 py-0.5 text-[10px] font-medium text-white"
                style={{ backgroundColor: label.color }}>
                {label.name}
              </span>
            ))}
          </div>
        ) : null}
      </button>
      <div className="border-base-200 mt-3 flex items-center justify-between border-t pt-2">
        <div className="flex items-center gap-2">
          <Avatar member={member} size="size-6" />
          <span className="text-base-content/50 text-xs">
            {task.estimate} pts
          </span>
          <span
            className={`text-xs ${isOverdue(task) ? 'text-error font-medium' : 'text-base-content/50'}`}>
            {formatDate(task.due_date)}
          </span>
          {task.vote_count > 0 ? (
            <span
              className="badge badge-outline badge-xs"
              title={`${task.vote_count} vote${task.vote_count === 1 ? '' : 's'}`}>
              ▲ {task.vote_count}
            </span>
          ) : null}
          {task.checklist_progress && task.checklist_progress[1] > 0 ? (
            <span
              className={`badge badge-xs ${task.checklist_progress[0] === task.checklist_progress[1] ? 'badge-success' : 'badge-outline'}`}
              title="Checklist progress">
              ☑ {task.checklist_progress[0]}/{task.checklist_progress[1]}
            </span>
          ) : null}
        </div>
        {canWrite ? (
          <div className="flex opacity-0 transition group-hover:opacity-100">
            <button
              className="btn btn-xs btn-circle btn-ghost"
              aria-label="Move backward"
              disabled={statusIndex <= 0}
              onClick={() =>
                void onMove(task.id, STATUSES[statusIndex - 1].id, 0)
              }>
              <PiCaretLeft />
            </button>
            <button
              className="btn btn-xs btn-circle btn-ghost"
              aria-label="Move forward"
              disabled={statusIndex >= STATUSES.length - 1}
              onClick={() =>
                void onMove(task.id, STATUSES[statusIndex + 1].id, 0)
              }>
              <PiCaretRight />
            </button>
          </div>
        ) : null}
      </div>
      </div>
    </article>
  );
}

export default function BoardView({
  tasks,
  projects,
  members,
  labels,
  projectFilter,
  onProjectFilter,
  onOpenTask,
  onMoveTask,
  onNewTask,
  canWrite = true,
}: {
  tasks: Task[];
  projects: Project[];
  members: Member[];
  labels: Label[];
  projectFilter: string;
  onProjectFilter: (value: string) => void;
  onOpenTask: (task: Task) => void;
  onMoveTask: (id: string, status: string, position: number) => Promise<void>;
  onNewTask: () => void;
  canWrite?: boolean;
}) {
  const [dropStatus, setDropStatus] = useState<string | null>(null);

  function drop(event: DragEvent, status: string) {
    event.preventDefault();
    const id = event.dataTransfer.getData('text/openpm-task');
    setDropStatus(null);
    if (!id || !canWrite) return;
    const position = tasks.filter((task) => task.status === status).length;
    void onMoveTask(id, status, position);
  }

  return (
    <div className="flex h-full flex-col">
      <PageHeader
        eyebrow="Execution"
        title="Software factory board"
        description="Move work through backlog, dev, unit/e2e test and release. Drag cards or use the accessible controls."
        actions={
          <>
            <select
              className="select select-bordered select-sm w-44"
              value={projectFilter}
              onChange={(event) => onProjectFilter(event.target.value)}>
              <option value="all">All projects</option>
              {projects.map((project) => (
                <option key={project.id} value={project.id}>
                  {project.key} — {project.name}
                </option>
              ))}
            </select>
            {canWrite ? (
              <button className="btn btn-primary" onClick={onNewTask}>
                <PiPlus /> New work item
              </button>
            ) : null}
          </>
        }
      />
      {!tasks.length ? (
        <EmptyState
          title="No work items match"
          body="Create work or change the project filter to populate the board."
          action={
            canWrite ? (
              <button className="btn btn-primary" onClick={onNewTask}>
                <PiPlus /> New work item
              </button>
            ) : undefined
          }
        />
      ) : (
        <div className="no-scrollbar flex min-h-0 flex-1 gap-4 overflow-x-auto pb-4">
          {STATUSES.map((status) => {
            const columnTasks = tasks
              .filter((task) => task.status === status.id)
              .sort(compareTasks);
            const points = columnTasks.reduce(
              (sum, task) => sum + task.estimate,
              0
            );
            return (
              <section
                key={status.id}
                className={`rounded-box bg-base-200/70 flex w-72 shrink-0 flex-col p-2 transition ${dropStatus === status.id ? 'board-column-drop' : ''}`}
                onDragOver={(event) => {
                  event.preventDefault();
                  setDropStatus(status.id);
                }}
                onDragLeave={() =>
                  setDropStatus((current) =>
                    current === status.id ? null : current
                  )
                }
                onDrop={(event) => drop(event, status.id)}>
                <header className="flex items-center justify-between px-2 py-2">
                  <div>
                    <h2 className="text-sm font-semibold">{status.label}</h2>
                    <p className="text-base-content/45 text-xs">
                      {columnTasks.length} items · {points} pts
                    </p>
                  </div>
                  {canWrite ? (
                    <button
                      className="btn btn-xs btn-circle btn-ghost"
                      aria-label={`Add to ${status.label}`}
                      onClick={onNewTask}>
                      <PiPlus />
                    </button>
                  ) : null}
                </header>
                <div className="no-scrollbar min-h-24 flex-1 space-y-2 overflow-y-auto p-1">
                  {columnTasks.map((task) => (
                    <TaskCard
                      key={task.id}
                      task={task}
                      project={projects.find(
                        (project) => project.id === task.project_id
                      )}
                      member={memberById(members, task.assignee_id)}
                      labels={labels}
                      onOpen={onOpenTask}
                      onMove={onMoveTask}
                      canWrite={canWrite}
                    />
                  ))}
                  {!columnTasks.length ? (
                    <div className="rounded-box border-base-content/15 text-base-content/40 grid h-20 place-items-center border border-dashed text-xs">
                      Drop work here
                    </div>
                  ) : null}
                </div>
              </section>
            );
          })}
        </div>
      )}
    </div>
  );
}
