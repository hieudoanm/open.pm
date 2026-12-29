'use client';

import { useMemo, useState } from 'react';
import { PiCaretLeft, PiCaretRight, PiFlag } from 'react-icons/pi';

import type { Milestone, Project, Task } from '@/lib/types';

function sameDay(a: Date, b: Date) {
  return (
    a.getFullYear() === b.getFullYear() &&
    a.getMonth() === b.getMonth() &&
    a.getDate() === b.getDate()
  );
}

export default function CalendarView({
  tasks,
  milestones,
  projects,
  onOpenTask,
}: {
  tasks: Task[];
  milestones: Milestone[];
  projects: Project[];
  onOpenTask: (taskId: string) => void;
}) {
  const [cursor, setCursor] = useState(() => {
    const now = new Date();
    return new Date(now.getFullYear(), now.getMonth(), 1);
  });

  const weeks = useMemo(() => {
    const first = new Date(cursor);
    const startOffset = (first.getDay() + 6) % 7; // Monday-first
    const gridStart = new Date(first);
    gridStart.setDate(first.getDate() - startOffset);
    const days: Date[] = [];
    for (let index = 0; index < 42; index += 1) {
      const day = new Date(gridStart);
      day.setDate(gridStart.getDate() + index);
      days.push(day);
    }
    const rows: Date[][] = [];
    for (let index = 0; index < days.length; index += 7) {
      rows.push(days.slice(index, index + 7));
    }
    return rows;
  }, [cursor]);

  const tasksByDay = useMemo(() => {
    const map = new Map<string, Task[]>();
    for (const task of tasks) {
      if (!task.due_date) {
        continue;
      }
      const list = map.get(task.due_date) ?? [];
      list.push(task);
      map.set(task.due_date, list);
    }
    return map;
  }, [tasks]);

  const milestonesByDay = useMemo(() => {
    const map = new Map<string, Milestone[]>();
    for (const milestone of milestones) {
      const list = map.get(milestone.date) ?? [];
      list.push(milestone);
      map.set(milestone.date, list);
    }
    return map;
  }, [milestones]);

  function keyFor(day: Date) {
    const month = `${day.getMonth() + 1}`.padStart(2, '0');
    const date = `${day.getDate()}`.padStart(2, '0');
    return `${day.getFullYear()}-${month}-${date}`;
  }

  function shift(months: number) {
    setCursor((current) => {
      const next = new Date(current);
      next.setMonth(current.getMonth() + months);
      return next;
    });
  }

  const monthLabel = cursor.toLocaleDateString(undefined, {
    month: 'long',
    year: 'numeric',
  });
  const today = new Date();

  return (
    <section className="space-y-3" data-testid="calendar-view">
      <div className="flex items-center gap-2">
        <button
          type="button"
          className="btn btn-ghost btn-sm btn-square"
          onClick={() => shift(-1)}
          aria-label="Previous month"
        >
          <PiCaretLeft />
        </button>
        <h2 className="min-w-40 text-center text-lg font-semibold">
          {monthLabel}
        </h2>
        <button
          type="button"
          className="btn btn-ghost btn-sm btn-square"
          onClick={() => shift(1)}
          aria-label="Next month"
        >
          <PiCaretRight />
        </button>
        <button
          type="button"
          className="btn btn-ghost btn-sm"
          onClick={() => {
            const now = new Date();
            setCursor(new Date(now.getFullYear(), now.getMonth(), 1));
          }}
        >
          Today
        </button>
      </div>
      <div className="grid grid-cols-7 gap-px overflow-hidden rounded-box border border-base-300 bg-base-300 text-sm">
        {['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'].map((day) => (
          <div
            key={day}
            className="bg-base-200 px-2 py-1 text-center text-xs font-semibold uppercase tracking-wide opacity-70"
          >
            {day}
          </div>
        ))}
        {weeks.flat().map((day) => {
          const key = keyFor(day);
          const inMonth = day.getMonth() === cursor.getMonth();
          const dayTasks = tasksByDay.get(key) ?? [];
          const dayMilestones = milestonesByDay.get(key) ?? [];
          return (
            <div
              key={key}
              className={`min-h-24 bg-base-100 p-1.5 ${
                inMonth ? '' : 'opacity-40'
              } ${sameDay(day, today) ? 'ring-2 ring-inset ring-primary' : ''}`}
            >
              <div className="mb-1 text-xs font-semibold opacity-70">
                {day.getDate()}
              </div>
              <div className="space-y-1">
                {dayMilestones.map((milestone) => (
                  <div
                    key={milestone.id}
                    className="flex items-center gap-1 truncate rounded bg-warning/20 px-1 py-0.5 text-xs"
                    title={milestone.name}
                  >
                    <PiFlag className="shrink-0" /> {milestone.name}
                  </div>
                ))}
                {dayTasks.slice(0, 3).map((task) => {
                  const project = projects.find(
                    (item) => item.id === task.project_id
                  );
                  return (
                    <button
                      key={task.id}
                      type="button"
                      className={`block w-full truncate rounded px-1 py-0.5 text-left text-xs hover:bg-base-200 ${
                        task.status === 'release'
                          ? 'line-through opacity-50'
                          : ''
                      }`}
                      style={{
                        borderLeft: `3px solid ${project?.color ?? '#999'}`,
                      }}
                      title={task.title}
                      onClick={() => onOpenTask(task.id)}
                    >
                      {task.title}
                    </button>
                  );
                })}
                {dayTasks.length > 3 && (
                  <div className="text-xs opacity-60">
                    +{dayTasks.length - 3} more
                  </div>
                )}
              </div>
            </div>
          );
        })}
      </div>
    </section>
  );
}
