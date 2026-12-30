'use client';

import { FormEvent, useState } from 'react';

import type {
  CreateMemberInput,
  CreateMilestoneInput,
  CreateProjectInput,
  CreateSprintInput,
  CreateTaskInput,
  Label,
  Member,
  Milestone,
  Project,
  Sprint,
  Task,
  WorkflowRules,
} from '@/lib/types';
import { KINDS, PRIORITIES, STATUSES } from '@/lib/workflow';

import { Field, Modal } from './ui';

const PROJECT_STATUSES = [
  'planned',
  'active',
  'on_hold',
  'completed',
  'archived',
];
const SPRINT_STATUSES = ['planned', 'active', 'completed'];
const COLORS = [
  '#111827',
  '#2563eb',
  '#7c3aed',
  '#0891b2',
  '#16a34a',
  '#ea580c',
  '#dc2626',
];

function nullable(value: string): string | null {
  return value.trim() ? value : null;
}

function errorMessage(cause: unknown): string {
  return cause instanceof Error ? cause.message : 'Save failed';
}

export function TaskFormModal({
  task,
  tasks = [],
  defaultProjectId,
  projects,
  sprints,
  members,
  labels,
  onSubmit,
  onClose,
}: {
  task?: Task;
  tasks?: Task[];
  defaultProjectId?: string;
  projects: Project[];
  sprints: Sprint[];
  members: Member[];
  labels: Label[];
  onSubmit: (input: CreateTaskInput) => Promise<void>;
  onClose: () => void;
}) {
  const fallbackProject = defaultProjectId || projects[0]?.id || '';
  const [form, setForm] = useState<CreateTaskInput>({
    project_id: task?.project_id ?? fallbackProject,
    title: task?.title ?? '',
    description: task?.description ?? '',
    status: task?.status ?? 'backlog',
    priority: task?.priority ?? 'medium',
    kind: task?.kind ?? 'task',
    sprint_id: task?.sprint_id ?? null,
    parent_id: task?.parent_id ?? null,
    assignee_id: task?.assignee_id ?? null,
    reporter_id: task?.reporter_id ?? null,
    estimate: task?.estimate ?? 1,
    start_date: task?.start_date ?? null,
    due_date: task?.due_date ?? null,
    labels: task?.labels ?? [],
    recurrence: task?.recurrence ?? 'none',
  });
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const projectSprints = sprints.filter(
    (sprint) => sprint.project_id === form.project_id
  );

  async function submit(event: FormEvent) {
    event.preventDefault();
    setSaving(true);
    setError(null);
    try {
      await onSubmit(form);
      onClose();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setSaving(false);
    }
  }

  return (
    <Modal
      title={task ? 'Edit work item' : 'New work item'}
      onClose={onClose}
      wide>
      <form onSubmit={submit} className="grid gap-4">
        <div className="grid gap-4 md:grid-cols-[1fr_180px]">
          <Field label="Title">
            <input
              className="input input-bordered w-full"
              value={form.title}
              onChange={(event) =>
                setForm({ ...form, title: event.target.value })
              }
              placeholder="What needs to be done?"
              required
              autoFocus
            />
          </Field>
          <Field label="Project">
            <select
              className="select select-bordered w-full"
              value={form.project_id}
              onChange={(event) =>
                setForm({
                  ...form,
                  project_id: event.target.value,
                  sprint_id: null,
                })
              }
              required>
              {projects.map((project) => (
                <option key={project.id} value={project.id}>
                  {project.key} — {project.name}
                </option>
              ))}
            </select>
          </Field>
        </div>
        <Field label="Description">
          <textarea
            className="textarea textarea-bordered min-h-24 w-full"
            value={form.description}
            onChange={(event) =>
              setForm({ ...form, description: event.target.value })
            }
            placeholder="Context, acceptance criteria, links and implementation notes"
          />
        </Field>
        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
          <Field label="Status">
            <select
              className="select select-bordered w-full"
              value={form.status}
              onChange={(event) =>
                setForm({ ...form, status: event.target.value })
              }>
              {STATUSES.map((status) => (
                <option key={status.id} value={status.id}>
                  {status.label}
                </option>
              ))}
            </select>
          </Field>
          <Field label="Priority">
            <select
              className="select select-bordered w-full"
              value={form.priority}
              onChange={(event) =>
                setForm({ ...form, priority: event.target.value })
              }>
              {PRIORITIES.map((priority) => (
                <option key={priority.id} value={priority.id}>
                  {priority.label}
                </option>
              ))}
            </select>
          </Field>
          <Field label="Type">
            <select
              className="select select-bordered w-full"
              value={form.kind}
              onChange={(event) =>
                setForm({ ...form, kind: event.target.value })
              }>
              {KINDS.map((kind) => (
                <option key={kind} value={kind}>
                  {kind}
                </option>
              ))}
            </select>
          </Field>
          <Field label="Estimate">
            <input
              className="input input-bordered w-full"
              type="number"
              min="0"
              step="0.5"
              value={form.estimate}
              onChange={(event) =>
                setForm({ ...form, estimate: Number(event.target.value) || 0 })
              }
            />
          </Field>
        </div>
        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
          <Field label="Assignee">
            <select
              className="select select-bordered w-full"
              value={form.assignee_id ?? ''}
              onChange={(event) =>
                setForm({ ...form, assignee_id: nullable(event.target.value) })
              }>
              <option value="">Unassigned</option>
              {members.map((member) => (
                <option key={member.id} value={member.id}>
                  {member.name}
                </option>
              ))}
            </select>
          </Field>
          <Field label="Sprint">
            <select
              className="select select-bordered w-full"
              value={form.sprint_id ?? ''}
              onChange={(event) =>
                setForm({ ...form, sprint_id: nullable(event.target.value) })
              }>
              <option value="">No sprint</option>
              {projectSprints.map((sprint) => (
                <option key={sprint.id} value={sprint.id}>
                  {sprint.name}
                </option>
              ))}
            </select>
          </Field>
          <Field label="Epic">
            <select
              className="select select-bordered w-full"
              value={form.parent_id ?? ''}
              onChange={(event) =>
                setForm({ ...form, parent_id: event.target.value || null })
              }>
              <option value="">No epic</option>
              {tasks
                .filter(
                  (candidate) =>
                    candidate.kind === 'epic' &&
                    candidate.project_id === form.project_id &&
                    candidate.id !== task?.id
                )
                .map((candidate) => (
                  <option key={candidate.id} value={candidate.id}>
                    {candidate.title}
                  </option>
                ))}
            </select>
          </Field>
          <Field label="Start date">
            <input
              className="input input-bordered w-full"
              type="date"
              value={form.start_date ?? ''}
              onChange={(event) =>
                setForm({ ...form, start_date: nullable(event.target.value) })
              }
            />
          </Field>
          <Field label="Due date">
            <input
              className="input input-bordered w-full"
              type="date"
              value={form.due_date ?? ''}
              onChange={(event) =>
                setForm({ ...form, due_date: nullable(event.target.value) })
              }
            />
          </Field>
        </div>
        <div>
          <span className="label-text text-base-content/65 mb-2 block text-xs font-medium">
            Labels
          </span>
          <div className="flex flex-wrap gap-2">
            {labels.map((label) => {
              const checked = form.labels.includes(label.id);
              return (
                <button
                  key={label.id}
                  type="button"
                  className={`btn btn-sm rounded-full ${checked ? 'btn-primary' : 'btn-outline'}`}
                  onClick={() =>
                    setForm({
                      ...form,
                      labels: checked
                        ? form.labels.filter((id) => id !== label.id)
                        : [...form.labels, label.id],
                    })
                  }>
                  {label.name}
                </button>
              );
            })}
          </div>
        </div>
        {error ? (
          <div className="alert alert-error text-sm">{error}</div>
        ) : null}
        <div className="flex justify-end gap-2">
          <button type="button" className="btn btn-ghost" onClick={onClose}>
            Cancel
          </button>
          <button
            type="submit"
            className="btn btn-primary"
            disabled={saving || !projects.length}>
            {saving ? 'Saving…' : task ? 'Save changes' : 'Create work item'}
          </button>
        </div>
      </form>
    </Modal>
  );
}

