'use client';

import { useEffect, useState } from 'react';
import { PiDownload } from 'react-icons/pi';

import { API_URL, api } from '@/lib/api';
import type { Project, ProjectHealth } from '@/lib/types';

import { Modal } from './ui';

export default function HealthModal({
  project,
  onClose,
}: {
  project: Project;
  onClose: () => void;
}) {
  const [health, setHealth] = useState<ProjectHealth | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    api<ProjectHealth>(`/api/projects/${project.id}/health`)
      .then((result) => {
        if (!cancelled) {
          setHealth(result);
        }
      })
      .catch((cause: Error) => {
        if (!cancelled) {
          setError(cause.message);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [project.id]);

  const maxTrend = Math.max(
    1,
    ...(health?.points_trend.map((point) => point.completed_points) ?? [1])
  );

  return (
    <Modal title={`${project.name} health`} onClose={onClose}>
      {!health && !error && (
        <span className="loading loading-spinner loading-md" />
      )}
      {error && <div className="alert alert-error text-sm">{error}</div>}
      {health && (
        <div className="space-y-4" data-testid="health-report">
          <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
            <div className="rounded-box bg-base-200 p-3 text-center">
              <p className="text-2xl font-bold">{health.task_count}</p>
              <p className="text-xs opacity-60">work items</p>
            </div>
            <div className="rounded-box bg-base-200 p-3 text-center">
              <p className="text-2xl font-bold">
                {Math.round(health.progress * 100)}%
              </p>
              <p className="text-xs opacity-60">complete</p>
            </div>
            <div className="rounded-box bg-base-200 p-3 text-center">
              <p
                className={`text-2xl font-bold ${health.overdue_count > 0 ? 'text-error' : ''}`}
              >
                {health.overdue_count}
              </p>
              <p className="text-xs opacity-60">overdue</p>
            </div>
            <div className="rounded-box bg-base-200 p-3 text-center">
              <p className="text-2xl font-bold">{health.open_points}</p>
              <p className="text-xs opacity-60">open points</p>
            </div>
          </div>
          <div>
            <h3 className="mb-2 text-sm font-semibold">
              Weekly completed points
            </h3>
            {health.points_trend.length === 0 ? (
              <p className="text-sm opacity-60">
                No completions recorded yet.
              </p>
            ) : (
              <div className="flex h-28 items-end gap-1">
                {health.points_trend.map((point) => (
                  <div
                    key={point.week}
                    className="flex flex-1 flex-col items-center gap-1"
                    title={`${point.week}: ${point.completed_points} pts`}
                  >
                    <div
                      className="w-full rounded-t bg-primary/70"
                      style={{
                        height: `${Math.max(4, (point.completed_points / maxTrend) * 100)}%`,
                      }}
                    />
                    <span className="text-[10px] opacity-50">
                      {point.week.slice(5)}
                    </span>
                  </div>
                ))}
              </div>
            )}
          </div>
          <div className="flex items-center justify-between text-xs opacity-60">
            <span>
              Generated {new Date(health.generated_at).toLocaleString()}
            </span>
            <a
              className="btn btn-ghost btn-sm"
              href={`${API_URL}/api/projects/${project.id}/health.csv`}
              download
            >
              <PiDownload /> Export CSV
            </a>
          </div>
        </div>
      )}
    </Modal>
  );
}
