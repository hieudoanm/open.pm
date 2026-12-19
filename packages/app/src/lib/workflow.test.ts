import { describe, expect, it } from 'vitest';

import { makeTask, member } from '@/test/fixtures';

import {
  clamp,
  compareTasks,
  dateValue,
  formatDate,
  formatDateTime,
  initials,
  isOverdue,
  memberById,
  priorityLabel,
  priorityRank,
  priorityTone,
  progress,
  statusLabel,
  statusTone,
} from './workflow';

describe('workflow utilities', () => {
  it('formats known and unknown workflow labels', () => {
    expect(statusLabel('backlog')).toBe('Backlog');
    expect(statusLabel('in_progress')).toBe('In progress');
    expect(statusLabel('custom_state')).toBe('custom state');
    expect(priorityLabel('urgent')).toBe('Urgent');
    expect(priorityLabel('none')).toBe('No priority');
    expect(priorityLabel('custom')).toBe('custom');
    expect(priorityRank('urgent')).toBeGreaterThan(priorityRank('low'));
    expect(priorityRank('unknown')).toBe(0);
  });

  it('maps statuses and priorities to badge tones', () => {
    expect(statusTone('done')).toBe('badge-success');
    expect(statusTone('in_progress')).toBe('badge-warning');
    expect(statusTone('in_review')).toBe('badge-info');
    expect(statusTone('todo')).toBe('badge-primary');
    expect(statusTone('cancelled')).toBe('badge-error');
    expect(statusTone('backlog')).toBe('badge-neutral');
    expect(priorityTone('urgent')).toBe('badge-error');
    expect(priorityTone('high')).toBe('badge-warning');
    expect(priorityTone('medium')).toBe('badge-info');
    expect(priorityTone('low')).toBe('badge-neutral');
    expect(priorityTone('none')).toBe('badge-ghost');
  });

  it('formats valid and invalid dates', () => {
    expect(formatDate('2026-01-05')).toContain('Jan');
    expect(formatDate('2026-01-05T12:30:00Z')).toContain('Jan');
    expect(formatDate('not-a-date')).toBe('not-a-date');
    expect(formatDate(null)).toBe('No date');
    expect(formatDate(undefined)).toBe('No date');
    expect(formatDateTime('2026-01-05T12:30:00Z')).toContain('Jan');
    expect(formatDateTime('not-a-date')).toBe('not-a-date');
  });

  it('detects overdue open work only', () => {
    expect(isOverdue(makeTask({ due_date: '2000-01-01' }))).toBe(true);
    expect(isOverdue(makeTask({ due_date: '2999-01-01' }))).toBe(false);
    expect(isOverdue(makeTask({ due_date: null }))).toBe(false);
    expect(
      isOverdue(makeTask({ due_date: '2000-01-01', status: 'done' }))
    ).toBe(false);
    expect(
      isOverdue(makeTask({ due_date: '2000-01-01', status: 'cancelled' }))
    ).toBe(false);
  });

  it('calculates progress, initials and member lookup', () => {
    expect(progress({ task_count: 4, done_count: 1 })).toBe(25);
    expect(progress({ task_count: 0, done_count: 0 })).toBe(0);
    expect(initials('Ada Lovelace')).toBe('AL');
    expect(initials('  Ada   Byron Lovelace ')).toBe('AB');
    expect(initials('')).toBe('');
    expect(memberById([member], member.id)?.name).toBe('Ada Lovelace');
    expect(memberById([member], 'missing')).toBeUndefined();
    expect(memberById([member], null)).toBeUndefined();
  });

  it('orders tasks by position, priority and title', () => {
    const first = makeTask({ position: 0, priority: 'low', title: 'B' });
    const second = makeTask({ position: 1, priority: 'urgent', title: 'A' });
    expect(compareTasks(first, second)).toBeLessThan(0);
    expect(compareTasks(second, first)).toBeGreaterThan(0);
    expect(
      compareTasks(
        makeTask({ position: 0, priority: 'low', title: 'A' }),
        makeTask({ position: 0, priority: 'urgent', title: 'A' })
      )
    ).toBeGreaterThan(0);
    expect(
      compareTasks(
        makeTask({ position: 0, priority: 'high', title: 'A' }),
        makeTask({ position: 0, priority: 'high', title: 'B' })
      )
    ).toBeLessThan(0);
  });

  it('parses date values and clamps numbers', () => {
    expect(dateValue('2026-01-01')).toBe(Date.UTC(2026, 0, 1));
    expect(dateValue('2026-01-01T00:00:00Z')).toBe(Date.UTC(2026, 0, 1));
    expect(dateValue('invalid')).toBeNull();
    expect(dateValue(null)).toBeNull();
    expect(dateValue(undefined)).toBeNull();
    expect(clamp(120, 0, 100)).toBe(100);
    expect(clamp(-5, 0, 100)).toBe(0);
    expect(clamp(50, 0, 100)).toBe(50);
  });
});
