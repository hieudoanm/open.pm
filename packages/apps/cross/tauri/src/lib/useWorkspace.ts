'use client';

import { useCallback, useEffect, useState } from 'react';

import { API_URL, api, patch, post, remove } from './api';
import type {
  Activity,
  CreateMemberInput,
  CreateMilestoneInput,
  CreateProjectInput,
  CreateSprintInput,
  CreateTaskInput,
  Dashboard,
  Label,
  Member,
  Milestone,
  Project,
  Sprint,
  Task,
  UpdateProjectInput,
  UpdateTaskInput,
} from './types';

export interface WorkspaceState {
  loading: boolean;
  mutating: boolean;
  error: string | null;
  members: Member[];
  projects: Project[];
  sprints: Sprint[];
  labels: Label[];
  tasks: Task[];
  milestones: Milestone[];
  activity: Activity[];
  dashboard: Dashboard | null;
  refresh: () => Promise<void>;
  createProject: (input: CreateProjectInput) => Promise<void>;
  updateProject: (id: string, input: UpdateProjectInput) => Promise<void>;
  deleteProject: (id: string) => Promise<void>;
  createMember: (input: CreateMemberInput) => Promise<void>;
  deleteMember: (id: string) => Promise<void>;
  createSprint: (input: CreateSprintInput) => Promise<void>;
  updateSprint: (
    id: string,
    input: Partial<CreateSprintInput>
  ) => Promise<void>;
  deleteSprint: (id: string) => Promise<void>;
  createMilestone: (input: CreateMilestoneInput) => Promise<void>;
  updateMilestone: (
    id: string,
    input: Partial<CreateMilestoneInput>
  ) => Promise<void>;
  deleteMilestone: (id: string) => Promise<void>;
  createTask: (input: CreateTaskInput) => Promise<void>;
  updateTask: (id: string, input: UpdateTaskInput) => Promise<void>;
  moveTask: (id: string, status: string, position: number) => Promise<void>;
  deleteTask: (id: string) => Promise<void>;
}

export function useWorkspace(): WorkspaceState {
  const [loading, setLoading] = useState(true);
  const [mutating, setMutating] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [members, setMembers] = useState<Member[]>([]);
  const [projects, setProjects] = useState<Project[]>([]);
  const [sprints, setSprints] = useState<Sprint[]>([]);
  const [labels, setLabels] = useState<Label[]>([]);
  const [tasks, setTasks] = useState<Task[]>([]);
  const [milestones, setMilestones] = useState<Milestone[]>([]);
  const [activity, setActivity] = useState<Activity[]>([]);
  const [dashboard, setDashboard] = useState<Dashboard | null>(null);

  const load = useCallback(async (initial = false) => {
    try {
      const [
        nextMembers,
        nextProjects,
        nextSprints,
        nextLabels,
        nextTasks,
        nextMilestones,
        nextActivity,
        nextDashboard,
      ] = await Promise.all([
        api<Member[]>('/api/members'),
        api<Project[]>('/api/projects'),
        api<Sprint[]>('/api/sprints'),
        api<Label[]>('/api/labels'),
        api<Task[]>('/api/tasks'),
        api<Milestone[]>('/api/milestones'),
        api<Activity[]>('/api/activity?limit=150'),
        api<Dashboard>('/api/dashboard'),
      ]);
      setMembers(nextMembers);
      setProjects(nextProjects);
      setSprints(nextSprints);
      setLabels(nextLabels);
      setTasks(nextTasks);
      setMilestones(nextMilestones);
      setActivity(nextActivity);
      setDashboard(nextDashboard);
      setError(null);
    } catch (cause) {
      setError(
        cause instanceof Error
          ? cause.message
          : 'Unable to reach the OpenPM API'
      );
    } finally {
      if (initial) setLoading(false);
    }
  }, []);

  useEffect(() => {
    let cancelled = false;
    void Promise.resolve().then(() => {
      if (!cancelled) void load(true);
    });
    return () => {
      cancelled = true;
    };
  }, [load]);

  useEffect(() => {
    if (typeof window === 'undefined' || !('EventSource' in window)) return;
    let timer: number | undefined;
    const scheduleRefresh = () => {
      window.clearTimeout(timer);
      timer = window.setTimeout(() => {
        void load(false);
      }, 250);
    };
    const source = new EventSource(`${API_URL}/api/events`, {
      withCredentials: true,
    });
    source.addEventListener('workspace', scheduleRefresh);
    return () => {
      window.clearTimeout(timer);
      source.removeEventListener('workspace', scheduleRefresh);
      source.close();
    };
  }, [load]);

  const mutate = useCallback(
    async (operation: () => Promise<unknown>) => {
      setMutating(true);
      try {
        await operation();
        await load(false);
      } catch (cause) {
        const message =
          cause instanceof Error ? cause.message : 'Workspace update failed';
        setError(message);
        throw cause;
      } finally {
        setMutating(false);
      }
    },
    [load]
  );

  return {
    loading,
    mutating,
    error,
    members,
    projects,
    sprints,
    labels,
    tasks,
    milestones,
    activity,
    dashboard,
    refresh: () => load(false),
    createProject: (input) => mutate(() => post('/api/projects', input)),
    updateProject: (id, input) =>
      mutate(() => patch(`/api/projects/${id}`, input)),
    deleteProject: (id) => mutate(() => remove(`/api/projects/${id}`)),
    createMember: (input) => mutate(() => post('/api/members', input)),
    deleteMember: (id) => mutate(() => remove(`/api/members/${id}`)),
    createSprint: (input) => mutate(() => post('/api/sprints', input)),
    updateSprint: (id, input) =>
      mutate(() => patch(`/api/sprints/${id}`, input)),
    deleteSprint: (id) => mutate(() => remove(`/api/sprints/${id}`)),
    createMilestone: (input) => mutate(() => post('/api/milestones', input)),
    updateMilestone: (id, input) =>
      mutate(() => patch(`/api/milestones/${id}`, input)),
    deleteMilestone: (id) => mutate(() => remove(`/api/milestones/${id}`)),
    createTask: (input) => mutate(() => post('/api/tasks', input)),
    updateTask: (id, input) => mutate(() => patch(`/api/tasks/${id}`, input)),
    moveTask: (id, status, position) =>
      mutate(() => post(`/api/tasks/${id}/move`, { status, position })),
    deleteTask: (id) => mutate(() => remove(`/api/tasks/${id}`)),
  };
}
