'use client';

import { useMemo, useState } from 'react';

import type { Activity, Member, Project, Task } from '@/lib/types';
import { formatDateTime, memberById } from '@/lib/workflow';

import { Avatar, EmptyState, PageHeader } from './ui';

export default function ActivityView({
  activity,
  members,
  projects,
  tasks,
  onOpenTask,
}: {
  activity: Activity[];
  members: Member[];
  projects: Project[];
  tasks: Task[];
  onOpenTask: (task: Task) => void;
}) {
  const [projectFilter, setProjectFilter] = useState('all');
  const filtered = useMemo(
    () =>
      activity.filter(
        (item) => projectFilter === 'all' || item.project_id === projectFilter
      ),
    [activity, projectFilter]
  );

  return (
    <div>
      <PageHeader
        eyebrow="History"
        title="Activity and audit trail"
        description="Every meaningful workspace mutation is recorded locally with actor, subject and timestamp."
        actions={
          <select
            className="select select-bordered"
            value={projectFilter}
            onChange={(event) => setProjectFilter(event.target.value)}>
            <option value="all">All projects</option>
            {projects.map((project) => (
              <option key={project.id} value={project.id}>
                {project.key} — {project.name}
              </option>
            ))}
          </select>
        }
      />
      {!filtered.length ? (
        <EmptyState
          title="No activity"
          body="Workspace changes will appear here as people create and update work."
        />
      ) : (
        <div className="rounded-box border-base-300 bg-base-100 mx-auto max-w-4xl border p-5">
          <div className="space-y-0">
            {filtered.map((item, index) => {
              const actor = memberById(members, item.actor_id);
              const project = projects.find(
                (entry) => entry.id === item.project_id
              );
              const task = tasks.find((entry) => entry.id === item.task_id);
              return (
                <div
                  key={item.id}
                  className="relative flex gap-4 pb-6 last:pb-0">
                  {index !== filtered.length - 1 ? (
                    <div className="bg-base-300 absolute top-8 left-[15px] h-full w-px" />
                  ) : null}
                  <Avatar member={actor} size="size-8" />
                  <div className="min-w-0 flex-1 pt-0.5">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="badge badge-ghost badge-sm">
                        {item.action}
                      </span>
                      {project ? (
                        <span className="text-base-content/45 text-xs font-semibold">
                          {project.key}
                        </span>
                      ) : null}
                      <time className="text-base-content/40 text-xs">
                        {formatDateTime(item.created_at)}
                      </time>
                    </div>
                    <p className="mt-1 text-sm leading-6">{item.message}</p>
                    {task ? (
                      <button
                        className="btn btn-xs btn-ghost mt-1"
                        onClick={() => onOpenTask(task)}>
                        Open related work item
                      </button>
                    ) : null}
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
}
