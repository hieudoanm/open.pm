'use client';

import { useEffect, useState } from 'react';
import { PiMagnifyingGlass } from 'react-icons/pi';

import { api } from '@/lib/api';
import type { Project, SearchResult } from '@/lib/types';

export default function SearchView({
  projects,
  onOpenTask,
}: {
  projects: Project[];
  onOpenTask: (taskId: string) => void;
}) {
  const [query, setQuery] = useState('');
  const [projectId, setProjectId] = useState('all');
  const [results, setResults] = useState<SearchResult[]>([]);
  const [searching, setSearching] = useState(false);
  const [searched, setSearched] = useState(false);

  useEffect(() => {
    const handle = window.setTimeout(() => {
      if (query.trim().length < 2) {
        setResults([]);
        setSearched(false);
        return;
      }
      setSearching(true);
      const params = new URLSearchParams({ q: query.trim() });
      if (projectId !== 'all') {
        params.set('project_id', projectId);
      }
      api<SearchResult[]>(`/api/search?${params}`)
        .then((results) => {
          setResults(results);
          setSearched(true);
        })
        .catch(() => setResults([]))
        .finally(() => setSearching(false));
    }, 250);
    return () => window.clearTimeout(handle);
  }, [query, projectId]);

  return (
    <section className="space-y-4" data-testid="search-view">
      <div className="flex flex-wrap items-center gap-2">
        <label className="input input-bordered flex grow items-center gap-2">
          <PiMagnifyingGlass className="opacity-60" />
          <input
            type="search"
            className="grow"
            placeholder="Search tasks, projects and comments…"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
          />
        </label>
        <select
          className="select select-bordered"
          value={projectId}
          onChange={(event) => setProjectId(event.target.value)}
        >
          <option value="all">All projects</option>
          {projects.map((project) => (
            <option key={project.id} value={project.id}>
              {project.name}
            </option>
          ))}
        </select>
      </div>
      {searching && <span className="loading loading-spinner loading-sm" />}
      {!searching && searched && results.length === 0 && (
        <p className="text-sm opacity-60">No results for “{query}”.</p>
      )}
      <ul className="space-y-2">
        {results.map((result) => {
          const project = projects.find((item) => item.id === result.project_id);
          return (
            <li key={`${result.entity_type}-${result.entity_id}`}>
              <button
                type="button"
                className="card card-bordered w-full bg-base-100 text-left shadow-sm transition hover:shadow-md"
                onClick={() =>
                  result.entity_type === 'task' && onOpenTask(result.entity_id)
                }
              >
                <div className="card-body gap-1 p-4">
                  <div className="flex items-center gap-2 text-xs uppercase tracking-wide opacity-60">
                    <span className="badge badge-outline badge-sm">
                      {result.entity_type}
                    </span>
                    {project && <span>{project.name}</span>}
                  </div>
                  <h3 className="font-semibold">{result.title}</h3>
                  {result.snippet && (
                    <p className="line-clamp-2 text-sm opacity-70">
                      {result.snippet.replace(/<[^>]*>/g, '')}
                    </p>
                  )}
                </div>
              </button>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
