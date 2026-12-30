'use client';

import { FormEvent, useEffect, useState } from 'react';
import { PiX } from 'react-icons/pi';

import { instantiateTemplate, listTemplates } from '@/lib/api';
import type { ProjectTemplate } from '@/lib/types';

export default function TemplatePicker({
  onClose,
  onCreated,
}: {
  onClose: () => void;
  onCreated: () => Promise<void>;
}) {
  const [templates, setTemplates] = useState<ProjectTemplate[]>([]);
  const [selected, setSelected] = useState<ProjectTemplate | null>(null);
  const [key, setKey] = useState('');
  const [name, setName] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);

  useEffect(() => {
    let cancelled = false;
    const frame = window.requestAnimationFrame(() => {
      listTemplates()
        .then((items) => {
          if (!cancelled) setTemplates(items);
        })
        .catch((cause) => {
          if (!cancelled)
            setError(cause instanceof Error ? cause.message : 'Unable to load templates');
        });
    });
    return () => {
      cancelled = true;
      window.cancelAnimationFrame(frame);
    };
  }, []);

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!selected || !key.trim() || !name.trim()) return;
    setCreating(true);
    setError(null);
    try {
      await instantiateTemplate(selected.id, key.trim().toUpperCase(), name.trim());
      await onCreated();
      onClose();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Unable to create project');
      setCreating(false);
    }
  }

  return (
    <div className="fixed inset-0 z-40 bg-black/35 backdrop-blur-sm" role="dialog" aria-modal="true">
      <button className="absolute inset-0 cursor-default" aria-label="Close templates" onClick={onClose} />
      <div className="bg-base-100 rounded-box absolute top-1/2 left-1/2 w-full max-w-lg -translate-x-1/2 -translate-y-1/2 p-5 shadow-2xl">
        <div className="flex items-center justify-between">
          <h2 className="text-lg font-semibold">New project from template</h2>
          <button className="btn btn-sm btn-circle btn-ghost" aria-label="Close" onClick={onClose}>
            <PiX />
          </button>
        </div>
        <div className="mt-4 grid gap-2 sm:grid-cols-2">
          {templates.map((template) => (
            <button
              key={template.id}
              type="button"
              className={`rounded-box border p-3 text-left transition ${
                selected?.id === template.id
                  ? 'border-primary ring-primary/40 ring-2'
                  : 'border-base-300 hover:border-base-content/30'
              }`}
              onClick={() => {
                setSelected(template);
                if (!name) setName(template.name);
                if (!key) setKey(template.key);
              }}>
              <div className="flex items-center gap-2">
                <span className="size-3 rounded-full" style={{ backgroundColor: template.color }} />
                <span className="text-sm font-semibold">{template.name}</span>
              </div>
              <p className="text-base-content/55 mt-1 line-clamp-2 text-xs">{template.description}</p>
              <p className="text-base-content/40 mt-1 text-xs">
                {template.starter_tasks.length} starter cards
              </p>
            </button>
          ))}
        </div>
        {selected ? (
          <form className="mt-4 space-y-3" onSubmit={(event) => void submit(event)}>
            <div className="flex gap-2">
              <input
                className="input input-sm input-bordered w-24 uppercase"
                placeholder="KEY"
                aria-label="Project key"
                maxLength={8}
                value={key}
                onChange={(event) => setKey(event.target.value)}
              />
              <input
                className="input input-sm input-bordered flex-1"
                placeholder="Project name"
                aria-label="Project name"
                value={name}
                onChange={(event) => setName(event.target.value)}
              />
            </div>
            <button
              type="submit"
              className="btn btn-sm btn-primary w-full"
              disabled={creating || !key.trim() || !name.trim()}>
              {creating ? <span className="loading loading-spinner loading-xs" /> : null}
              Create project
            </button>
          </form>
        ) : null}
        {error ? <p className="text-error mt-2 text-sm">{error}</p> : null}
      </div>
    </div>
  );
}
