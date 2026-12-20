'use client';

import { FormEvent, useEffect, useState } from 'react';
import { PiLightning, PiTrash } from 'react-icons/pi';

import {
  automationLog,
  createAutomationRule,
  deleteAutomationRule,
  listAutomationRules,
  updateAutomationRule,
} from '@/lib/api';
import type { AutomationLogEntry, AutomationRule } from '@/lib/types';

const TRIGGERS = [
  { id: 'status_change', label: 'When a card moves to status…' },
  { id: 'task_created', label: 'When a card is created' },
  { id: 'due_approaching', label: 'When due date approaches (daily)' },
  { id: 'schedule', label: 'Every day (recurring card)' },
];

const ACTIONS = [
  { id: 'move_status', label: 'Move the card to status…' },
  { id: 'set_assignee', label: 'Assign the card' },
  { id: 'add_label', label: 'Apply a label' },
  { id: 'create_task', label: 'Create a card' },
];

const STATUSES = ['backlog', 'todo', 'in_progress', 'in_review', 'done'];

export default function AutomationPanel({
  projectId,
  canWrite,
}: {
  projectId: string;
  canWrite: boolean;
}) {
  const [rules, setRules] = useState<AutomationRule[]>([]);
  const [log, setLog] = useState<AutomationLogEntry[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [name, setName] = useState('');
  const [triggerType, setTriggerType] = useState('status_change');
  const [triggerStatus, setTriggerStatus] = useState('done');
  const [actionType, setActionType] = useState('set_status');
  const [actionStatus, setActionStatus] = useState('done');
  const [actionLabel, setActionLabel] = useState('');
  const [actionTitle, setActionTitle] = useState('');

  useEffect(() => {
    let cancelled = false;
    const frame = window.requestAnimationFrame(() => {
      listAutomationRules(projectId)
        .then((items) => {
          if (!cancelled) setRules(items);
        })
        .catch((cause) => {
          if (!cancelled)
            setError(cause instanceof Error ? cause.message : 'Unable to load rules');
        });
      automationLog(projectId)
        .then((items) => {
          if (!cancelled) setLog(items);
        })
        .catch(() => undefined);
    });
    return () => {
      cancelled = true;
      window.cancelAnimationFrame(frame);
    };
  }, [projectId]);

  async function refresh() {
    setRules(await listAutomationRules(projectId));
    setLog(await automationLog(projectId));
  }

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!name.trim()) return;
    setError(null);
    const triggerConfig: Record<string, unknown> =
      triggerType === 'status_change' ? { status: triggerStatus } : {};
    const actionConfig: Record<string, unknown> =
      actionType === 'move_status'
        ? { status: actionStatus }
        : actionType === 'add_label'
          ? { label: actionLabel.trim() }
          : actionType === 'create_task'
            ? { title: actionTitle.trim() }
            : {};
    try {
      await createAutomationRule({
        project_id: projectId,
        name: name.trim(),
        trigger_type: triggerType,
        trigger_config: triggerConfig,
        action_type: actionType,
        action_config: actionConfig,
      });
      setName('');
      setActionLabel('');
      setActionTitle('');
      await refresh();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Unable to create rule');
    }
  }

  async function toggle(rule: AutomationRule) {
    setError(null);
    try {
      await updateAutomationRule(rule.id, { enabled: !rule.enabled });
      await refresh();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Unable to update rule');
    }
  }

  async function removeRule(rule: AutomationRule) {
    setError(null);
    try {
      await deleteAutomationRule(rule.id);
      await refresh();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Unable to delete rule');
    }
  }

  return (
    <div className="space-y-4" data-testid="automation-panel">
      <div className="flex items-center gap-2">
        <PiLightning className="size-4 text-base-content/50" />
        <h3 className="text-sm font-semibold">Automation rules</h3>
      </div>
      {rules.length ? (
        <ul className="space-y-2">
          {rules.map((rule) => (
            <li
              key={rule.id}
              className="rounded-box border border-base-300 flex items-center justify-between gap-3 px-3 py-2">
              <div className="min-w-0">
                <p className="truncate text-sm font-medium">{rule.name}</p>
                <p className="text-base-content/45 text-xs">
                  {rule.trigger_type} → {rule.action_type}
                </p>
              </div>
              <div className="flex shrink-0 items-center gap-2">
                {canWrite ? (
                  <>
                    <input
                      type="checkbox"
                      className="toggle toggle-sm"
                      checked={rule.enabled}
                      aria-label={`Enable ${rule.name}`}
                      onChange={() => void toggle(rule)}
                    />
                    <button
                      type="button"
                      className="btn btn-xs btn-circle btn-ghost text-error"
                      aria-label={`Delete rule ${rule.name}`}
                      onClick={() => void removeRule(rule)}>
                      <PiTrash />
                    </button>
                  </>
                ) : null}
              </div>
            </li>
          ))}
        </ul>
      ) : (
        <p className="text-base-content/45 text-sm">
          No rules yet. Automate status transitions, assignment and recurring cards.
        </p>
      )}
      {canWrite ? (
        <form className="rounded-box border border-base-300 space-y-2 p-3" onSubmit={(event) => void submit(event)}>
          <input
            className="input input-sm input-bordered w-full"
            placeholder="Rule name"
            value={name}
            onChange={(event) => setName(event.target.value)}
          />
          <div className="flex flex-wrap gap-2">
            <select
              className="select select-sm select-bordered flex-1 min-w-40"
              value={triggerType}
              aria-label="Trigger"
              onChange={(event) => setTriggerType(event.target.value)}>
              {TRIGGERS.map((trigger) => (
                <option key={trigger.id} value={trigger.id}>
                  {trigger.label}
                </option>
              ))}
            </select>
            {triggerType === 'status_change' ? (
              <select
                className="select select-sm select-bordered w-32"
                value={triggerStatus}
                aria-label="Trigger status"
                onChange={(event) => setTriggerStatus(event.target.value)}>
                {STATUSES.map((status) => (
                  <option key={status} value={status}>
                    {status}
                  </option>
                ))}
              </select>
            ) : null}
          </div>
          <div className="flex flex-wrap gap-2">
            <select
              className="select select-sm select-bordered flex-1 min-w-40"
              value={actionType}
              aria-label="Action"
              onChange={(event) => setActionType(event.target.value)}>
              {ACTIONS.map((action) => (
                <option key={action.id} value={action.id}>
                  {action.label}
                </option>
              ))}
            </select>
            {actionType === 'move_status' ? (
              <select
                className="select select-sm select-bordered w-32"
                value={actionStatus}
                aria-label="Action status"
                onChange={(event) => setActionStatus(event.target.value)}>
                {STATUSES.map((status) => (
                  <option key={status} value={status}>
                    {status}
                  </option>
                ))}
              </select>
            ) : null}
            {actionType === 'add_label' ? (
              <input
                className="input input-sm input-bordered w-32"
                placeholder="Label name"
                value={actionLabel}
                onChange={(event) => setActionLabel(event.target.value)}
              />
            ) : null}
            {actionType === 'create_task' ? (
              <input
                className="input input-sm input-bordered flex-1 min-w-32"
                placeholder="Card title"
                value={actionTitle}
                onChange={(event) => setActionTitle(event.target.value)}
              />
            ) : null}
          </div>
          <button type="submit" className="btn btn-sm btn-primary" disabled={!name.trim()}>
            Create rule
          </button>
        </form>
      ) : null}
      {error ? <p className="text-error text-sm">{error}</p> : null}
      {log.length ? (
        <details className="text-sm">
          <summary className="text-base-content/60 cursor-pointer text-xs font-medium">
            Recent activity ({log.length})
          </summary>
          <ul className="mt-2 space-y-1">
            {log.slice(0, 10).map((entry) => (
              <li key={entry.id} className="text-base-content/50 text-xs">
                {entry.fired_at.slice(0, 16).replace('T', ' ')} — {entry.detail}
              </li>
            ))}
          </ul>
        </details>
      ) : null}
    </div>
  );
}