export function ProjectFormModal({
  project,
  members,
  onSubmit,
  onClose,
}: {
  project?: Project;
  members: Member[];
  onSubmit: (
    input: CreateProjectInput & { workflow_rules?: WorkflowRules }
  ) => Promise<void>;
  onClose: () => void;
}) {
  const [form, setForm] = useState<CreateProjectInput>({
    key: project?.key ?? '',
    name: project?.name ?? '',
    description: project?.description ?? '',
    status: project?.status ?? 'active',
    lead_id: project?.lead_id ?? null,
    color: project?.color ?? COLORS[1],
    start_date: project?.start_date ?? null,
    due_date: project?.due_date ?? null,
  });
  const [rules, setRules] = useState({
    require_assignee_to_start:
      project?.workflow_rules?.require_assignee_to_start ?? false,
    block_release_with_open_blockers:
      project?.workflow_rules?.block_release_with_open_blockers ??
      project?.workflow_rules?.block_done_with_open_blockers ??
      false,
  });
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setSaving(true);
    try {
      await onSubmit({
        ...form,
        key: form.key.toUpperCase(),
        ...(project ? { workflow_rules: rules } : {}),
      });
      onClose();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setSaving(false);
    }
  }

  return (
    <Modal title={project ? 'Edit project' : 'New project'} onClose={onClose}>
      <form onSubmit={submit} className="grid gap-4">
        <div className="grid gap-4 sm:grid-cols-[130px_1fr]">
          <Field label="Key">
            <input
              className="input input-bordered w-full uppercase"
              maxLength={8}
              value={form.key}
              onChange={(event) =>
                setForm({ ...form, key: event.target.value.toUpperCase() })
              }
              required
            />
          </Field>
          <Field label="Name">
            <input
              className="input input-bordered w-full"
              value={form.name}
              onChange={(event) =>
                setForm({ ...form, name: event.target.value })
              }
              required
              autoFocus
            />
          </Field>
        </div>
        <Field label="Description">
          <textarea
            className="textarea textarea-bordered min-h-20 w-full"
            value={form.description}
            onChange={(event) =>
              setForm({ ...form, description: event.target.value })
            }
          />
        </Field>
        <div className="grid gap-4 sm:grid-cols-2">
          <Field label="Status">
            <select
              className="select select-bordered w-full"
              value={form.status}
              onChange={(event) =>
                setForm({ ...form, status: event.target.value })
              }>
              {PROJECT_STATUSES.map((status) => (
                <option key={status} value={status}>
                  {status.replaceAll('_', ' ')}
                </option>
              ))}
            </select>
          </Field>
          <Field label="Lead">
            <select
              className="select select-bordered w-full"
              value={form.lead_id ?? ''}
              onChange={(event) =>
                setForm({ ...form, lead_id: nullable(event.target.value) })
              }>
              <option value="">No lead</option>
              {members.map((member) => (
                <option key={member.id} value={member.id}>
                  {member.name}
                </option>
              ))}
            </select>
          </Field>
          <Field label="Start date">
            <input
              className="input input-bordered w-full"
              type="date"
              value={form.start_date ?? ''}
              onChange={(event) =>
                setForm({ ...form, start_date: nullable(event.target.value) })
              }
            />
          </Field>
          <Field label="Due date">
            <input
              className="input input-bordered w-full"
              type="date"
              value={form.due_date ?? ''}
              onChange={(event) =>
                setForm({ ...form, due_date: nullable(event.target.value) })
              }
            />
          </Field>
        </div>
        <div>
          <span className="label-text text-base-content/65 mb-2 block text-xs font-medium">
            Color
          </span>
          <div className="flex gap-2">
            {COLORS.map((color) => (
              <button
                key={color}
                type="button"
                aria-label={`Use ${color}`}
                className={`size-8 rounded-full border-2 ${form.color === color ? 'border-base-content' : 'border-transparent'}`}
                style={{ backgroundColor: color }}
                onClick={() => setForm({ ...form, color })}
              />
            ))}
          </div>
        </div>
        {project ? (
          <fieldset>
            <span className="label-text text-base-content/65 mb-2 block text-xs font-medium">
              Workflow rules
            </span>
            <label className="flex cursor-pointer items-center gap-2 py-1 text-sm">
              <input
                type="checkbox"
                className="checkbox checkbox-sm"
                checked={rules.require_assignee_to_start}
                onChange={(event) =>
                  setRules({
                    ...rules,
                    require_assignee_to_start: event.target.checked,
                  })
                }
              />
              Require an assignee before work can start
            </label>
            <label className="flex cursor-pointer items-center gap-2 py-1 text-sm">
              <input
                type="checkbox"
                className="checkbox checkbox-sm"
                checked={rules.block_release_with_open_blockers}
                onChange={(event) =>
                  setRules({
                    ...rules,
                    block_release_with_open_blockers: event.target.checked,
                  })
                }
              />
              Block release while open blockers remain
            </label>
          </fieldset>
        ) : null}
        {error ? (
          <div className="alert alert-error text-sm">{error}</div>
        ) : null}
        <div className="flex justify-end gap-2">
          <button type="button" className="btn btn-ghost" onClick={onClose}>
            Cancel
          </button>
          <button type="submit" className="btn btn-primary" disabled={saving}>
            {saving ? 'Saving…' : project ? 'Save project' : 'Create project'}
          </button>
        </div>
      </form>
    </Modal>
  );
}

