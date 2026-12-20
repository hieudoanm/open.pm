'use client';

import { useEffect, useMemo, useRef, useState } from 'react';
import { PiArrowRight, PiMagnifyingGlass } from 'react-icons/pi';

import type { Project, Task } from '@/lib/types';

interface Command {
  id: string;
  label: string;
  hint?: string;
  run: () => void;
}

export default function CommandPalette({
  open,
  onClose,
  tasks,
  projects,
  commands,
  onOpenTask,
}: {
  open: boolean;
  onClose: () => void;
  tasks: Task[];
  projects: Project[];
  commands: Command[];
  onOpenTask: (taskId: string) => void;
}) {
  const [query, setQuery] = useState('');
  const [cursor, setCursor] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  const [wasOpen, setWasOpen] = useState(false);
  if (open !== wasOpen) {
    // Reset transient search state when the palette opens or closes; deriving
    // this during render avoids a cascading effect-driven re-render.
    setWasOpen(open);
    setQuery('');
    setCursor(0);
  }

  useEffect(() => {
    if (!open) return;
    const frame = window.requestAnimationFrame(() => inputRef.current?.focus());
    return () => window.cancelAnimationFrame(frame);
  }, [open]);

  const projectById = useMemo(
    () => new Map(projects.map((project) => [project.id, project])),
    [projects]
  );

  const results = useMemo(() => {
    const needle = query.trim().toLowerCase();
    const commandMatches = commands
      .filter((command) => !needle || command.label.toLowerCase().includes(needle))
      .map((command) => ({ ...command, kind: 'command' as const }));
    const taskMatches = (
      needle
        ? tasks.filter(
            (task) =>
              task.title.toLowerCase().includes(needle) ||
              task.id.toLowerCase().startsWith(needle)
          )
        : []
    )
      .slice(0, 8)
      .map((task) => ({
        id: `task-${task.id}`,
        label: task.title,
        hint: `${projectById.get(task.project_id)?.key ?? ''} · ${task.status.replace('_', ' ')}`,
        kind: 'task' as const,
        run: () => onOpenTask(task.id),
      }));
    return [...commandMatches, ...taskMatches];
  }, [query, commands, tasks, projectById, onOpenTask]);

  if (!open) return null;

  function choose(index: number) {
    const item = results[index];
    if (!item) return;
    onClose();
    item.run();
  }

  return (
    <div className="fixed inset-0 z-50 bg-black/40 backdrop-blur-sm" role="dialog" aria-modal="true">
      <button className="absolute inset-0 cursor-default" aria-label="Close command palette" onClick={onClose} />
      <div className="relative mx-auto mt-24 w-full max-w-xl px-4">
        <div className="rounded-box border-base-300 bg-base-100 overflow-hidden border shadow-2xl">
          <div className="border-base-300 flex items-center gap-3 border-b px-4">
            <PiMagnifyingGlass className="text-base-content/40 size-4" />
            <input
              ref={inputRef}
              className="h-12 w-full bg-transparent text-sm outline-none"
              placeholder="Search tasks or run a command…"
              value={query}
              onChange={(event) => {
                setQuery(event.target.value);
                setCursor(0);
              }}
              onKeyDown={(event) => {
                if (event.key === 'Escape') onClose();
                if (event.key === 'ArrowDown') {
                  event.preventDefault();
                  setCursor((value) => Math.min(value + 1, results.length - 1));
                }
                if (event.key === 'ArrowUp') {
                  event.preventDefault();
                  setCursor((value) => Math.max(value - 1, 0));
                }
                if (event.key === 'Enter') {
                  event.preventDefault();
                  choose(cursor);
                }
              }}
            />
            <kbd className="kbd kbd-sm">esc</kbd>
          </div>
          <div className="max-h-80 overflow-y-auto py-1">
            {!results.length ? (
              <p className="text-base-content/45 px-4 py-6 text-sm">No matches.</p>
            ) : null}
            {results.map((item, index) => (
              <button
                key={item.id}
                className={`flex w-full items-center justify-between gap-3 px-4 py-2.5 text-left text-sm ${
                  index === cursor ? 'bg-base-200' : ''
                }`}
                onMouseEnter={() => setCursor(index)}
                onClick={() => choose(index)}>
                <span className="min-w-0 truncate">{item.label}</span>
                <span className="text-base-content/40 flex shrink-0 items-center gap-2 text-xs">
                  {item.hint}
                  {index === cursor ? <PiArrowRight /> : null}
                </span>
              </button>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}

export function useGlobalShortcuts(handlers: {
  palette: () => void;
  createTask: () => void;
  switchView: (index: number) => void;
  enabled?: boolean;
}) {
  const { palette, createTask, switchView, enabled = true } = handlers;
  useEffect(() => {
    if (!enabled) return;
    function onKey(event: KeyboardEvent) {
      const target = event.target as HTMLElement | null;
      const typing =
        target && ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName);
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'k') {
        event.preventDefault();
        palette();
        return;
      }
      if (typing || event.metaKey || event.ctrlKey || event.altKey) return;
      if (event.key === 'c') {
        event.preventDefault();
        createTask();
        return;
      }
      const digit = Number.parseInt(event.key, 10);
      if (digit >= 1 && digit <= 8) {
        event.preventDefault();
        switchView(digit - 1);
      }
    }
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [palette, createTask, switchView, enabled]);
}
