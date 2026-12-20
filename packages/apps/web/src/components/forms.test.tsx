import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import {
  label,
  member,
  project,
  secondLabel,
  secondMember,
  secondProject,
  sprint,
  task,
} from '@/test/fixtures';

import {
  MemberFormModal,
  ProjectFormModal,
  SprintFormModal,
  TaskFormModal,
} from './forms';

describe('form modals', () => {
  it('edits a work item through every task field', async () => {
    const onSubmit = vi.fn().mockResolvedValue(undefined);
    const onClose = vi.fn();
    render(
      <TaskFormModal
        task={task}
        projects={[project, secondProject]}
        sprints={[
          sprint,
          { ...sprint, id: 's2', project_id: secondProject.id },
        ]}
        members={[member, secondMember]}
        labels={[label, secondLabel]}
        onSubmit={onSubmit}
        onClose={onClose}
      />
    );

    fireEvent.change(screen.getByLabelText('Title'), {
      target: { value: 'Updated coverage' },
    });
    fireEvent.change(screen.getByLabelText('Project'), {
      target: { value: secondProject.id },
    });
    fireEvent.change(screen.getByLabelText('Description'), {
      target: { value: 'New description' },
    });
    fireEvent.change(screen.getByLabelText('Status'), {
      target: { value: 'in_review' },
    });
    fireEvent.change(screen.getByLabelText('Priority'), {
      target: { value: 'urgent' },
    });
    fireEvent.change(screen.getByLabelText('Type'), {
      target: { value: 'bug' },
    });
    fireEvent.change(screen.getByLabelText('Estimate'), {
      target: { value: '7.5' },
    });
    fireEvent.change(screen.getByLabelText('Assignee'), {
      target: { value: secondMember.id },
    });
    expect(screen.getByLabelText('Sprint')).toHaveProperty('value', '');
    fireEvent.change(screen.getByLabelText('Start date'), {
      target: { value: '2026-01-02' },
    });
    fireEvent.change(screen.getByLabelText('Due date'), {
      target: { value: '2026-01-09' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Backend' }));
    fireEvent.click(screen.getByRole('button', { name: 'UX' }));
    fireEvent.click(screen.getByRole('button', { name: 'UX' }));
    fireEvent.click(screen.getByRole('button', { name: 'Save changes' }));

    await waitFor(() => expect(onSubmit).toHaveBeenCalled());
    expect(onSubmit).toHaveBeenCalledWith(
      expect.objectContaining({
        project_id: secondProject.id,
        title: 'Updated coverage',
        description: 'New description',
        status: 'in_review',
        priority: 'urgent',
        kind: 'bug',
        sprint_id: null,
        assignee_id: secondMember.id,
        estimate: 7.5,
        start_date: '2026-01-02',
        due_date: '2026-01-09',
        labels: [],
      })
    );
    await waitFor(() => expect(onClose).toHaveBeenCalled());
  });

  it('creates a work item with defaults and displays save failures', async () => {
    const onSubmit = vi.fn().mockRejectedValue(new Error('task save failed'));
    render(
      <TaskFormModal
        defaultProjectId={project.id}
        projects={[project]}
        sprints={[sprint]}
        members={[member]}
        labels={[label]}
        onSubmit={onSubmit}
        onClose={vi.fn()}
      />
    );

    fireEvent.change(screen.getByLabelText('Title'), {
      target: { value: 'New task' },
    });
    fireEvent.change(screen.getByLabelText('Sprint'), {
      target: { value: sprint.id },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Create work item' }));

    await screen.findByText('task save failed');
    expect(onSubmit).toHaveBeenCalledWith(
      expect.objectContaining({
        project_id: project.id,
        sprint_id: sprint.id,
        status: 'todo',
      })
    );
  });

  it('edits a project through all project fields', async () => {
    const onSubmit = vi.fn().mockResolvedValue(undefined);
    const onClose = vi.fn();
    render(
      <ProjectFormModal
        project={project}
        members={[member, secondMember]}
        onSubmit={onSubmit}
        onClose={onClose}
      />
    );

    fireEvent.change(screen.getByLabelText('Key'), {
      target: { value: 'corex' },
    });
    fireEvent.change(screen.getByLabelText('Name'), {
      target: { value: 'Core X' },
    });
    fireEvent.change(screen.getByLabelText('Description'), {
      target: { value: 'Updated project' },
    });
    fireEvent.change(screen.getByLabelText('Status'), {
      target: { value: 'on_hold' },
    });
    fireEvent.change(screen.getByLabelText('Lead'), {
      target: { value: secondMember.id },
    });
    fireEvent.change(screen.getByLabelText('Start date'), {
      target: { value: '2026-02-01' },
    });
    fireEvent.change(screen.getByLabelText('Due date'), {
      target: { value: '2026-02-28' },
    });
    fireEvent.click(screen.getByLabelText('Use #16a34a'));
    fireEvent.click(screen.getByRole('button', { name: 'Save project' }));

    await waitFor(() => expect(onClose).toHaveBeenCalled());
    expect(onSubmit).toHaveBeenCalledWith({
      key: 'COREX',
      name: 'Core X',
      description: 'Updated project',
      status: 'on_hold',
      lead_id: secondMember.id,
      color: '#16a34a',
      start_date: '2026-02-01',
      due_date: '2026-02-28',
      workflow_rules: {
        block_done_with_open_blockers: false,
        require_assignee_to_start: false,
      },
    });
  });

  it('creates a project and surfaces project errors', async () => {
    const onSubmit = vi.fn().mockRejectedValue('plain failure');
    render(
      <ProjectFormModal members={[]} onSubmit={onSubmit} onClose={vi.fn()} />
    );

    fireEvent.change(screen.getByLabelText('Key'), {
      target: { value: 'new' },
    });
    fireEvent.change(screen.getByLabelText('Name'), {
      target: { value: 'New' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Create project' }));

    await screen.findByText('Save failed');
    expect(onSubmit).toHaveBeenCalledWith(
      expect.objectContaining({ key: 'NEW', lead_id: null })
    );
  });

  it('adds a member through all member fields', async () => {
    const onSubmit = vi.fn().mockResolvedValue(undefined);
    const onClose = vi.fn();
    render(<MemberFormModal onSubmit={onSubmit} onClose={onClose} />);

    fireEvent.change(screen.getByLabelText('Name'), {
      target: { value: 'Katherine Johnson' },
    });
    fireEvent.change(screen.getByLabelText('Email'), {
      target: { value: 'katherine@example.com' },
    });
    fireEvent.change(screen.getByLabelText('Role'), {
      target: { value: 'Engineer' },
    });
    fireEvent.change(screen.getByLabelText('Weekly capacity (points)'), {
      target: { value: '24' },
    });
    fireEvent.click(screen.getByLabelText('Use #7c3aed'));
    fireEvent.click(screen.getByRole('button', { name: 'Add member' }));

    await waitFor(() => expect(onClose).toHaveBeenCalled());
    expect(onSubmit).toHaveBeenCalledWith({
      name: 'Katherine Johnson',
      email: 'katherine@example.com',
      role: 'Engineer',
      avatar_color: '#7c3aed',
      weekly_capacity: 24,
    });
  });

  it('shows member submission failures', async () => {
    const onSubmit = vi.fn().mockRejectedValue(new Error('member failed'));
    render(<MemberFormModal onSubmit={onSubmit} onClose={vi.fn()} />);
    fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'A' } });
    fireEvent.click(screen.getByRole('button', { name: 'Add member' }));
    await screen.findByText('member failed');
  });

  it('edits a sprint through all sprint fields', async () => {
    const onSubmit = vi.fn().mockResolvedValue(undefined);
    const onClose = vi.fn();
    render(
      <SprintFormModal
        sprint={sprint}
        projects={[project, secondProject]}
        onSubmit={onSubmit}
        onClose={onClose}
      />
    );

    fireEvent.change(screen.getByLabelText('Project'), {
      target: { value: secondProject.id },
    });
    fireEvent.change(screen.getByLabelText('Name'), {
      target: { value: 'Sprint X' },
    });
    fireEvent.change(screen.getByLabelText('Goal'), {
      target: { value: 'Ship it' },
    });
    fireEvent.change(screen.getByLabelText('Status'), {
      target: { value: 'completed' },
    });
    fireEvent.change(screen.getByLabelText('Start'), {
      target: { value: '2026-03-01' },
    });
    fireEvent.change(screen.getByLabelText('End'), {
      target: { value: '2026-03-14' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Save sprint' }));

    await waitFor(() => expect(onClose).toHaveBeenCalled());
    expect(onSubmit).toHaveBeenCalledWith({
      project_id: secondProject.id,
      name: 'Sprint X',
      goal: 'Ship it',
      status: 'completed',
      start_date: '2026-03-01',
      end_date: '2026-03-14',
    });
  });

  it('creates a sprint and displays sprint errors', async () => {
    const onSubmit = vi.fn().mockRejectedValue(new Error('sprint failed'));
    render(
      <SprintFormModal
        projects={[project]}
        defaultProjectId={project.id}
        onSubmit={onSubmit}
        onClose={vi.fn()}
      />
    );
    fireEvent.change(screen.getByLabelText('Name'), {
      target: { value: 'Sprint 2' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Create sprint' }));
    await screen.findByText('sprint failed');
  });
});
