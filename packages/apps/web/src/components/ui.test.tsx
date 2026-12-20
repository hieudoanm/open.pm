import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import { member } from '@/test/fixtures';

import {
  Avatar,
  EmptyState,
  Field,
  Modal,
  PageHeader,
  PriorityBadge,
  StatusBadge,
} from './ui';

describe('shared UI primitives', () => {
  it('renders occupied and empty avatars', () => {
    const { rerender } = render(<Avatar member={member} />);
    expect(screen.getByTitle('Ada Lovelace').textContent).toBe('AL');

    rerender(<Avatar member={undefined} size="size-9" />);
    expect(screen.getByText('—')).toBeTruthy();
  });

  it('renders workflow badges', () => {
    render(
      <>
        <StatusBadge status="in_progress" />
        <PriorityBadge priority="urgent" />
      </>
    );
    expect(screen.getByText('In progress')).toBeTruthy();
    expect(screen.getByText('Urgent')).toBeTruthy();
  });

  it('renders empty states with and without actions', () => {
    const { rerender } = render(
      <EmptyState title="Empty" body="Nothing here" />
    );
    expect(screen.getByText('Empty')).toBeTruthy();
    expect(screen.queryByText('Retry')).toBeNull();

    rerender(
      <EmptyState
        title="Empty"
        body="Nothing here"
        action={<button>Retry</button>}
      />
    );
    expect(screen.getByRole('button', { name: 'Retry' })).toBeTruthy();
  });

  it('renders modals and forwards close interactions', () => {
    const onClose = vi.fn();
    render(
      <Modal title="Dialog" onClose={onClose} wide>
        <p>Modal body</p>
      </Modal>
    );
    expect(screen.getByRole('dialog')).toBeTruthy();
    expect(screen.getByText('Modal body')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: 'Close' }));
    expect(onClose).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole('button', { name: 'Close dialog' }));
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it('renders fields and page headers with optional actions', () => {
    const { rerender } = render(
      <>
        <Field label="Name">
          <input aria-label="Name input" />
        </Field>
        <PageHeader eyebrow="Eyebrow" title="Title" description="Description" />
      </>
    );
    expect(screen.getByText('Name')).toBeTruthy();
    expect(screen.getByLabelText('Name input')).toBeTruthy();
    expect(screen.getByText('Eyebrow')).toBeTruthy();
    expect(screen.queryByText('Header action')).toBeNull();

    rerender(
      <PageHeader
        eyebrow="Eyebrow"
        title="Title"
        description="Description"
        actions={<button>Header action</button>}
      />
    );
    expect(screen.getByRole('button', { name: 'Header action' })).toBeTruthy();
  });
});
