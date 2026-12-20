import { useState } from 'react';
import {
  PiArchive,
  PiDotsThreeVertical,
  PiHeartbeat,
  PiPencilSimple,
  PiPlus,
  PiTrash,
} from 'react-icons/pi';

import type { Dashboard, Member, Project } from '@/lib/types';
import { formatDate, memberById, progress } from '@/lib/workflow';

import HealthModal from './HealthModal';
import { Avatar, EmptyState, PageHeader } from './ui';

export default function ProjectsView({
  projects,
  members,
  dashboard,
  onNewProject,
  onEditProject,
  onArchiveProject,
  onDeleteProject,
  canAdmin = true,
}: {
  projects: Project[];
  members: Member[];
  dashboard: Dashboard | null;
  onNewProject: () => void;
  onEditProject: (project: Project) => void;
  onArchiveProject: (project: Project) => Promise<void>;
  onDeleteProject: (project: Project) => Promise<void>;
  canAdmin?: boolean;
}) {
  const [healthProject, setHealthProject] = useState<Project | null>(null);
  return (
    <div>
      <PageHeader
        eyebrow="Projects"
        title="Portfolio and product areas"
        description="Create durable spaces for product lines, teams, initiatives and operational programs."
        actions={
          canAdmin ? (
            <button className="btn btn-primary" onClick={onNewProject}>
              <PiPlus /> New project
            </button>
          ) : null
        }
      />
      {projects.length === 0 ? (
        <EmptyState
          title="No projects yet"
          body="Create the first project to organize work items, sprints and delivery reporting."
          action={
            canAdmin ? (
              <button className="btn btn-primary" onClick={onNewProject}>
                <PiPlus /> Create project
              </button>
            ) : null
          }
        />
      ) : (
        <div className="grid gap-4 lg:grid-cols-2 2xl:grid-cols-3">
          {projects.map((project) => {
            const summary = dashboard?.projects.find(
              (item) => item.project.id === project.id
            );
            const percent = summary ? progress(summary) : 0;
            const lead = memberById(members, project.lead_id);
            return (
              <article key={project.id} className="card bg-base-100">
                <div className="card-body p-5">
                  <div className="flex items-start justify-between gap-3">
                    <div className="min-w-0">
                      <div className="flex items-center gap-2">
                        <span
                          className="size-3 rounded-full"
                          style={{ backgroundColor: project.color }}
                        />
                        <span className="text-base-content/50 text-xs font-bold tracking-wide">
                          {project.key}
                        </span>
                        <span className="badge badge-ghost badge-sm">
                          {project.status.replaceAll('_', ' ')}
                        </span>
                      </div>
                      <h2 className="mt-2 truncate text-xl font-semibold">
                        {project.name}
                      </h2>
                    </div>
                    {canAdmin ? (
                    <div className="dropdown dropdown-end">
                      <button
                        tabIndex={0}
                        className="btn btn-sm btn-circle btn-ghost"
                        aria-label="Project actions">
                        <PiDotsThreeVertical className="size-5" />
                      </button>
                      <ul
                        tabIndex={0}
                        className="dropdown-content menu rounded-box border-base-300 bg-base-100 z-20 w-44 border p-2 shadow-lg">
                        <li>
                          <button onClick={() => setHealthProject(project)}>
                            <PiHeartbeat /> Health report
                          </button>
                        </li>
                        <li>
                          <button onClick={() => onEditProject(project)}>
                            <PiPencilSimple /> Edit
                          </button>
                        </li>
                        <li>
                          <button
                            onClick={() => void onArchiveProject(project)}>
                            <PiArchive />{' '}
                            {project.status === 'archived'
                              ? 'Reactivate'
                              : 'Archive'}
                          </button>
                        </li>
                        <li>
                          <button
                            className="text-error"
                            onClick={() => void onDeleteProject(project)}>
                            <PiTrash /> Delete
                          </button>
                        </li>
                      </ul>
                    </div>
                    ) : null}
                  </div>
                  <p className="text-base-content/60 min-h-10 text-sm leading-5">
                    {project.description || 'No description yet.'}
                  </p>
                  <div className="text-base-content/55 mt-4 flex items-center justify-between text-xs">
                    <span>
                      {summary?.done_count ?? 0}/{summary?.task_count ?? 0} work
                      items done
                    </span>
                    <span>{percent}%</span>
                  </div>
                  <progress
                    className="progress progress-primary mt-2 w-full"
                    value={percent}
                    max="100"
                  />
                  <div className="border-base-200 mt-4 flex items-center justify-between border-t pt-4">
                    <div className="flex items-center gap-2">
                      <Avatar member={lead} />
                      <div>
                        <p className="text-base-content/45 text-xs">Lead</p>
                        <p className="text-sm font-medium">
                          {lead?.name ?? 'Unassigned'}
                        </p>
                      </div>
                    </div>
                    <div className="text-right">
                      <p className="text-base-content/45 text-xs">Target</p>
                      <p className="text-sm font-medium">
                        {formatDate(project.due_date)}
                      </p>
                    </div>
                  </div>
                </div>
              </article>
            );
          })}
        </div>
      )}
      {healthProject ? (
        <HealthModal
          project={healthProject}
          onClose={() => setHealthProject(null)}
        />
      ) : null}
    </div>
  );
}
