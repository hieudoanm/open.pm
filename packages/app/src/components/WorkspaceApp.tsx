'use client';

import { useEffect, useMemo, useState } from 'react';
import {
  PiCalendarBlank,
  PiChartLine,
  PiColumns,
  PiFolderOpen,
  PiGear,
  PiImageSquare,
  PiListChecks,
  PiMagnifyingGlass,
  PiMoon,
  PiPlus,
  PiPulse,
  PiShieldCheck,
  PiSignOut,
  PiSun,
  PiUsers,
} from 'react-icons/pi';

import { API_URL } from '@/lib/api';
import type { Milestone, Project, Sprint, Task, User } from '@/lib/types';
import { useWorkspace } from '@/lib/useWorkspace';

import ActivityView from './ActivityView';
import BoardView from './BoardView';
import CalendarView from './CalendarView';
import CommandPalette, { useGlobalShortcuts } from './CommandPalette';
import DashboardView from './DashboardView';
import GalleryView from './GalleryView';
import SearchView from './SearchView';
import WorkspaceSwitcher from './WorkspaceSwitcher';
import {
  MemberFormModal,
  MilestoneFormModal,
  ProjectFormModal,
  SprintFormModal,
  TaskFormModal,
} from './forms';
import NotificationsMenu from './NotificationsMenu';
import PresenceAvatars from './PresenceAvatars';
import SettingsView from './SettingsView';
import ProjectsView from './ProjectsView';
import RoadmapView from './RoadmapView';
import TableView from './TableView';
import TaskDrawer from './TaskDrawer';
import UsersView from './UsersView';
import WorkloadView from './WorkloadView';

type View =
  | 'dashboard'
  | 'projects'
  | 'board'
  | 'table'
  | 'roadmap'
  | 'calendar'
  | 'workload'
  | 'search'
  | 'gallery'
  | 'activity'
  | 'users'
  | 'settings';

const NAVIGATION: Array<{ id: View; label: string; icon: React.ReactNode }> = [
  { id: 'dashboard', label: 'Dashboard', icon: <PiChartLine /> },
  { id: 'projects', label: 'Projects', icon: <PiFolderOpen /> },
  { id: 'board', label: 'Board', icon: <PiColumns /> },
  { id: 'table', label: 'Table', icon: <PiListChecks /> },
  { id: 'roadmap', label: 'Roadmap', icon: <PiCalendarBlank /> },
  { id: 'calendar', label: 'Calendar', icon: <PiCalendarBlank /> },
  { id: 'workload', label: 'Workload', icon: <PiUsers /> },
  { id: 'search', label: 'Search', icon: <PiMagnifyingGlass /> },
  { id: 'gallery', label: 'Files', icon: <PiImageSquare /> },
  { id: 'activity', label: 'Activity', icon: <PiPulse /> },
];

