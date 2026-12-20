'use client';

import { useEffect, useMemo, useState } from 'react';
import { PiBookmarkSimple, PiMagnifyingGlass, PiPlus } from 'react-icons/pi';

import { api, post, remove } from '@/lib/api';
import type {
  Label,
  Member,
  Project,
  SavedView,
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
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [groupByEpic, setGroupByEpic] = useState(false);
  const [savedViews, setSavedViews] = useState<SavedView[]>([]);
  const [bulkBusy, setBulkBusy] = useState(false);

  useEffect(() => {
    let cancelled = false;
    void api<SavedView[]>('/api/views')
      .then((views) => {
        if (!cancelled) setSavedViews(views);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);

  function toggleSelected(id: string) {
    setSelected((current) => {
      const next = new Set(current);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  async function bulkUpdate(input: UpdateTaskInput) {
    if (!selected.size) return;
    setBulkBusy(true);
    try {
      for (const id of selected) {
        await onUpdateTask(id, input);
      }
      setSelected(new Set());
    } finally {
      setBulkBusy(false);
    }
  }

  async function saveCurrentView() {
    const name = window.prompt('Name this view');
    if (!name?.trim()) return;
    const view = await post<SavedView>('/api/views', {
      name: name.trim(),
      view: 'table',
      filters: { query, status, assignee },
    });
    setSavedViews((items) => [...items, view]);
  }

  function applyView(view: SavedView) {
    setQuery(view.filters.query ?? '');
    setStatus(view.filters.status ?? 'all');
    setAssignee(view.filters.assignee ?? 'all');
  }

  async function deleteView(view: SavedView) {
    await remove(`/api/views/${view.id}`);
    setSavedViews((items) => items.filter((item) => item.id !== view.id));
  }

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
        <label className="btn btn-outline gap-2">
          <input
            type="checkbox"
            className="checkbox checkbox-sm"
            checked={groupByEpic}
            onChange={(event) => setGroupByEpic(event.target.checked)}
          />
          Group by epic
        </label>
        <div className="dropdown">
          <button className="btn btn-outline" tabIndex={0}>
            <PiBookmarkSimple /> Views
          </button>
          <ul className="dropdown-content menu rounded-box bg-base-100 z-20 w-60 border border-base-300 p-2 shadow-lg">
            {savedViews.map((view) => (
              <li key={view.id}>
                <div className="flex items-center justify-between gap-1">
                  <button className="flex-1 truncate text-left" onClick={() => applyView(view)}>
                    {view.name}
                  </button>
                  <button
                    className="btn btn-xs btn-ghost text-error"
                    aria-label={`Delete view ${view.name}`}
                    onClick={() => void deleteView(view)}>
                    ×
                  </button>
                </div>
              </li>
            ))}
            <li>
              <button onClick={() => void saveCurrentView()}>Save current filters…</button>
            </li>
          </ul>
        </div>
      </div>
      {selected.size ? (
        <div className="rounded-box border-primary/30 bg-primary/5 mb-4 flex flex-wrap items-center gap-3 border px-4 py-2.5">
          <span className="text-sm font-medium tabular-nums">
            {selected.size} selected
          </span>
          {bulkBusy ? <span className="loading loading-spinner loading-xs" /> : null}
          <select
            className="select select-bordered select-sm"
            value=""
            disabled={bulkBusy || !canWrite}
            onChange={(event) => {
              if (event.target.value) void bulkUpdate({ status: event.target.value });
              event.target.value = '';
            }}>
            <option value="">Set status…</option>
            {STATUSES.map((item) => (
              <option key={item.id} value={item.id}>
                {item.label}
              </option>
            ))}
          </select>
          <select
            className="select select-bordered select-sm"
            value=""
            disabled={bulkBusy || !canWrite}
            onChange={(event) => {
              void bulkUpdate({
                assignee_id:
                  event.target.value === '__unassigned'
                    ? null
                    : event.target.value || null,
              });
              event.target.value = '';
            }}>
            <option value="">Reassign…</option>
            <option value="__unassigned">Unassigned</option>
            {members.map((member) => (
              <option key={member.id} value={member.id}>
                {member.name}
              </option>
            ))}
          </select>
          <select
            className="select select-bordered select-sm"
            value=""
            disabled={bulkBusy || !canWrite}
            onChange={(event) => {
              if (event.target.value) void bulkUpdate({ priority: event.target.value });
              event.target.value = '';
            }}>
            <option value="">Set priority…</option>
            {PRIORITIES.map((item) => (
              <option key={item.id} value={item.id}>
                {item.label}
              </option>
            ))}
          </select>
          <button
            className="btn btn-sm btn-ghost"
            onClick={() => setSelected(new Set())}>
            Clear
          </button>
        </div>
      ) : null}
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
                {canWrite ? (
                  <th className="w-8">
                    <input
                      type="checkbox"
                      className="checkbox checkbox-sm"
                      aria-label="Select all filtered tasks"
                      checked={
                        filtered.length > 0 &&
                        filtered.every((task) => selected.has(task.id))
                      }
                      onChange={(event) => {
                        setSelected(
                          event.target.checked
                            ? new Set(filtered.map((task) => task.id))
                            : new Set()
                        );
                      }}
                    />
                  </th>
                ) : null}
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
              {(groupByEpic
                ? [
                    ...[...filtered].sort((a, b) => {
                      const epicA = a.parent_id ?? '';
                      const epicB = b.parent_id ?? '';
                      return epicA.localeCompare(epicB) || a.position - b.position;
                    }),
                  ]
                : filtered
              ).map((task) => {
                const project = projects.find(
                  (item) => item.id === task.project_id
                );
                return (
                  <tr key={task.id} className={selected.has(task.id) ? 'hover bg-primary/5' : 'hover'}>
                    {canWrite ? (
                      <td>
                        <input
                          type="checkbox"
                          className="checkbox checkbox-sm"
                          aria-label={`Select ${task.title}`}
                          checked={selected.has(task.id)}
                          onChange={() => toggleSelected(task.id)}
                        />
                      </td>
                    ) : null}
                    <td className="min-w-72">
                      <button
                        className="block max-w-xl text-left"
                        onClick={() => onOpenTask(task)}>
                        <span className="text-base-content/45 mr-2 text-xs font-bold">
                          {project?.key}
                        </span>
                        {task.parent_id ? (
                          <span className="badge badge-ghost badge-xs mr-2">
                            {tasks.find((candidate) => candidate.id === task.parent_id)?.title ?? 'epic'}
                          </span>
                        ) : null}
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
