import { useState } from 'react';
import {
  PiArchive,
  PiCopy,
  PiDotsThreeVertical,
  PiHeartbeat,
  PiLightning,
  PiPencilSimple,
  PiPlus,
  PiTrash,
} from 'react-icons/pi';

import { duplicateProject } from '@/lib/api';
import type { Dashboard, Member, Project } from '@/lib/types';
import { formatDate, memberById, progress } from '@/lib/workflow';

import AutomationPanel from './AutomationPanel';
import HealthModal from './HealthModal';
import TemplatePicker from './TemplatePicker';
import { Avatar, EmptyState, PageHeader } from './ui';

export default function ProjectsView({
  projects,
  members,
  dashboard,
  onNewProject,
  onEditProject,
  onArchiveProject,
  onDeleteProject,
  onChanged,
  canAdmin = true,
}: {
  projects: Project[];
  members: Member[];
  dashboard: Dashboard | null;
  onNewProject: () => void;
  onEditProject: (project: Project) => void;
  onArchiveProject: (project: Project) => Promise<void>;
  onDeleteProject: (project: Project) => Promise<void>;
  onChanged?: () => Promise<void>;
  canAdmin?: boolean;
}) {
  const [healthProject, setHealthProject] = useState<Project | null>(null);
  const [showTemplates, setShowTemplates] = useState(false);
  const [automationProject, setAutomationProject] = useState<Project | null>(null);
  const [duplicateError, setDuplicateError] = useState<string | null>(null);

  async function duplicate(project: Project) {
    setDuplicateError(null);
    try {
      await duplicateProject(project.id);
      await onChanged?.();
    } catch (cause) {
      setDuplicateError(
        cause instanceof Error ? cause.message : 'Unable to duplicate project'
      );
    }
  }
  return (
    <div>
      <PageHeader
        eyebrow="Projects"
        title="Portfolio and product areas"
        description="Create durable spaces for product lines, teams, initiatives and operational programs."
        actions={
          canAdmin ? (
            <div className="flex gap-2">
              <button className="btn btn-outline" onClick={() => setShowTemplates(true)}>
                From template
              </button>
              <button className="btn btn-primary" onClick={onNewProject}>
                <PiPlus /> New project
              </button>
            </div>
          ) : null
        }
      />
      {duplicateError ? <p className="text-error mb-3 text-sm">{duplicateError}</p> : null}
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
                          <button onClick={() => setAutomationProject(project)}>
                            <PiLightning /> Automation
                          </button>
                        </li>
                        <li>
                          <button onClick={() => void duplicate(project)}>
                            <PiCopy /> Duplicate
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
                      items released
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
      {showTemplates ? (
        <TemplatePicker
          onClose={() => setShowTemplates(false)}
          onCreated={async () => {
            await onChanged?.();
          }}
        />
      ) : null}
      {automationProject ? (
        <div className="fixed inset-0 z-40 bg-black/35 backdrop-blur-sm" role="dialog" aria-modal="true">
          <button
            className="absolute inset-0 cursor-default"
            aria-label="Close automation"
            onClick={() => setAutomationProject(null)}
          />
          <div className="bg-base-100 rounded-box absolute top-1/2 left-1/2 max-h-[85vh] w-full max-w-xl -translate-x-1/2 -translate-y-1/2 overflow-y-auto p-5 shadow-2xl">
            <h2 className="mb-3 text-lg font-semibold">
              {automationProject.name} — automation
            </h2>
            <AutomationPanel projectId={automationProject.id} canWrite={canAdmin} />
          </div>
        </div>
      ) : null}
    </div>
  );
}