export default function WorkspaceApp({
  user,
  onLogout,
}: {
  user: User;
  onLogout: () => Promise<void>;
}) {
  const workspace = useWorkspace();
  const [view, setView] = useState<View>('dashboard');
  const [projectFilter, setProjectFilter] = useState('all');
  const [selectedTaskId, setSelectedTaskId] = useState<string | null>(null);
  const [taskModal, setTaskModal] = useState<{
    task?: Task;
    defaultProjectId?: string;
  } | null>(null);
  const [projectModal, setProjectModal] = useState<{
    project?: Project;
  } | null>(null);
  const [memberModalOpen, setMemberModalOpen] = useState(false);
  const [sprintModal, setSprintModal] = useState<{ sprint?: Sprint } | null>(
    null
  );
  const [dark, setDark] = useState(false);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [milestoneModal, setMilestoneModal] = useState<{
    milestone?: Milestone;
  } | null>(null);
  const canWrite = user.role === 'admin' || user.role === 'member';
  const canAdmin = user.role === 'admin';
  const navigation = canAdmin
    ? [
        ...NAVIGATION,
        { id: 'users' as View, label: 'Users', icon: <PiShieldCheck /> },
        { id: 'settings' as View, label: 'Settings', icon: <PiGear /> },
      ]
    : NAVIGATION;

  useEffect(() => {
    const frame = window.requestAnimationFrame(() => {
      const preferred =
        window.localStorage.getItem('openpm-theme') ??
        (window.matchMedia('(prefers-color-scheme: dark)').matches
          ? 'dark'
          : 'light');
      const isDark = preferred === 'dark';
      setDark(isDark);
      document.documentElement.dataset.theme = isDark
        ? 'openpm-dark'
        : 'openpm-light';
    });
    return () => window.cancelAnimationFrame(frame);
  }, []);

  function toggleTheme() {
    const next = !dark;
    setDark(next);
    document.documentElement.dataset.theme = next
      ? 'openpm-dark'
      : 'openpm-light';
    window.localStorage.setItem('openpm-theme', next ? 'dark' : 'light');
  }

  const filteredTasks = useMemo(
    () =>
      workspace.tasks.filter(
        (task) => projectFilter === 'all' || task.project_id === projectFilter
      ),
    [workspace.tasks, projectFilter]
  );
  const selectedTask = selectedTaskId
    ? workspace.tasks.find((task) => task.id === selectedTaskId)
    : undefined;

  function openTaskModal(task?: Task) {
    if (!canWrite) return;
    if (!workspace.projects.length) {
      setProjectModal({});
      return;
    }
    setTaskModal({
      task,
      defaultProjectId: projectFilter === 'all' ? undefined : projectFilter,
    });
  }

  useGlobalShortcuts({
    palette: () => setPaletteOpen((value) => !value),
    createTask: () => openTaskModal(),
    switchView: (index) => {
      const item = navigation[index];
      if (item) setView(item.id);
    },
    enabled: !selectedTaskId && !taskModal && !projectModal && !sprintModal && !milestoneModal,
  });

  async function deleteProject(project: Project) {
    if (!canAdmin) return;
    if (
      !window.confirm(
        `Delete ${project.name} and all of its work items? This cannot be undone.`
      )
    )
      return;
    await workspace.deleteProject(project.id);
  }

  async function deleteTask(task: Task) {
    if (!canWrite) return;
    if (!window.confirm(`Delete “${task.title}”?`)) return;
    await workspace.deleteTask(task.id);
    setSelectedTaskId(null);
  }

  async function deleteMember(memberId: string, name: string) {
    if (!canAdmin) return;
    if (
      !window.confirm(
        `Remove ${name}? Their assigned work will become unassigned.`
      )
    )
      return;
    await workspace.deleteMember(memberId);
  }

  async function deleteSprint(sprint: Sprint) {
    if (!canAdmin) return;
    if (
      !window.confirm(
        `Delete ${sprint.name}? Work items will remain but lose this sprint assignment.`
      )
    )
      return;
    await workspace.deleteSprint(sprint.id);
  }

  const content = (() => {
    switch (view) {
      case 'projects':
        return (
          <ProjectsView
            projects={workspace.projects}
            members={workspace.members}
            dashboard={workspace.dashboard}
            onNewProject={() => setProjectModal({})}
            onEditProject={(project) => setProjectModal({ project })}
            onArchiveProject={async (project) =>
              workspace.updateProject(project.id, {
                status: project.status === 'archived' ? 'active' : 'archived',
              })
            }
            onDeleteProject={deleteProject}
            onChanged={workspace.refresh}
            canAdmin={canAdmin}
          />
        );
      case 'board':
        return (
          <BoardView
            tasks={filteredTasks}
            projects={workspace.projects}
            members={workspace.members}
            labels={workspace.labels}
            projectFilter={projectFilter}
            onProjectFilter={setProjectFilter}
            onOpenTask={(task) => setSelectedTaskId(task.id)}
            onMoveTask={workspace.moveTask}
            onNewTask={() => openTaskModal()}
            canWrite={canWrite}
          />
        );
      case 'table':
        return (
          <TableView
            tasks={filteredTasks}
            projects={workspace.projects}
            members={workspace.members}
            sprints={workspace.sprints}
            labels={workspace.labels}
            onOpenTask={(task) => setSelectedTaskId(task.id)}
            onUpdateTask={workspace.updateTask}
            onNewTask={() => openTaskModal()}
            canWrite={canWrite}
          />
        );
      case 'roadmap':
        return (
          <RoadmapView
            projects={workspace.projects.filter(
              (project) =>
                projectFilter === 'all' || project.id === projectFilter
            )}
            tasks={filteredTasks}
            sprints={workspace.sprints.filter(
              (sprint) =>
                projectFilter === 'all' || sprint.project_id === projectFilter
            )}
            milestones={workspace.milestones.filter(
              (milestone) =>
                projectFilter === 'all' || milestone.project_id === projectFilter
            )}
            onOpenTask={(task) => setSelectedTaskId(task.id)}
            onNewSprint={() => setSprintModal({})}
            onEditSprint={(sprint) => setSprintModal({ sprint })}
            onDeleteSprint={deleteSprint}
            onNewMilestone={() => setMilestoneModal({})}
            onEditMilestone={(milestone) => setMilestoneModal({ milestone })}
            onDeleteMilestone={async (milestone) => {
              if (window.confirm(`Delete milestone “${milestone.name}”?`))
                await workspace.deleteMilestone(milestone.id);
            }}
            canAdmin={canAdmin}
            canWrite={canWrite}
          />
        );
      case 'workload':
        return (
          <WorkloadView
            members={workspace.members}
            tasks={workspace.tasks}
            dashboard={workspace.dashboard}
            onAddMember={() => setMemberModalOpen(true)}
            onDeleteMember={(member) => deleteMember(member.id, member.name)}
            onOpenTask={(task) => setSelectedTaskId(task.id)}
            canAdmin={canAdmin}
          />
        );
      case 'calendar':
        return (
          <CalendarView
            tasks={filteredTasks}
            milestones={workspace.milestones.filter(
              (milestone) =>
                projectFilter === 'all' || milestone.project_id === projectFilter
            )}
            projects={workspace.projects}
            onOpenTask={(taskId) => setSelectedTaskId(taskId)}
          />
        );
      case 'search':
        return (
          <SearchView
            projects={workspace.projects}
            onOpenTask={(taskId) => setSelectedTaskId(taskId)}
          />
        );
      case 'gallery':
        return <GalleryView projects={workspace.projects} />;
      case 'users':
        return canAdmin ? (
          <UsersView members={workspace.members} currentUser={user} />
        ) : null;
      case 'settings':
        return canAdmin ? (
          <SettingsView onImported={workspace.refresh} />
        ) : null;
      case 'activity':
        return (
          <ActivityView
            activity={workspace.activity}
            members={workspace.members}
            projects={workspace.projects}
            tasks={workspace.tasks}
            onOpenTask={(task) => setSelectedTaskId(task.id)}
          />
        );
      case 'dashboard':
      default:
        return (
          <DashboardView
            dashboard={workspace.dashboard}
            projects={workspace.projects}
            tasks={workspace.tasks}
            members={workspace.members}
            activity={workspace.activity}
            onOpenTask={(task) => setSelectedTaskId(task.id)}
            onNewTask={() => openTaskModal()}
            onNewProject={() => setProjectModal({})}
            canWrite={canWrite}
            canAdmin={canAdmin}
          />
        );
    }
  })();

  return (
    <div className="bg-base-200 min-h-screen lg:flex">
      <aside className="border-base-300 bg-base-100 sticky top-0 z-30 border-b lg:h-screen lg:w-72 lg:shrink-0 lg:border-r lg:border-b-0">
        <div className="flex h-full flex-col p-4">
          <div className="flex items-center justify-between gap-3">
            <button
              className="flex items-center gap-3"
              onClick={() => setView('dashboard')}>
              <span className="bg-primary text-primary-content grid size-10 place-items-center rounded-full font-bold">
                PM
              </span>
              <span className="text-left">
                <span className="block text-lg font-semibold tracking-tight">
                  OpenPM
                </span>
                <span className="text-base-content/50 block text-xs">
                  self-hosted workspace
                </span>
              </span>
            </button>
            <div className="flex items-center">
              <button
                className="btn btn-sm btn-circle btn-ghost"
                onClick={() => setPaletteOpen(true)}
                aria-label="Open command palette"
                title="Command palette (Ctrl+K)">
                <PiMagnifyingGlass />
              </button>
              <NotificationsMenu
                user={user}
                members={workspace.members}
                canSee={!workspace.loading}
                onOpenTask={(taskId) => setSelectedTaskId(taskId)}
              />
              <button
                className="btn btn-sm btn-circle btn-ghost"
                onClick={toggleTheme}
                aria-label="Toggle theme">
                {dark ? <PiSun /> : <PiMoon />}
              </button>
            </div>
          </div>

          <div className="mt-3">
            <WorkspaceSwitcher
              onSwitch={() => {
                void workspace.refresh();
                setProjectFilter('all');
              }}
            />
          </div>

          <nav className="no-scrollbar mt-3 flex gap-1 overflow-x-auto lg:flex-col lg:overflow-visible">
            {navigation.map((item) => (
              <button
                key={item.id}
                className={`btn btn-sm lg:btn-md justify-start gap-3 border-0 font-medium ${view === item.id ? 'btn-primary' : 'btn-ghost'}`}
                onClick={() => setView(item.id)}>
                <span className="text-lg">{item.icon}</span>
                {item.label}
              </button>
            ))}
          </nav>

          <div className="mt-5 hidden lg:block">
            <label className="label-text text-base-content/50 mb-1 block text-xs font-medium">
              Project scope
            </label>
            <select
              className="select select-bordered w-full"
              value={projectFilter}
              onChange={(event) => setProjectFilter(event.target.value)}>
              <option value="all">All projects</option>
              {workspace.projects.map((project) => (
                <option key={project.id} value={project.id}>
                  {project.key} — {project.name}
                </option>
              ))}
            </select>
          </div>

          <div className="mt-auto hidden space-y-3 pt-6 lg:block">
            {canWrite ? (
              <button
                className="btn btn-primary w-full"
                onClick={() => openTaskModal()}>
                <PiPlus /> New work item
              </button>
            ) : null}
            <div className="rounded-box border-base-300 bg-base-200/60 flex items-center justify-between gap-3 border p-3">
              <div className="min-w-0">
                <p className="truncate text-sm font-semibold">{user.name}</p>
                <p className="text-base-content/50 text-xs capitalize">{user.role}</p>
              </div>
              <button
                className="btn btn-sm btn-ghost"
                onClick={() => void onLogout()}
                aria-label="Sign out">
                <PiSignOut /> Sign out
              </button>
            </div>
            <div className="rounded-box border-base-300 bg-base-200/60 text-base-content/55 border p-3 text-xs leading-5">
              <p className="text-base-content font-semibold">API</p>
              <p className="break-all">{API_URL}</p>
              <p className={workspace.error ? 'text-error' : 'text-success'}>
                {workspace.error
                  ? 'Disconnected'
                  : workspace.loading
                    ? 'Connecting…'
                    : 'Connected'}
              </p>
            </div>
          </div>
        </div>
      </aside>

      <main className="min-w-0 flex-1 p-4 sm:p-6 lg:h-screen lg:overflow-y-auto xl:p-8">
        <div className="mb-2 flex justify-end">
          <PresenceAvatars view={view} currentUserId={user.id} />
        </div>
        {workspace.error ? (
          <div className="alert alert-error mb-5">
            <div>
              <p className="font-semibold">OpenPM API unavailable</p>
              <p className="text-sm">
                {workspace.error}. Start it with{' '}
                <code>cargo run -p pm -- serve</code>.
              </p>
            </div>
          </div>
        ) : null}
        {workspace.mutating ? (
          <progress className="progress progress-primary fixed top-0 left-0 z-50 h-1 w-full rounded-none" />
        ) : null}
        {workspace.loading ? (
          <div className="grid min-h-[70vh] place-items-center">
            <div className="text-center">
              <span className="loading loading-spinner loading-lg" />
              <p className="text-base-content/55 mt-4 text-sm">
                Loading workspace…
              </p>
            </div>
          </div>
        ) : (
          content
        )}
      </main>

      {selectedTask ? (
        <TaskDrawer
          task={selectedTask}
          tasks={workspace.tasks}
          project={workspace.projects.find(
            (project) => project.id === selectedTask.project_id
          )}
          sprint={workspace.sprints.find(
            (sprint) => sprint.id === selectedTask.sprint_id
          )}
          members={workspace.members}
          labels={workspace.labels}
          onClose={() => setSelectedTaskId(null)}
          onEdit={(task) => setTaskModal({ task })}
          onDelete={deleteTask}
          onUpdate={workspace.updateTask}
          onChanged={workspace.refresh}
          currentUser={user}
          canWrite={canWrite}
        />
      ) : null}

      {taskModal && canWrite ? (
        <TaskFormModal
          task={taskModal.task}
          tasks={workspace.tasks}
          defaultProjectId={taskModal.defaultProjectId}
          projects={workspace.projects}
          sprints={workspace.sprints}
          members={workspace.members}
          labels={workspace.labels}
          onSubmit={async (input) => {
            if (taskModal.task)
              await workspace.updateTask(taskModal.task.id, input);
            else await workspace.createTask(input);
          }}
          onClose={() => setTaskModal(null)}
        />
      ) : null}

      {projectModal && canAdmin ? (
        <ProjectFormModal
          project={projectModal.project}
          members={workspace.members}
          onSubmit={async (input) => {
            if (projectModal.project)
              await workspace.updateProject(projectModal.project.id, input);
            else await workspace.createProject(input);
          }}
          onClose={() => setProjectModal(null)}
        />
      ) : null}

      {memberModalOpen && canAdmin ? (
        <MemberFormModal
          onSubmit={workspace.createMember}
          onClose={() => setMemberModalOpen(false)}
        />
      ) : null}

      {sprintModal && canAdmin ? (
        <SprintFormModal
          sprint={sprintModal.sprint}
          projects={workspace.projects}
          defaultProjectId={projectFilter === 'all' ? undefined : projectFilter}
          onSubmit={async (input) => {
            if (sprintModal.sprint)
              await workspace.updateSprint(sprintModal.sprint.id, input);
            else await workspace.createSprint(input);
          }}
          onClose={() => setSprintModal(null)}
        />
      ) : null}

      {milestoneModal && canWrite ? (
        <MilestoneFormModal
          milestone={milestoneModal.milestone}
          projects={workspace.projects}
          defaultProjectId={projectFilter === 'all' ? undefined : projectFilter}
          onSubmit={async (input) => {
            if (milestoneModal.milestone)
              await workspace.updateMilestone(milestoneModal.milestone.id, input);
            else await workspace.createMilestone(input);
          }}
          onClose={() => setMilestoneModal(null)}
        />
      ) : null}

      <CommandPalette
        open={paletteOpen}
        onClose={() => setPaletteOpen(false)}
        tasks={workspace.tasks}
        projects={workspace.projects}
        onOpenTask={(taskId) => setSelectedTaskId(taskId)}
        commands={[
          {
            id: 'new-task',
            label: 'New work item',
            hint: 'c',
            run: () => openTaskModal(),
          },
          ...navigation.map((item, index) => ({
            id: `nav-${item.id}`,
            label: `Go to ${item.label}`,
            hint: `${index + 1}`,
            run: () => setView(item.id),
          })),
        ]}
      />
    </div>
  );
}
