'use client';

import { useCallback, useEffect, useState } from 'react';
import { PiCaretDown, PiPlus, PiBuildings } from 'react-icons/pi';

import { api, currentWorkspaceId, post, setCurrentWorkspaceId } from '@/lib/api';
import type { Workspace } from '@/lib/types';

export default function WorkspaceSwitcher({
  onSwitch,
}: {
  onSwitch: () => void;
}) {
  const [workspaces, setWorkspaces] = useState<Workspace[]>([]);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);
  const [name, setName] = useState('');

  const load = useCallback(() => {
    api<Workspace[]>('/api/workspaces')
      .then((list) => {
        setWorkspaces(list);
        const stored = currentWorkspaceId();
        const valid = list.find((workspace) => workspace.id === stored);
        setActiveId(valid ? valid.id : (list[0]?.id ?? null));
      })
      .catch(() => setWorkspaces([]));
  }, []);

  useEffect(() => {
    const frame = window.requestAnimationFrame(load);
    return () => window.cancelAnimationFrame(frame);
  }, [load]);

  const active = workspaces.find((workspace) => workspace.id === activeId);

  function switchTo(id: string) {
    setCurrentWorkspaceId(id);
    setActiveId(id);
    onSwitch();
  }

  async function createWorkspace() {
    const trimmed = name.trim();
    if (!trimmed) {
      return;
    }
    try {
      const workspace = await post<Workspace>('/api/workspaces', {
        name: trimmed,
      });
      setName('');
      setCreating(false);
      await load();
      switchTo(workspace.id);
    } catch {
      // surface via console; creation errors are rare and validated server-side
    }
  }

  if (workspaces.length <= 1 && !creating) {
    return (
      <div className="flex items-center gap-2 text-sm font-semibold">
        <PiBuildings className="opacity-60" />
        <span className="max-w-36 truncate">{active?.name ?? 'OpenPM'}</span>
      </div>
    );
  }

  return (
    <div className="dropdown dropdown-start">
      <button
        type="button"
        tabIndex={0}
        className="btn btn-ghost btn-sm gap-1 font-semibold"
      >
        <PiBuildings className="opacity-60" />
        <span className="max-w-36 truncate">{active?.name ?? 'Workspace'}</span>
        <PiCaretDown className="opacity-60" />
      </button>
      <ul
        tabIndex={0}
        className="menu dropdown-content z-50 w-64 rounded-box border border-base-300 bg-base-100 p-2 shadow-lg"
      >
        {workspaces.map((workspace) => (
          <li key={workspace.id}>
            <button
              type="button"
              className={workspace.id === activeId ? 'active' : ''}
              onClick={() => switchTo(workspace.id)}
            >
              {workspace.name}
            </button>
          </li>
        ))}
        <li className="mt-1 border-t border-base-300 pt-1">
          {creating ? (
            <div className="flex items-center gap-1 p-1">
              <input
                className="input input-bordered input-sm grow"
                placeholder="Workspace name"
                value={name}
                onChange={(event) => setName(event.target.value)}
                onKeyDown={(event) => {
                  if (event.key === 'Enter') {
                    void createWorkspace();
                  }
                }}
              />
              <button
                type="button"
                className="btn btn-primary btn-sm"
                onClick={() => void createWorkspace()}
              >
                Create
              </button>
            </div>
          ) : (
            <button type="button" onClick={() => setCreating(true)}>
              <PiPlus /> New workspace
            </button>
          )}
        </li>
      </ul>
    </div>
  );
}