export function MemberFormModal({
  onSubmit,
  onClose,
}: {
  onSubmit: (input: CreateMemberInput) => Promise<void>;
  onClose: () => void;
}) {
  const [form, setForm] = useState<CreateMemberInput>({
    name: '',
    email: '',
    role: '',
    avatar_color: COLORS[1],
    weekly_capacity: 32,
  });
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setSaving(true);
    try {
      await onSubmit(form);
      onClose();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setSaving(false);
    }
  }

  return (
    <Modal title="Add team member" onClose={onClose}>
      <form onSubmit={submit} className="grid gap-4">
        <Field label="Name">
          <input
            className="input input-bordered w-full"
            value={form.name}
            onChange={(event) => setForm({ ...form, name: event.target.value })}
            required
            autoFocus
          />
        </Field>
        <div className="grid gap-4 sm:grid-cols-2">
          <Field label="Email">
            <input
              className="input input-bordered w-full"
              type="email"
              value={form.email}
              onChange={(event) =>
                setForm({ ...form, email: event.target.value })
              }
            />
          </Field>
          <Field label="Role">
            <input
              className="input input-bordered w-full"
              value={form.role}
              onChange={(event) =>
                setForm({ ...form, role: event.target.value })
              }
              placeholder="Engineer, designer, PM…"
            />
          </Field>
        </div>
        <Field label="Weekly capacity (points)">
          <input
            className="input input-bordered w-full"
            type="number"
            min="0"
            step="1"
            value={form.weekly_capacity}
            onChange={(event) =>
              setForm({
                ...form,
                weekly_capacity: Number(event.target.value) || 0,
              })
            }
          />
        </Field>
        <div className="flex gap-2">
          {COLORS.map((color) => (
            <button
              key={color}
              type="button"
              aria-label={`Use ${color}`}
              className={`size-8 rounded-full border-2 ${form.avatar_color === color ? 'border-base-content' : 'border-transparent'}`}
              style={{ backgroundColor: color }}
              onClick={() => setForm({ ...form, avatar_color: color })}
            />
          ))}
        </div>
        {error ? (
          <div className="alert alert-error text-sm">{error}</div>
        ) : null}
        <div className="flex justify-end gap-2">
          <button type="button" className="btn btn-ghost" onClick={onClose}>
            Cancel
          </button>
          <button className="btn btn-primary" disabled={saving}>
            {saving ? 'Adding…' : 'Add member'}
          </button>
        </div>
      </form>
    </Modal>
  );
}

