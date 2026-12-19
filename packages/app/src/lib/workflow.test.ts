import { describe, expect, it } from 'vitest';

import {
  clamp,
  formatDate,
  initials,
  priorityRank,
  progress,
  statusLabel,
} from './workflow';

describe('workflow utilities', () => {
  it('formats workflow metadata', () => {
    expect(statusLabel('in_progress')).toBe('In progress');
    expect(priorityRank('urgent')).toBeGreaterThan(priorityRank('low'));
    expect(initials('Ada Lovelace')).toBe('AL');
  });

  it('calculates bounded progress', () => {
    expect(progress({ task_count: 4, done_count: 1 })).toBe(25);
    expect(progress({ task_count: 0, done_count: 0 })).toBe(0);
    expect(clamp(120, 0, 100)).toBe(100);
  });

  it('formats date-only values in UTC', () => {
    expect(formatDate('2026-01-05')).toContain('Jan');
  });
});
