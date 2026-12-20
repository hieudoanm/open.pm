'use client';

import { useMemo, useState } from 'react';
import { PiMagnifyingGlass, PiPlus } from 'react-icons/pi';

import type {
  Label,
  Member,
  Project,
  Sprint,
  Task,
  UpdateTaskInput,
} from '@/lib/types';
import { formatDate, isOverdue, PRIORITIES, STATUSES } from '@/lib/workflow';

import {
  Avatar,
  EmptyState,
  PageHeader,
  PriorityBadge,
  StatusBadge,
} from './ui';

export default function TableView({
  tasks,
  projects,
  members,
  sprints,
  labels,
  onOpenTask,
  onUpdateTask,
  onNewTask,
  canWrite = true,
}: {
  tasks: Task[];
  projects: Project[];
  members: Member[];
  sprints: Sprint[];
  labels: Label[];
  onOpenTask: (task: Task) => void;
  onUpdateTask: (id: string, input: UpdateTaskInput) => Promise<void>;
  onNewTask: () => void;
  canWrite?: boolean;
}) {
  const [query, setQuery] = useState('');
  const [status, setStatus] = useState('all');
  const [assignee, setAssignee] = useState('all');

  const filtered = useMemo(() => {
    const needle = query.trim().toLowerCase();
    return tasks.filter((task) => {
      const matchesQuery =
        !needle ||
        `${task.title} ${task.description}`.toLowerCase().includes(needle);
      const matchesStatus = status === 'all' || task.status === status;
      const matchesAssignee =
        assignee === 'all' ||
        (assignee === 'unassigned'
          ? !task.assignee_id
          : task.assignee_id === assignee);
      return matchesQuery && matchesStatus && matchesAssignee;
    });
  }, [tasks, query, status, assignee]);

  return (
    <div>
      <PageHeader
        eyebrow="Work items"
        title="Operational table"
        description="Search, triage and edit dense work-item metadata without opening every detail page."
        actions={
          canWrite ? (
              <button className="btn btn-primary" onClick={onNewTask}>
                <PiPlus /> New work item
              </button>
            ) : null
        }
      />
      <div className="mb-4 flex flex-wrap gap-2">
        <label className="input input-bordered flex min-w-64 items-center gap-2">
          <PiMagnifyingGlass className="text-base-content/40" />
          <input
            className="grow"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder="Search title or description"
          />
        </label>
        <select
          className="select select-bordered"
          value={status}
          onChange={(event) => setStatus(event.target.value)}>
          <option value="all">All statuses</option>
          {STATUSES.map((item) => (
            <option key={item.id} value={item.id}>
              {item.label}
            </option>
          ))}
        </select>
        <select
          className="select select-bordered"
          value={assignee}
          onChange={(event) => setAssignee(event.target.value)}>
          <option value="all">All assignees</option>
          <option value="unassigned">Unassigned</option>
          {members.map((member) => (
            <option key={member.id} value={member.id}>
              {member.name}
            </option>
          ))}
        </select>
      </div>
      {!filtered.length ? (
        <EmptyState
          title="No matching work"
          body="Adjust the filters or create a work item in this project scope."
          action={
            canWrite ? (
              <button className="btn btn-primary" onClick={onNewTask}>
                <PiPlus /> New work item
              </button>
            ) : null
          }
        />
      ) : (
        <div className="rounded-box border-base-300 bg-base-100 overflow-x-auto border">
          <table className="table-pin-rows table">
            <thead>
              <tr>
                <th>Work item</th>
                <th>Status</th>
                <th>Priority</th>
                <th>Assignee</th>
                <th>Sprint</th>
                <th>Estimate</th>
                <th>Due</th>
                <th>Labels</th>
              </tr>
            </thead>
            <tbody>
              {filtered.map((task) => {
                const project = projects.find(
                  (item) => item.id === task.project_id
                );
                return (
                  <tr key={task.id} className="hover">
                    <td className="min-w-72">
                      <button
                        className="block max-w-xl text-left"
                        onClick={() => onOpenTask(task)}>
                        <span className="text-base-content/45 mr-2 text-xs font-bold">
                          {project?.key}
                        </span>
                        <span className="font-medium">{task.title}</span>
                        <span className="text-base-content/50 mt-1 line-clamp-1 block text-xs">
                          {task.description}
                        </span>
                      </button>
                    </td>
                    <td>
                      <select
                        className="select select-bordered select-sm w-32"
                        value={task.status}
                        disabled={!canWrite}
                        onChange={(event) =>
                          void onUpdateTask(task.id, {
                            status: event.target.value,
                          })
                        }>
                        {STATUSES.map((item) => (
                          <option key={item.id} value={item.id}>
                            {item.label}
                          </option>
                        ))}
                      </select>
                    </td>
                    <td>
                      <select
                        className="select select-bordered select-sm w-28"
                        value={task.priority}
                        disabled={!canWrite}
                        onChange={(event) =>
                          void onUpdateTask(task.id, {
                            priority: event.target.value,
                          })
                        }>
                        {PRIORITIES.map((item) => (
                          <option key={item.id} value={item.id}>
                            {item.label}
                          </option>
                        ))}
                      </select>
                    </td>
                    <td>
                      <div className="flex items-center gap-2">
                        <Avatar
                          member={members.find(
                            (member) => member.id === task.assignee_id
                          )}
                          size="size-6"
                        />
                        <select
                          className="select select-bordered select-sm w-36"
                          value={task.assignee_id ?? ''}
                          disabled={!canWrite}
                          onChange={(event) =>
                            void onUpdateTask(task.id, {
                              assignee_id: event.target.value || null,
                            })
                          }>
                          <option value="">Unassigned</option>
                          {members.map((member) => (
                            <option key={member.id} value={member.id}>
                              {member.name}
                            </option>
                          ))}
                        </select>
                      </div>
                    </td>
                    <td>
                      <select
                        className="select select-bordered select-sm w-40"
                        value={task.sprint_id ?? ''}
                        disabled={!canWrite}
                        onChange={(event) =>
                          void onUpdateTask(task.id, {
                            sprint_id: event.target.value || null,
                          })
                        }>
                        <option value="">No sprint</option>
                        {sprints
                          .filter(
                            (sprint) => sprint.project_id === task.project_id
                          )
                          .map((sprint) => (
                            <option key={sprint.id} value={sprint.id}>
                              {sprint.name}
                            </option>
                          ))}
                      </select>
                    </td>
                    <td className="tabular-nums">{task.estimate}</td>
                    <td>
                      <span
                        className={
                          isOverdue(task) ? 'text-error font-medium' : ''
                        }>
                        {formatDate(task.due_date)}
                      </span>
                    </td>
                    <td>
                      <div className="flex max-w-44 flex-wrap gap-1">
                        {labels
                          .filter((label) => task.labels.includes(label.id))
                          .map((label) => (
                            <span
                              key={label.id}
                              className="rounded-full px-2 py-0.5 text-[10px] text-white"
                              style={{ backgroundColor: label.color }}>
                              {label.name}
                            </span>
                          ))}
                      </div>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
      <div className="text-base-content/50 mt-3 flex items-center gap-2 text-xs">
        <StatusBadge status="in_progress" />
        <PriorityBadge priority="high" />
        <span>Inline edits save immediately to the Rust API.</span>
      </div>
    </div>
  );
}