export function SprintFormModal({
  sprint,
  projects,
  defaultProjectId,
  onSubmit,
  onClose,
}: {
  sprint?: Sprint;
  projects: Project[];
  defaultProjectId?: string;
  onSubmit: (input: CreateSprintInput) => Promise<void>;
  onClose: () => void;
}) {
  const [form, setForm] = useState<CreateSprintInput>({
    project_id: sprint?.project_id ?? defaultProjectId ?? projects[0]?.id ?? '',
    name: sprint?.name ?? '',
    goal: sprint?.goal ?? '',
    status: sprint?.status ?? 'planned',
    start_date: sprint?.start_date ?? null,
    end_date: sprint?.end_date ?? null,
  });
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setSaving(true);
    try {
      await onSubmit(form);
      onClose();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setSaving(false);
    }
  }

  return (
    <Modal title={sprint ? 'Edit sprint' : 'New sprint'} onClose={onClose}>
      <form onSubmit={submit} className="grid gap-4">
        <Field label="Project">
          <select
            className="select select-bordered w-full"
            value={form.project_id}
            onChange={(event) =>
              setForm({ ...form, project_id: event.target.value })
            }>
            {projects.map((project) => (
              <option key={project.id} value={project.id}>
                {project.key} — {project.name}
              </option>
            ))}
          </select>
        </Field>
        <Field label="Name">
          <input
            className="input input-bordered w-full"
            value={form.name}
            onChange={(event) => setForm({ ...form, name: event.target.value })}
            required
            autoFocus
          />
        </Field>
        <Field label="Goal">
          <textarea
            className="textarea textarea-bordered min-h-20 w-full"
            value={form.goal}
            onChange={(event) => setForm({ ...form, goal: event.target.value })}
          />
        </Field>
        <div className="grid gap-4 sm:grid-cols-3">
          <Field label="Status">
            <select
              className="select select-bordered w-full"
              value={form.status}
              onChange={(event) =>
                setForm({ ...form, status: event.target.value })
              }>
              {SPRINT_STATUSES.map((status) => (
                <option key={status} value={status}>
                  {status}
                </option>
              ))}
            </select>
          </Field>
          <Field label="Start">
            <input
              className="input input-bordered w-full"
              type="date"
              value={form.start_date ?? ''}
              onChange={(event) =>
                setForm({ ...form, start_date: nullable(event.target.value) })
              }
            />
          </Field>
          <Field label="End">
            <input
              className="input input-bordered w-full"
              type="date"
              value={form.end_date ?? ''}
              onChange={(event) =>
                setForm({ ...form, end_date: nullable(event.target.value) })
              }
            />
          </Field>
        </div>
        {error ? (
          <div className="alert alert-error text-sm">{error}</div>
        ) : null}
        <div className="flex justify-end gap-2">
          <button type="button" className="btn btn-ghost" onClick={onClose}>
            Cancel
          </button>
          <button
            className="btn btn-primary"
            disabled={saving || !projects.length}>
            {saving ? 'Saving…' : sprint ? 'Save sprint' : 'Create sprint'}
          </button>
        </div>
      </form>
    </Modal>
  );
}


