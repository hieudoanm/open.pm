import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import {
  activity,
  dashboard,
  doneTask,
  makeTask,
  member,
  overdueTask,
  project,
  secondMember,
  secondProject,
  sprint,
  task,
  workspaceData,
} from '@/test/fixtures';

import ActivityView from './ActivityView';
import BoardView from './BoardView';
import DashboardView from './DashboardView';
import ProjectsView from './ProjectsView';
import RoadmapView from './RoadmapView';
import TableView from './TableView';
import WorkloadView from './WorkloadView';

const members = workspaceData.members;
const projects = workspaceData.projects;
const tasks = workspaceData.tasks;
const labels = workspaceData.labels;
const sprints = workspaceData.sprints;

describe('workspace view components', () => {
  it('renders and filters the activity timeline', () => {
    const onOpenTask = vi.fn();
    render(
      <ActivityView
        activity={[
          activity,
          { ...activity, id: 'a2', project_id: null, task_id: null },
        ]}
        members={members}
        projects={projects}
        tasks={tasks}
        onOpenTask={onOpenTask}
      />
    );

    fireEvent.click(
      screen.getByRole('button', { name: 'Open related work item' })
    );
    expect(onOpenTask).toHaveBeenCalledWith(task);
    fireEvent.change(screen.getByDisplayValue('All projects'), {
      target: { value: secondProject.id },
    });
    expect(screen.getByText('No activity')).toBeTruthy();
  });

  it('renders the board and handles movement interactions', () => {
    const onOpenTask = vi.fn();
    const onMoveTask = vi.fn().mockResolvedValue(undefined);
    const onNewTask = vi.fn();
    const onProjectFilter = vi.fn();
    render(
      <BoardView
        tasks={tasks}
        projects={projects}
        members={members}
        labels={labels}
        projectFilter="all"
        onProjectFilter={onProjectFilter}
        onOpenTask={onOpenTask}
        onMoveTask={onMoveTask}
        onNewTask={onNewTask}
      />
    );

    fireEvent.click(screen.getByText('Implement coverage'));
    expect(onOpenTask).toHaveBeenCalledWith(task);
    fireEvent.click(screen.getAllByLabelText('Move forward')[0]);
    expect(onMoveTask).toHaveBeenCalledWith(task.id, 'in_progress', 0);
    fireEvent.click(screen.getAllByLabelText('Move backward')[0]);
    fireEvent.click(
      screen.getAllByRole('button', { name: 'New work item' })[0]
    );
    expect(onNewTask).toHaveBeenCalled();
    fireEvent.change(screen.getByDisplayValue('All projects'), {
      target: { value: project.id },
    });
    expect(onProjectFilter).toHaveBeenCalledWith(project.id);

    const dataTransfer = {
      setData: vi.fn(),
      getData: vi.fn().mockReturnValue(task.id),
      effectAllowed: '',
    };
    const card = screen.getByText('Implement coverage').closest('article');
    expect(card).not.toBeNull();
    fireEvent.dragStart(card as HTMLElement, { dataTransfer });
    expect(dataTransfer.setData).toHaveBeenCalledWith(
      'text/openpm-task',
      task.id
    );
    const column = screen.getByText('To do').closest('section');
    expect(column).not.toBeNull();
    fireEvent.dragOver(column as HTMLElement, { dataTransfer });
    fireEvent.dragLeave(column as HTMLElement, { dataTransfer });
    fireEvent.drop(column as HTMLElement, { dataTransfer });
    expect(onMoveTask).toHaveBeenCalledWith(task.id, 'todo', 1);
  });

  it('renders an empty board state', () => {
    render(
      <BoardView
        tasks={[]}
        projects={projects}
        members={members}
        labels={labels}
        projectFilter="all"
        onProjectFilter={vi.fn()}
        onOpenTask={vi.fn()}
        onMoveTask={vi.fn()}
        onNewTask={vi.fn()}
      />
    );
    expect(screen.getByText('No work items match')).toBeTruthy();
  });

  it('renders dashboard metrics, attention work and activity', () => {
    const onOpenTask = vi.fn();
    const onNewTask = vi.fn();
    const onNewProject = vi.fn();
    render(
      <DashboardView
        dashboard={dashboard}
        projects={projects}
        tasks={tasks}
        members={members}
        activity={[activity]}
        onOpenTask={onOpenTask}
        onNewTask={onNewTask}
        onNewProject={onNewProject}
      />
    );

    expect(screen.getByText('Delivery command center')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: /New work item/ }));
    expect(onNewTask).toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', { name: /New project/ }));
    expect(onNewProject).toHaveBeenCalled();
    fireEvent.click(screen.getByText('Overdue bug'));
    expect(onOpenTask).toHaveBeenCalledWith(overdueTask);
  });

  it('renders dashboard empty and no-attention variants', () => {
    const { rerender } = render(
      <DashboardView
        dashboard={null}
        projects={[]}
        tasks={[]}
        members={[]}
        activity={[]}
        onOpenTask={vi.fn()}
        onNewTask={vi.fn()}
        onNewProject={vi.fn()}
      />
    );
    expect(screen.getByText('Dashboard unavailable')).toBeTruthy();

    rerender(
      <DashboardView
        dashboard={{ ...dashboard, recent_activity: [] }}
        projects={projects}
        tasks={[doneTask]}
        members={members}
        activity={[activity]}
        onOpenTask={vi.fn()}
        onNewTask={vi.fn()}
        onNewProject={vi.fn()}
      />
    );
    expect(screen.getByText('No open work requires attention.')).toBeTruthy();
  });

  it('renders project cards and forwards project actions', () => {
    const onNewProject = vi.fn();
    const onEditProject = vi.fn();
    const onArchiveProject = vi.fn().mockResolvedValue(undefined);
    const onDeleteProject = vi.fn().mockResolvedValue(undefined);
    render(
      <ProjectsView
        projects={[
          project,
          { ...secondProject, status: 'archived', description: '' },
        ]}
        members={members}
        dashboard={dashboard}
        onNewProject={onNewProject}
        onEditProject={onEditProject}
        onArchiveProject={onArchiveProject}
        onDeleteProject={onDeleteProject}
      />
    );

    fireEvent.click(screen.getByRole('button', { name: /New project/ }));
    expect(onNewProject).toHaveBeenCalled();
    fireEvent.click(screen.getAllByText('Edit')[0]);
    expect(onEditProject).toHaveBeenCalledWith(project);
    fireEvent.click(screen.getAllByText('Archive')[0]);
    expect(onArchiveProject).toHaveBeenCalledWith(project);
    fireEvent.click(screen.getAllByText('Reactivate')[0]);
    fireEvent.click(screen.getAllByText('Delete')[0]);
    expect(onDeleteProject).toHaveBeenCalledWith(project);
    expect(screen.getAllByText('No description yet.').length).toBeGreaterThan(
      0
    );
  });

  it('renders the empty projects state', () => {
    const onNewProject = vi.fn();
    render(
      <ProjectsView
        projects={[]}
        members={[]}
        dashboard={null}
        onNewProject={onNewProject}
        onEditProject={vi.fn()}
        onArchiveProject={vi.fn()}
        onDeleteProject={vi.fn()}
      />
    );
    fireEvent.click(screen.getByRole('button', { name: /Create project/ }));
    expect(onNewProject).toHaveBeenCalled();
  });

  it('renders the roadmap timeline and sprint actions', () => {
    const onOpenTask = vi.fn();
    const onNewSprint = vi.fn();
    const onEditSprint = vi.fn();
    const onDeleteSprint = vi.fn().mockResolvedValue(undefined);
    render(
      <RoadmapView
        projects={projects}
        tasks={tasks}
        milestones={[]}
        onNewMilestone={vi.fn()}
        onEditMilestone={vi.fn()}
        onDeleteMilestone={vi.fn()}
        sprints={[
          sprint,
          { ...sprint, id: 's2', status: 'planned' },
          { ...sprint, id: 's3', status: 'completed' },
        ]}
        onOpenTask={onOpenTask}
        onNewSprint={onNewSprint}
        onEditSprint={onEditSprint}
        onDeleteSprint={onDeleteSprint}
      />
    );

    fireEvent.click(screen.getAllByRole('button', { name: /New sprint/ })[0]);
    fireEvent.click(screen.getAllByRole('button', { name: 'New' })[0]);
    expect(onNewSprint).toHaveBeenCalledTimes(2);
    fireEvent.click(screen.getAllByText('Edit')[0]);
    expect(onEditSprint).toHaveBeenCalledWith(sprint);
    fireEvent.click(screen.getAllByText('Delete')[0]);
    expect(onDeleteSprint).toHaveBeenCalledWith(sprint);
    fireEvent.click(screen.getAllByText('Implement coverage')[0]);
    expect(onOpenTask).toHaveBeenCalled();
  });

  it('renders empty and dateless roadmap variants', () => {
    const { rerender } = render(
      <RoadmapView
        projects={[]}
        tasks={[]}
        milestones={[]}
        onNewMilestone={vi.fn()}
        onEditMilestone={vi.fn()}
        onDeleteMilestone={vi.fn()}
        sprints={[]}
        onOpenTask={vi.fn()}
        onNewSprint={vi.fn()}
        onEditSprint={vi.fn()}
        onDeleteSprint={vi.fn()}
      />
    );
    expect(screen.getByText('Nothing to schedule')).toBeTruthy();

    rerender(
      <RoadmapView
        projects={[{ ...project, start_date: null, due_date: null }]}
        tasks={[makeTask({ start_date: null, due_date: null })]}
        sprints={[]}
        onOpenTask={vi.fn()}
        onNewSprint={vi.fn()}
        onEditSprint={vi.fn()}
        onDeleteSprint={vi.fn()}
      />
    );
    expect(screen.getByText('No sprints yet.')).toBeTruthy();
  });

  it('filters and edits work in the operational table', () => {
    const onOpenTask = vi.fn();
    const onUpdateTask = vi.fn().mockResolvedValue(undefined);
    const onNewTask = vi.fn();
    render(
      <TableView
        tasks={tasks}
        projects={projects}
        members={members}
        sprints={sprints}
        labels={labels}
        onOpenTask={onOpenTask}
        onUpdateTask={onUpdateTask}
        onNewTask={onNewTask}
      />
    );

    fireEvent.click(screen.getByText('Implement coverage'));
    expect(onOpenTask).toHaveBeenCalledWith(task);
    fireEvent.click(screen.getByRole('button', { name: /New work item/ }));
    expect(onNewTask).toHaveBeenCalled();

    fireEvent.change(screen.getByDisplayValue('To do'), {
      target: { value: 'in_progress' },
    });
    expect(onUpdateTask).toHaveBeenCalledWith(task.id, {
      status: 'in_progress',
    });
    fireEvent.change(screen.getByDisplayValue('High'), {
      target: { value: 'urgent' },
    });
    expect(onUpdateTask).toHaveBeenCalledWith(task.id, { priority: 'urgent' });
    fireEvent.change(screen.getAllByDisplayValue('Ada Lovelace')[0], {
      target: { value: '' },
    });
    expect(onUpdateTask).toHaveBeenCalledWith(task.id, { assignee_id: null });
    fireEvent.change(screen.getAllByDisplayValue('Sprint 1')[0], {
      target: { value: '' },
    });
    expect(onUpdateTask).toHaveBeenCalledWith(task.id, { sprint_id: null });

    fireEvent.change(
      screen.getByPlaceholderText('Search title or description'),
      {
        target: { value: 'overdue' },
      }
    );
    expect(screen.queryByText('Implement coverage')).toBeNull();
    fireEvent.change(screen.getByDisplayValue('All statuses'), {
      target: { value: 'todo' },
    });
    expect(screen.getByText('No matching work')).toBeTruthy();
    fireEvent.change(screen.getByDisplayValue('To do'), {
      target: { value: 'all' },
    });
    fireEvent.change(screen.getByDisplayValue('All assignees'), {
      target: { value: 'unassigned' },
    });
    expect(screen.getByText('No matching work')).toBeTruthy();
  });

  it('renders workload capacity and forwards member actions', () => {
    const onAddMember = vi.fn();
    const onDeleteMember = vi.fn().mockResolvedValue(undefined);
    const onOpenTask = vi.fn();
    render(
      <WorkloadView
        members={[member, { ...secondMember, role: '', email: '' }]}
        tasks={tasks}
        dashboard={dashboard}
        onAddMember={onAddMember}
        onDeleteMember={onDeleteMember}
        onOpenTask={onOpenTask}
      />
    );

    fireEvent.click(screen.getByRole('button', { name: /Add member/ }));
    expect(onAddMember).toHaveBeenCalled();
    fireEvent.click(screen.getAllByText('Remove')[0]);
    expect(onDeleteMember).toHaveBeenCalledWith(member);
    fireEvent.click(screen.getByText('Implement coverage'));
    expect(onOpenTask).toHaveBeenCalledWith(task);
    expect(screen.getAllByText('Team member').length).toBeGreaterThan(0);
  });

  it('renders workload empty and zero-capacity variants', () => {
    const { rerender } = render(
      <WorkloadView
        members={[]}
        tasks={[]}
        dashboard={null}
        onAddMember={vi.fn()}
        onDeleteMember={vi.fn()}
        onOpenTask={vi.fn()}
      />
    );
    expect(screen.getByText('No team members')).toBeTruthy();

    rerender(
      <WorkloadView
        members={[{ ...member, weekly_capacity: 0 }]}
        tasks={[{ ...task, assignee_id: null }, overdueTask]}
        dashboard={null}
        onAddMember={vi.fn()}
        onDeleteMember={vi.fn()}
        onOpenTask={vi.fn()}
      />
    );
    expect(screen.getByText('0% of 0 pts')).toBeTruthy();
  });
});
