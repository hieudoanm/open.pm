'use client';

import { FormEvent, useEffect, useState } from 'react';
import {
  PiCalendarBlank,
  PiChatCircleText,
  PiPencilSimple,
  PiTrash,
  PiX,
} from 'react-icons/pi';

import { api, post } from '@/lib/api';
import type {
  Comment,
  Label,
  Member,
  Project,
  Sprint,
  Task,
  UpdateTaskInput,
} from '@/lib/types';
import {
  formatDate,
  formatDateTime,
  isOverdue,
  memberById,
  PRIORITIES,
  STATUSES,
} from '@/lib/workflow';

import { Avatar, PriorityBadge, StatusBadge } from './ui';

export default function TaskDrawer({
  task,
  project,
  sprint,
  members,
  labels,
  onClose,
  onEdit,
  onDelete,
  onUpdate,
  onChanged,
}: {
  task: Task;
  project?: Project;
  sprint?: Sprint;
  members: Member[];
  labels: Label[];
  onClose: () => void;
  onEdit: (task: Task) => void;
  onDelete: (task: Task) => Promise<void>;
  onUpdate: (id: string, input: UpdateTaskInput) => Promise<void>;
  onChanged: () => Promise<void>;
}) {
  const [comments, setComments] = useState<Comment[]>([]);
  const [loadingComments, setLoadingComments] = useState(true);
  const [commentError, setCommentError] = useState<string | null>(null);
  const [body, setBody] = useState('');
  const [authorId, setAuthorId] = useState(members[0]?.id ?? '');

  useEffect(() => {
    let cancelled = false;
    api<Comment[]>(`/api/tasks/${task.id}/comments`)
      .then((items) => {
        if (!cancelled) setComments(items);
      })
      .catch((cause) => {
        if (!cancelled)
          setCommentError(
            cause instanceof Error ? cause.message : 'Unable to load comments'
          );
      })
      .finally(() => {
        if (!cancelled) setLoadingComments(false);
      });
    return () => {
      cancelled = true;
    };
  }, [task.id]);

  async function submitComment(event: FormEvent) {
    event.preventDefault();
    if (!body.trim()) return;
    try {
      const comment = await post<Comment>(`/api/tasks/${task.id}/comments`, {
        body,
        author_id: authorId || null,
      });
      setComments((items) => [...items, comment]);
      setBody('');
      setCommentError(null);
      await onChanged();
    } catch (cause) {
      setCommentError(
        cause instanceof Error ? cause.message : 'Unable to add comment'
      );
    }
  }

  const assignee = memberById(members, task.assignee_id);
  const reporter = memberById(members, task.reporter_id);
  const taskLabels = labels.filter((label) => task.labels.includes(label.id));

  return (
    <div
      className="fixed inset-0 z-40 bg-black/35 backdrop-blur-sm"
      role="dialog"
      aria-modal="true">
      <button
        className="absolute inset-0 cursor-default"
        aria-label="Close task details"
        onClick={onClose}
      />
      <aside className="border-base-300 bg-base-100 absolute top-0 right-0 flex h-full w-full max-w-2xl flex-col border-l shadow-2xl">
        <header className="border-base-300 border-b p-5">
          <div className="flex items-start justify-between gap-4">
            <div className="min-w-0">
              <div className="flex flex-wrap items-center gap-2">
                <span className="text-base-content/45 text-xs font-bold">
                  {project?.key}
                </span>
                <StatusBadge status={task.status} />
                <PriorityBadge priority={task.priority} />
                {isOverdue(task) ? (
                  <span className="badge badge-error badge-sm">overdue</span>
                ) : null}
              </div>
              <h1 className="mt-2 text-2xl leading-tight font-semibold">
                {task.title}
              </h1>
            </div>
            <div className="flex shrink-0 gap-1">
              <button
                className="btn btn-sm btn-circle btn-ghost"
                aria-label="Edit task"
                onClick={() => onEdit(task)}>
                <PiPencilSimple />
              </button>
              <button
                className="btn btn-sm btn-circle btn-ghost text-error"
                aria-label="Delete task"
                onClick={() => void onDelete(task)}>
                <PiTrash />
              </button>
              <button
                className="btn btn-sm btn-circle btn-ghost"
                aria-label="Close"
                onClick={onClose}>
                <PiX />
              </button>
            </div>
          </div>
        </header>

        <div className="no-scrollbar grid min-h-0 flex-1 gap-0 overflow-y-auto lg:grid-cols-[1fr_220px]">
          <main className="space-y-6 p-5">
            <section>
              <h2 className="text-base-content/70 text-sm font-semibold">
                Description
              </h2>
              {task.description ? (
                <p className="text-base-content/75 mt-2 text-sm leading-6 whitespace-pre-wrap">
                  {task.description}
                </p>
              ) : (
                <p className="text-base-content/45 mt-2 text-sm">
                  No description yet.
                </p>
              )}
            </section>
            <section>
              <h2 className="text-base-content/70 text-sm font-semibold">
                Workflow
              </h2>
              <div className="mt-3 grid gap-3 sm:grid-cols-2">
                <label className="form-control">
                  <span className="label-text text-base-content/50 mb-1 text-xs">
                    Status
                  </span>
                  <select
                    className="select select-bordered select-sm"
                    value={task.status}
                    onChange={(event) =>
                      void onUpdate(task.id, { status: event.target.value })
                    }>
                    {STATUSES.map((status) => (
                      <option key={status.id} value={status.id}>
                        {status.label}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="form-control">
                  <span className="label-text text-base-content/50 mb-1 text-xs">
                    Priority
                  </span>
                  <select
                    className="select select-bordered select-sm"
                    value={task.priority}
                    onChange={(event) =>
                      void onUpdate(task.id, { priority: event.target.value })
                    }>
                    {PRIORITIES.map((priority) => (
                      <option key={priority.id} value={priority.id}>
                        {priority.label}
                      </option>
                    ))}
                  </select>
                </label>
              </div>
            </section>
            <section>
              <div className="flex items-center gap-2">
                <PiChatCircleText className="text-base-content/50 size-4" />
                <h2 className="text-base-content/70 text-sm font-semibold">
                  Comments
                </h2>
              </div>
              <div className="mt-3 space-y-3">
                {loadingComments ? (
                  <p className="text-base-content/45 text-sm">
                    Loading comments…
                  </p>
                ) : null}
                {!loadingComments && !comments.length ? (
                  <p className="text-base-content/45 text-sm">
                    No comments yet. Start the decision record here.
                  </p>
                ) : null}
                {comments.map((comment) => {
                  const author = memberById(members, comment.author_id);
                  return (
                    <div
                      key={comment.id}
                      className="rounded-box bg-base-200/70 flex gap-3 p-3">
                      <Avatar member={author} size="size-7" />
                      <div className="min-w-0">
                        <div className="flex flex-wrap items-center gap-2 text-xs">
                          <span className="font-semibold">
                            {author?.name ?? 'Unknown'}
                          </span>
                          <span className="text-base-content/40">
                            {formatDateTime(comment.created_at)}
                          </span>
                        </div>
                        <p className="mt-1 text-sm leading-6 whitespace-pre-wrap">
                          {comment.body}
                        </p>
                      </div>
                    </div>
                  );
                })}
              </div>
              <form onSubmit={submitComment} className="mt-4 space-y-3">
                <textarea
                  className="textarea textarea-bordered min-h-20 w-full"
                  value={body}
                  onChange={(event) => setBody(event.target.value)}
                  placeholder="Write a comment, decision or status update"
                />
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <select
                    className="select select-bordered select-sm w-44"
                    value={authorId}
                    onChange={(event) => setAuthorId(event.target.value)}>
                    <option value="">Comment anonymously</option>
                    {members.map((member) => (
                      <option key={member.id} value={member.id}>
                        {member.name}
                      </option>
                    ))}
                  </select>
                  <button
                    className="btn btn-sm btn-primary"
                    disabled={!body.trim()}>
                    Comment
                  </button>
                </div>
                {commentError ? (
                  <p className="text-error text-sm">{commentError}</p>
                ) : null}
              </form>
            </section>
          </main>

          <aside className="border-base-300 bg-base-200/45 border-t p-5 lg:border-t-0 lg:border-l">
            <h2 className="text-base-content/70 text-sm font-semibold">
              Details
            </h2>
            <dl className="mt-4 space-y-4 text-sm">
              <div>
                <dt className="text-base-content/45 text-xs">Assignee</dt>
                <dd className="mt-1 flex items-center gap-2">
                  <Avatar member={assignee} size="size-6" />
                  {assignee?.name ?? 'Unassigned'}
                </dd>
              </div>
              <div>
                <dt className="text-base-content/45 text-xs">Reporter</dt>
                <dd className="mt-1 flex items-center gap-2">
                  <Avatar member={reporter} size="size-6" />
                  {reporter?.name ?? 'Unknown'}
                </dd>
              </div>
              <div>
                <dt className="text-base-content/45 text-xs">Project</dt>
                <dd className="mt-1 font-medium">
                  {project?.name ?? 'Unknown'}
                </dd>
              </div>
              <div>
                <dt className="text-base-content/45 text-xs">Sprint</dt>
                <dd className="mt-1">{sprint?.name ?? 'No sprint'}</dd>
              </div>
              <div>
                <dt className="text-base-content/45 text-xs">Type</dt>
                <dd className="mt-1 capitalize">{task.kind}</dd>
              </div>
              <div>
                <dt className="text-base-content/45 text-xs">Estimate</dt>
                <dd className="mt-1 tabular-nums">{task.estimate} points</dd>
              </div>
              <div>
                <dt className="text-base-content/45 text-xs">Dates</dt>
                <dd className="mt-1 flex items-center gap-1">
                  <PiCalendarBlank /> {formatDate(task.start_date)} →{' '}
                  {formatDate(task.due_date)}
                </dd>
              </div>
              <div>
                <dt className="text-base-content/45 text-xs">Created</dt>
                <dd className="mt-1">{formatDateTime(task.created_at)}</dd>
              </div>
              <div>
                <dt className="text-base-content/45 text-xs">Updated</dt>
                <dd className="mt-1">{formatDateTime(task.updated_at)}</dd>
              </div>
              <div>
                <dt className="text-base-content/45 text-xs">Labels</dt>
                <dd className="mt-2 flex flex-wrap gap-1">
                  {taskLabels.length ? (
                    taskLabels.map((label) => (
                      <span
                        key={label.id}
                        className="rounded-full px-2 py-1 text-[10px] font-medium text-white"
                        style={{ backgroundColor: label.color }}>
                        {label.name}
                      </span>
                    ))
                  ) : (
                    <span className="text-base-content/45">None</span>
                  )}
                </dd>
              </div>
            </dl>
          </aside>
        </div>
      </aside>
    </div>
  );
}