export function MilestoneFormModal({
  milestone,
  projects,
  defaultProjectId,
  onSubmit,
  onClose,
}: {
  milestone?: Milestone;
  projects: Project[];
  defaultProjectId?: string;
  onSubmit: (input: CreateMilestoneInput) => Promise<void>;
  onClose: () => void;
}) {
  const [form, setForm] = useState<CreateMilestoneInput>({
    project_id: milestone?.project_id ?? defaultProjectId ?? projects[0]?.id ?? '',
    name: milestone?.name ?? '',
    date: milestone?.date ?? '',
    color: milestone?.color ?? '#f59e0b',
  });
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setSaving(true);
    setError(null);
    try {
      await onSubmit(form);
      onClose();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setSaving(false);
    }
  }

  return (
    <Modal
      title={milestone ? 'Edit milestone' : 'New milestone'}
      onClose={onClose}>
      <form onSubmit={submit} className="grid gap-4">
        <Field label="Project">
          <select
            className="select select-bordered w-full"
            value={form.project_id}
            onChange={(event) => setForm({ ...form, project_id: event.target.value })}>
            {projects.map((project) => (
              <option key={project.id} value={project.id}>
                {project.name}
              </option>
            ))}
          </select>
        </Field>
        <Field label="Name">
          <input
            className="input input-bordered w-full"
            value={form.name}
            onChange={(event) => setForm({ ...form, name: event.target.value })}
            placeholder="Beta release"
            required
            autoFocus
          />
        </Field>
        <div className="grid gap-4 sm:grid-cols-2">
          <Field label="Date">
            <input
              type="date"
              className="input input-bordered w-full"
              value={form.date}
              onChange={(event) => setForm({ ...form, date: event.target.value })}
              required
            />
          </Field>
          <Field label="Color">
            <input
              type="color"
              className="input input-bordered h-10 w-full p-1"
              value={form.color}
              onChange={(event) => setForm({ ...form, color: event.target.value })}
            />
          </Field>
        </div>
        {error ? <p className="text-error text-sm">{error}</p> : null}
        <div className="flex justify-end gap-2 pt-2">
          <button type="button" className="btn btn-ghost" onClick={onClose}>
            Cancel
          </button>
          <button
            type="submit"
            className="btn btn-primary"
            disabled={saving || !projects.length}>
            {saving ? 'Saving…' : milestone ? 'Save milestone' : 'Create milestone'}
          </button>
        </div>
      </form>
    </Modal>
  );
}
