'use client';

import { FormEvent, useState } from 'react';
import { PiPlus, PiTrash } from 'react-icons/pi';

import {
  addChecklistItem,
  createChecklist,
  deleteChecklist,
  deleteChecklistItem,
  updateChecklistItem,
} from '@/lib/api';
import type { Checklist } from '@/lib/types';

function ChecklistProgress({ checklist }: { checklist: Checklist }) {
  const done = checklist.items.filter((item) => item.done).length;
  const total = checklist.items.length;
  const percent = total === 0 ? 0 : Math.round((done / total) * 100);
  return (
    <div className="flex items-center gap-2">
      <progress
        className="progress progress-primary h-2 w-full"
        value={done}
        max={total || 1}
      />
      <span className="text-xs text-base-content/60 w-10 text-right">{percent}%</span>
    </div>
  );
}

export default function ChecklistSection({
  taskId,
  checklists,
  canWrite,
  onChanged,
  onError,
}: {
  taskId: string;
  checklists: Checklist[];
  canWrite: boolean;
  onChanged: () => Promise<void>;
  onError: (message: string | null) => void;
}) {
  const [newChecklistTitle, setNewChecklistTitle] = useState('');
  const [newItemByChecklist, setNewItemByChecklist] = useState<Record<string, string>>({});

  const run = (action: () => Promise<unknown>) => {
    onError(null);
    action()
      .then(() => onChanged())
      .catch((cause) =>
        onError(cause instanceof Error ? cause.message : 'Checklist operation failed'),
      );
  };

  const submitChecklist = (event: FormEvent) => {
    event.preventDefault();
    const title = newChecklistTitle.trim();
    if (!title) return;
    setNewChecklistTitle('');
    run(() => createChecklist(taskId, title));
  };

  const submitItem = (event: FormEvent, checklistId: string) => {
    event.preventDefault();
    const title = (newItemByChecklist[checklistId] ?? '').trim();
    if (!title) return;
    setNewItemByChecklist((current) => ({ ...current, [checklistId]: '' }));
    run(() => addChecklistItem(checklistId, title));
  };

  return (
    <section className="space-y-3" data-testid="checklist-section">
      <div className="flex items-center justify-between">
        <h3 className="font-semibold text-sm">Checklists</h3>
      </div>
      {checklists.map((checklist) => (
        <div key={checklist.id} className="rounded-box border border-base-300 p-3 space-y-2">
          <div className="flex items-center justify-between gap-2">
            <span className="font-medium text-sm">{checklist.title}</span>
            {canWrite && (
              <button
                type="button"
                className="btn btn-ghost btn-xs"
                aria-label={`Delete checklist ${checklist.title}`}
                onClick={() => run(() => deleteChecklist(checklist.id))}
              >
                <PiTrash className="size-3.5" />
              </button>
            )}
          </div>
          <ChecklistProgress checklist={checklist} />
          <ul className="space-y-1">
            {checklist.items.map((item) => (
              <li key={item.id} className="flex items-center gap-2 group">
                <input
                  type="checkbox"
                  className="checkbox checkbox-sm"
                  checked={item.done}
                  disabled={!canWrite}
                  aria-label={item.title}
                  onChange={(event) =>
                    run(() => updateChecklistItem(item.id, { done: event.target.checked }))
                  }
                />
                <span
                  className={`text-sm flex-1 ${item.done ? 'line-through text-base-content/50' : ''}`}
                >
                  {item.title}
                </span>
                {canWrite && (
                  <button
                    type="button"
                    className="btn btn-ghost btn-xs opacity-0 group-hover:opacity-100"
                    aria-label={`Delete item ${item.title}`}
                    onClick={() => run(() => deleteChecklistItem(item.id))}
                  >
                    <PiTrash className="size-3" />
                  </button>
                )}
              </li>
            ))}
          </ul>
          {canWrite && (
            <form
              className="flex gap-2"
              onSubmit={(event) => submitItem(event, checklist.id)}
            >
              <input
                className="input input-xs input-bordered flex-1"
                placeholder="Add an item"
                value={newItemByChecklist[checklist.id] ?? ''}
                onChange={(event) =>
                  setNewItemByChecklist((current) => ({
                    ...current,
                    [checklist.id]: event.target.value,
                  }))
                }
              />
              <button type="submit" className="btn btn-xs" aria-label="Add checklist item">
                <PiPlus className="size-3.5" />
              </button>
            </form>
          )}
        </div>
      ))}
      {canWrite && (
        <form className="flex gap-2" onSubmit={submitChecklist}>
          <input
            className="input input-sm input-bordered flex-1"
            placeholder="New checklist"
            value={newChecklistTitle}
            onChange={(event) => setNewChecklistTitle(event.target.value)}
          />
          <button type="submit" className="btn btn-sm btn-outline">
            Add checklist
          </button>
        </form>
      )}
    </section>
  );
}
