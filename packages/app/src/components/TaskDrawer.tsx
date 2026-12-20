'use client';

import { ChangeEvent, FormEvent, useEffect, useState } from 'react';
import {
  PiCalendarBlank,
  PiChatCircleText,
  PiDownloadSimple,
  PiPaperclip,
  PiPencilSimple,
  PiTrash,
  PiX,
} from 'react-icons/pi';

import { API_URL, api, post, remove } from '@/lib/api';
import type {
  Attachment,
  Comment,
  Label,
  Member,
  Project,
  Sprint,
  Task,
  UpdateTaskInput,
  User,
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
  currentUser,
  canWrite,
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
  currentUser: User;
  canWrite: boolean;
}) {
  const [comments, setComments] = useState<Comment[]>([]);
  const [loadingComments, setLoadingComments] = useState(true);
  const [commentError, setCommentError] = useState<string | null>(null);
  const [body, setBody] = useState('');
  const [authorId, setAuthorId] = useState(
    currentUser.member_id ?? members[0]?.id ?? ''
  );
  const [attachments, setAttachments] = useState<Attachment[]>([]);
  const [loadingAttachments, setLoadingAttachments] = useState(true);
  const [attachmentError, setAttachmentError] = useState<string | null>(null);
  const [uploading, setUploading] = useState(false);

  useEffect(() => {
    let cancelled = false;
    const frame = window.requestAnimationFrame(() => {
      setLoadingComments(true);
      setLoadingAttachments(true);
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
      api<Attachment[]>(`/api/tasks/${task.id}/attachments`)
        .then((items) => {
          if (!cancelled) setAttachments(items);
        })
        .catch((cause) => {
          if (!cancelled)
            setAttachmentError(
              cause instanceof Error
                ? cause.message
                : 'Unable to load attachments'
            );
        })
        .finally(() => {
          if (!cancelled) setLoadingAttachments(false);
        });
    });
    return () => {
      cancelled = true;
      window.cancelAnimationFrame(frame);
    };
  }, [task.id]);

  async function submitComment(event: FormEvent) {
    event.preventDefault();
    if (!canWrite || !body.trim()) return;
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

  async function uploadAttachment(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    event.target.value = '';
    if (!file || !canWrite) return;
    setUploading(true);
    setAttachmentError(null);
    try {
      const form = new FormData();
      form.append('file', file);
      const attachment = await api<Attachment>(
        `/api/tasks/${task.id}/attachments`,
        { method: 'POST', body: form }
      );
      setAttachments((items) => [...items, attachment]);
      await onChanged();
    } catch (cause) {
      setAttachmentError(
        cause instanceof Error ? cause.message : 'Unable to upload attachment'
      );
    } finally {
      setUploading(false);
    }
  }

  async function deleteAttachment(attachment: Attachment) {
    if (!canWrite) return;
    try {
      await remove(`/api/attachments/${attachment.id}`);
      setAttachments((items) =>
        items.filter((item) => item.id !== attachment.id)
      );
      await onChanged();
    } catch (cause) {
      setAttachmentError(
        cause instanceof Error ? cause.message : 'Unable to delete attachment'
      );
    }
  }

  function formatBytes(bytes: number): string {
    if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MiB`;
    if (bytes >= 1024) return `${Math.ceil(bytes / 1024)} KiB`;
    return `${bytes} B`;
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
              {canWrite ? (
                <>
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
                </>
              ) : null}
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
                    disabled={!canWrite}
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
                    disabled={!canWrite}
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
              <div className="flex items-center justify-between gap-3">
                <div className="flex items-center gap-2">
                  <PiPaperclip className="text-base-content/50 size-4" />
                  <h2 className="text-base-content/70 text-sm font-semibold">
                    Attachments
                  </h2>
                </div>
                {canWrite ? (
                  <label className="btn btn-sm btn-outline">
                    {uploading ? (
                      <span className="loading loading-spinner loading-xs" />
                    ) : (
                      <PiPaperclip />
                    )}
                    Upload
                    <input
                      type="file"
                      className="hidden"
                      disabled={uploading}
                      onChange={(event) => void uploadAttachment(event)}
                    />
                  </label>
                ) : null}
              </div>
              <div className="mt-3 space-y-2">
                {loadingAttachments ? (
                  <p className="text-base-content/45 text-sm">Loading attachments…</p>
                ) : null}
                {!loadingAttachments && !attachments.length ? (
                  <p className="text-base-content/45 text-sm">No files attached.</p>
                ) : null}
                {attachments.map((attachment) => {
                  const canDelete =
                    canWrite &&
                    (currentUser.role === 'admin' ||
                      (currentUser.member_id !== null &&
                        attachment.uploaded_by === currentUser.member_id));
                  return (
                    <div
                      key={attachment.id}
                      className="rounded-box bg-base-200/70 flex items-center justify-between gap-3 p-3">
                      <div className="min-w-0">
                        <p className="truncate text-sm font-medium">
                          {attachment.filename}
                        </p>
                        <p className="text-base-content/45 text-xs">
                          {formatBytes(attachment.size_bytes)} ·{' '}
                          {formatDateTime(attachment.created_at)}
                        </p>
                      </div>
                      <div className="flex shrink-0 gap-1">
                        <a
                          className="btn btn-sm btn-circle btn-ghost"
                          href={`${API_URL}/api/attachments/${attachment.id}/download`}
                          aria-label={`Download ${attachment.filename}`}>
                          <PiDownloadSimple />
                        </a>
                        {canDelete ? (
                          <button
                            className="btn btn-sm btn-circle btn-ghost text-error"
                            aria-label={`Delete ${attachment.filename}`}
                            onClick={() => void deleteAttachment(attachment)}>
                            <PiTrash />
                          </button>
                        ) : null}
                      </div>
                    </div>
                  );
                })}
                {attachmentError ? (
                  <p className="text-error text-sm">{attachmentError}</p>
                ) : null}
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
              {canWrite ? (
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
              ) : null}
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
