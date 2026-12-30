'use client';

import { ChangeEvent, FormEvent, useEffect, useState } from 'react';
import {
  PiArrowsDownUp,
  PiCalendarBlank,
  PiChatCircleText,
  PiCopy,
  PiDownloadSimple,
  PiEye,
  PiLink,
  PiPaperclip,
  PiPencilSimple,
  PiRepeat,
  PiThumbsUp,
  PiTrash,
  PiX,
} from 'react-icons/pi';

import {
  API_URL,
  api,
  attachLink,
  duplicateTask,
  listChecklists,
  post,
  remove,
  unvoteTask,
  voteTask,
} from '@/lib/api';
import { renderMarkdown } from '@/lib/markdown';
import type {
  Attachment,
  Checklist,
  Comment,
  DependencyGraph,
  Label,
  Member,
  Project,
  Sprint,
  Task,
  UpdateTaskInput,
  User,
  WatcherState,
} from '@/lib/types';
import {
  formatDate,
  formatDateTime,
  isOverdue,
  memberById,
  PRIORITIES,
  STATUSES,
} from '@/lib/workflow';

import ChecklistSection from './ChecklistSection';
import { Avatar, PriorityBadge, StatusBadge } from './ui';

export default function TaskDrawer({
  task,
  tasks,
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
  tasks: Task[];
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
  const [dependencies, setDependencies] = useState<DependencyGraph | null>(null);
  const [dependencyError, setDependencyError] = useState<string | null>(null);
  const [blockerPicker, setBlockerPicker] = useState('');
  const [watchers, setWatchers] = useState<WatcherState | null>(null);
  const [editingComment, setEditingComment] = useState<string | null>(null);
  const [editBody, setEditBody] = useState('');
  const [checklists, setChecklists] = useState<Checklist[]>([]);
  const [checklistError, setChecklistError] = useState<string | null>(null);
  const [linkUrl, setLinkUrl] = useState('');
  const [linkLabel, setLinkLabel] = useState('');
  const [linkError, setLinkError] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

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
      api<DependencyGraph>(`/api/tasks/${task.id}/dependencies`)
        .then((graph) => {
          if (!cancelled) setDependencies(graph);
        })
        .catch(() => undefined);
      api<WatcherState>(`/api/tasks/${task.id}/watchers`)
        .then((state) => {
          if (!cancelled) setWatchers(state);
        })
        .catch(() => undefined);
      listChecklists(task.id)
        .then((items) => {
          if (!cancelled) setChecklists(items);
        })
        .catch(() => undefined);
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

  async function addBlocker() {
    if (!blockerPicker || !canWrite) return;
    try {
      await post(`/api/tasks/${task.id}/dependencies`, { blocker_id: blockerPicker });
      setDependencies(await api<DependencyGraph>(`/api/tasks/${task.id}/dependencies`));
      setBlockerPicker('');
      setDependencyError(null);
      await onChanged();
    } catch (cause) {
      setDependencyError(
        cause instanceof Error ? cause.message : 'Unable to add dependency'
      );
    }
  }

  async function removeBlocker(blockerId: string) {
    if (!canWrite) return;
    await remove(`/api/tasks/${task.id}/dependencies/${blockerId}`);
    setDependencies(await api<DependencyGraph>(`/api/tasks/${task.id}/dependencies`));
    await onChanged();
  }

  async function toggleWatch() {
    if (!currentUser.member_id) return;
    const state: WatcherState | undefined = watchers ?? undefined;
    if (state?.watching) {
      await remove(`/api/tasks/${task.id}/watchers/${currentUser.member_id}`);
    } else {
      await post(`/api/tasks/${task.id}/watchers`, { member_id: currentUser.member_id });
    }
    setWatchers(await api<WatcherState>(`/api/tasks/${task.id}/watchers`));
  }

  async function saveEditedComment(commentId: string) {
    if (!editBody.trim()) return;
    try {
      const updated = await api<Comment>(`/api/comments/${commentId}`, {
        method: 'PATCH',
        body: JSON.stringify({ body: editBody }),
      });
      setComments((items) =>
        items.map((item) => (item.id === commentId ? updated : item))
      );
      setEditingComment(null);
      setCommentError(null);
    } catch (cause) {
      setCommentError(
        cause instanceof Error ? cause.message : 'Unable to edit comment'
      );
    }
  }

  const memberVoted =
    currentUser.member_id !== null &&
    task.voter_ids.includes(currentUser.member_id);

  async function toggleVote() {
    if (!currentUser.member_id) return;
    setActionError(null);
    try {
      if (memberVoted) {
        await unvoteTask(task.id, currentUser.member_id);
      } else {
        await voteTask(task.id, currentUser.member_id);
      }
      await onChanged();
    } catch (cause) {
      setActionError(cause instanceof Error ? cause.message : 'Unable to vote');
    }
  }

  async function duplicate() {
    setActionError(null);
    try {
      await duplicateTask(task.id);
      await onChanged();
      onClose();
    } catch (cause) {
      setActionError(
        cause instanceof Error ? cause.message : 'Unable to duplicate task'
      );
    }
  }

  async function submitLink(event: FormEvent) {
    event.preventDefault();
    if (!linkUrl.trim() || !canWrite) return;
    setLinkError(null);
    try {
      await attachLink(task.id, linkUrl.trim(), linkLabel.trim() || undefined);
      setLinkUrl('');
      setLinkLabel('');
      const refreshed = await api<Attachment[]>(
        `/api/tasks/${task.id}/attachments`
      );
      setAttachments(refreshed);
      await onChanged();
    } catch (cause) {
      setLinkError(
        cause instanceof Error ? cause.message : 'Unable to attach link'
      );
    }
  }

  const COVER_COLORS = [
    { id: 'red', value: '#ef4444' },
    { id: 'orange', value: '#f97316' },
    { id: 'amber', value: '#f59e0b' },
    { id: 'green', value: '#22c55e' },
    { id: 'teal', value: '#14b8a6' },
    { id: 'blue', value: '#3b82f6' },
    { id: 'purple', value: '#a855f7' },
    { id: 'pink', value: '#ec4899' },
  ];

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
                {task.recurrence && task.recurrence !== 'none' ? (
                  <span className="badge badge-outline badge-sm gap-1">
                    <PiRepeat /> {task.recurrence}
                  </span>
                ) : null}
              </div>
              <h1 className="mt-2 text-2xl leading-tight font-semibold">
                {task.title}
              </h1>
            </div>
            <div className="flex shrink-0 gap-1">
              {currentUser.member_id ? (
                <button
                  className={`btn btn-sm btn-circle btn-ghost ${watchers?.watching ? 'text-primary' : ''}`}
                  aria-label={watchers?.watching ? 'Stop watching' : 'Watch task'}
                  title={watchers?.watching ? 'Stop watching' : 'Watch task'}
                  onClick={() => void toggleWatch()}>
                  <PiEye />
                </button>
              ) : null}
              {currentUser.member_id ? (
                <button
                  className={`btn btn-sm btn-circle btn-ghost ${memberVoted ? 'text-primary' : ''}`}
                  aria-label={memberVoted ? 'Remove vote' : 'Vote for task'}
                  title={`${task.vote_count} vote${task.vote_count === 1 ? '' : 's'}`}
                  onClick={() => void toggleVote()}>
                  <PiThumbsUp />
                </button>
              ) : null}
              {canWrite ? (
                <>
                  <button
                    className="btn btn-sm btn-circle btn-ghost"
                    aria-label="Duplicate task"
                    title="Duplicate task"
                    onClick={() => void duplicate()}>
                    <PiCopy />
                  </button>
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
              <div className="flex items-center gap-2">
                <PiArrowsDownUp className="text-base-content/50 size-4" />
                <h2 className="text-base-content/70 text-sm font-semibold">
                  Dependencies
                </h2>
              </div>
              <div className="mt-3 space-y-2">
                {(dependencies?.blockers?.length ?? 0) ? (
                  <div>
                    <p className="text-base-content/45 mb-1 text-xs font-medium uppercase">
                      Blocked by
                    </p>
                    {(dependencies?.blockers ?? []).map((blocker) => (
                      <div
                        key={blocker.id}
                        className="rounded-box bg-base-200/70 mb-1 flex items-center justify-between gap-2 px-3 py-2">
                        <div className="flex min-w-0 items-center gap-2">
                          <StatusBadge status={blocker.status} />
                          <span className="truncate text-sm">{blocker.title}</span>
                        </div>
                        {canWrite ? (
                          <button
                            className="btn btn-xs btn-circle btn-ghost text-error"
                            aria-label={`Remove blocker ${blocker.title}`}
                            onClick={() => void removeBlocker(blocker.id)}>
                            <PiX />
                          </button>
                        ) : null}
                      </div>
                    ))}
                  </div>
                ) : null}
                {(dependencies?.blocking?.length ?? 0) ? (
                  <div>
                    <p className="text-base-content/45 mb-1 text-xs font-medium uppercase">
                      Blocking
                    </p>
                    {(dependencies?.blocking ?? []).map((blocked) => (
                      <div
                        key={blocked.id}
                        className="rounded-box bg-base-200/70 mb-1 flex items-center gap-2 px-3 py-2">
                        <StatusBadge status={blocked.status} />
                        <span className="truncate text-sm">{blocked.title}</span>
                      </div>
                    ))}
                  </div>
                ) : null}
                {!(dependencies?.blockers?.length ?? 0) && !(dependencies?.blocking?.length ?? 0) ? (
                  <p className="text-base-content/45 text-sm">No dependencies.</p>
                ) : null}
                {canWrite ? (
                  <div className="flex gap-2">
                    <select
                      className="select select-bordered select-sm flex-1"
                      value={blockerPicker}
                      aria-label="Add blocking task"
                      onChange={(event) => setBlockerPicker(event.target.value)}>
                      <option value="">Add a blocking task…</option>
                      {tasks
                        .filter(
                          (candidate) =>
                            candidate.id !== task.id &&
                            !(dependencies?.blockers ?? []).some(
                              (blocker) => blocker.id === candidate.id
                            )
                        )
                        .map((candidate) => (
                          <option key={candidate.id} value={candidate.id}>
                            {candidate.title}
                          </option>
                        ))}
                    </select>
                    <button
                      className="btn btn-sm btn-outline"
                      disabled={!blockerPicker}
                      onClick={() => void addBlocker()}>
                      Add
                    </button>
                  </div>
                ) : null}
                {dependencyError ? (
                  <p className="text-error text-sm">{dependencyError}</p>
                ) : null}
              </div>
            </section>
            <ChecklistSection
              taskId={task.id}
              checklists={checklists}
              canWrite={canWrite}
              onChanged={async () => {
                setChecklists(await listChecklists(task.id));
                await onChanged();
              }}
              onError={setChecklistError}
            />
            {checklistError ? (
              <p className="text-error text-sm">{checklistError}</p>
            ) : null}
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
                  if (attachment.external_url) {
                    const canDeleteLink =
                      canWrite &&
                      (currentUser.role === 'admin' ||
                        (currentUser.member_id !== null &&
                          attachment.uploaded_by === currentUser.member_id) ||
                        attachment.uploaded_by === null);
                    return (
                      <div
                        key={attachment.id}
                        className="rounded-box bg-base-200/70 flex items-center justify-between gap-3 p-3">
                        <PiLink className="text-base-content/50 size-4 shrink-0" />
                        <div className="min-w-0 flex-1">
                          <a
                            href={attachment.external_url}
                            target="_blank"
                            rel="noreferrer"
                            className="link truncate text-sm font-medium">
                            {attachment.filename}
                          </a>
                          <p className="text-base-content/45 truncate text-xs">
                            {attachment.external_url}
                          </p>
                        </div>
                        {canDeleteLink ? (
                          <button
                            className="btn btn-sm btn-circle btn-ghost text-error"
                            aria-label={`Delete ${attachment.filename}`}
                            onClick={() => void deleteAttachment(attachment)}>
                            <PiTrash />
                          </button>
                        ) : null}
                      </div>
                    );
                  }
                  const canDelete =
                    canWrite &&
                    (currentUser.role === 'admin' ||
                      (currentUser.member_id !== null &&
                        attachment.uploaded_by === currentUser.member_id));
                  return (
                    <div
                      key={attachment.id}
                      className="rounded-box bg-base-200/70 flex items-center justify-between gap-3 p-3">
                      {attachment.content_type.startsWith('image/') ? (
                        <a
                          href={`${API_URL}/api/attachments/${attachment.id}/download`}
                          target="_blank"
                          rel="noreferrer"
                          className="shrink-0">
                          <img
                            src={`${API_URL}/api/attachments/${attachment.id}/download`}
                            alt={attachment.filename}
                            className="size-12 rounded-box object-cover"
                            loading="lazy"
                          />
                        </a>
                      ) : null}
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
                {canWrite ? (
                  <form className="mt-2 flex flex-wrap gap-2" onSubmit={(event) => void submitLink(event)}>
                    <input
                      className="input input-xs input-bordered flex-1 min-w-40"
                      placeholder="https://…"
                      aria-label="Link URL"
                      value={linkUrl}
                      onChange={(event) => setLinkUrl(event.target.value)}
                    />
                    <input
                      className="input input-xs input-bordered w-32"
                      placeholder="Label (optional)"
                      aria-label="Link label"
                      value={linkLabel}
                      onChange={(event) => setLinkLabel(event.target.value)}
                    />
                    <button type="submit" className="btn btn-xs btn-outline" disabled={!linkUrl.trim()}>
                      <PiLink /> Attach link
                    </button>
                  </form>
                ) : null}
                {linkError ? (
                  <p className="text-error text-sm">{linkError}</p>
                ) : null}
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
                  const canEdit =
                    canWrite &&
                    comment.author_id !== null &&
                    (currentUser.role === 'admin' ||
                      comment.author_id === currentUser.member_id);
                  return (
                    <div
                      key={comment.id}
                      className="rounded-box bg-base-200/70 flex gap-3 p-3">
                      <Avatar member={author} size="size-7" />
                      <div className="min-w-0 flex-1">
                        <div className="flex flex-wrap items-center gap-2 text-xs">
                          <span className="font-semibold">
                            {author?.name ?? 'Unknown'}
                          </span>
                          <span className="text-base-content/40">
                            {formatDateTime(comment.created_at)}
                          </span>
                          {comment.updated_at ? (
                            <span className="text-base-content/35">(edited)</span>
                          ) : null}
                          {canEdit && editingComment !== comment.id ? (
                            <button
                              className="btn btn-xs btn-ghost"
                              aria-label="Edit comment"
                              onClick={() => {
                                setEditingComment(comment.id);
                                setEditBody(comment.body);
                              }}>
                              Edit
                            </button>
                          ) : null}
                        </div>
                        {editingComment === comment.id ? (
                          <div className="mt-2 space-y-2">
                            <textarea
                              className="textarea textarea-bordered min-h-16 w-full"
                              value={editBody}
                              onChange={(event) => setEditBody(event.target.value)}
                            />
                            <div className="flex gap-2">
                              <button
                                className="btn btn-xs btn-primary"
                                onClick={() => void saveEditedComment(comment.id)}>
                                Save
                              </button>
                              <button
                                className="btn btn-xs btn-ghost"
                                onClick={() => setEditingComment(null)}>
                                Cancel
                              </button>
                            </div>
                          </div>
                        ) : (
                          <div className="mt-1">{renderMarkdown(comment.body, members)}</div>
                        )}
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
                  placeholder="Write a comment — markdown supported, @mention people to notify them"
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
              {task.recurrence && task.recurrence !== 'none' ? (
                <div>
                  <dt className="text-base-content/45 text-xs">Recurrence</dt>
                  <dd className="mt-1 flex items-center gap-1 capitalize">
                    <PiRepeat /> {task.recurrence}
                  </dd>
                </div>
              ) : null}
              <div>
                <dt className="text-base-content/45 text-xs">Watchers</dt>
                <dd className="mt-1">
                  {(watchers?.watchers?.length ?? 0)
                    ? (watchers?.watchers ?? [])
                        .map((id) => memberById(members, id)?.name ?? 'Unknown')
                        .join(', ')
                    : 'None'}
                </dd>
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
              <div>
                <dt className="text-base-content/45 text-xs">Cover</dt>
                <dd className="mt-2 flex flex-wrap gap-1">
                  {COVER_COLORS.map((cover) => (
                    <button
                      key={cover.id}
                      type="button"
                      className={`size-5 rounded ${task.cover_color === cover.value ? 'ring-2 ring-offset-1 ring-base-content/60' : ''}`}
                      style={{ backgroundColor: cover.value }}
                      aria-label={`${cover.id} cover`}
                      disabled={!canWrite}
                      onClick={() =>
                        void onUpdate(task.id, {
                          cover_color:
                            task.cover_color === cover.value ? null : cover.value,
                        })
                      }
                    />
                  ))}
                </dd>
              </div>
              {actionError ? (
                <p className="text-error text-xs">{actionError}</p>
              ) : null}
            </dl>
          </aside>
        </div>
      </aside>
    </div>
  );
}
