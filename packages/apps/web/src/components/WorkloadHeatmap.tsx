'use client';

import { useMemo } from 'react';

import type { Member, Task } from '@/lib/types';

const WEEKS = 8;

function mondayOf(date: Date) {
  const copy = new Date(date);
  const offset = (copy.getDay() + 6) % 7;
  copy.setDate(copy.getDate() - offset);
  copy.setHours(0, 0, 0, 0);
  return copy;
}

function weekKey(date: Date) {
  const month = `${date.getMonth() + 1}`.padStart(2, '0');
  const day = `${date.getDate()}`.padStart(2, '0');
  return `${date.getFullYear()}-${month}-${day}`;
}

export default function WorkloadHeatmap({
  members,
  tasks,
}: {
  members: Member[];
  tasks: Task[];
}) {
  const weeks = useMemo(() => {
    const first = mondayOf(new Date());
    return Array.from({ length: WEEKS }, (_, index) => {
      const day = new Date(first);
      day.setDate(first.getDate() + index * 7);
      return day;
    });
  }, []);

  // Commit each open task to the week of its due date; undated work lands in
  // the current week so the heatmap never hides load.
  const load = useMemo(() => {
    const map = new Map<string, Map<string, number>>();
    const firstKey = weekKey(weeks[0]);
    const lastKey = weekKey(weeks[WEEKS - 1]);
    for (const task of tasks) {
      if (
        !task.assignee_id ||
        task.status === 'done' ||
        task.status === 'cancelled'
      ) {
        continue;
      }
      let key = firstKey;
      if (task.due_date) {
        const due = mondayOf(new Date(`${task.due_date}T00:00:00`));
        const dueKey = weekKey(due);
        key = dueKey < firstKey ? firstKey : dueKey > lastKey ? lastKey : dueKey;
      }
      const memberWeeks = map.get(task.assignee_id) ?? new Map<string, number>();
      memberWeeks.set(key, (memberWeeks.get(key) ?? 0) + task.estimate);
      map.set(task.assignee_id, memberWeeks);
    }
    return map;
  }, [tasks, weeks]);

  if (!members.length) {
    return null;
  }

  return (
    <section className="card bg-base-100 mb-6" data-testid="workload-heatmap">
      <div className="card-body p-5">
        <h2 className="font-semibold">Committed load — next {WEEKS} weeks</h2>
        <p className="text-base-content/55 text-sm">
          Estimate points per member per week, against weekly capacity. Darker
          cells are closer to saturation; red means overcommitted.
        </p>
        <div className="mt-3 overflow-x-auto">
          <table className="table table-xs">
            <thead>
              <tr>
                <th className="min-w-32">Member</th>
                {weeks.map((week) => (
                  <th key={weekKey(week)} className="text-center font-normal">
                    {week.toLocaleDateString(undefined, {
                      month: 'short',
                      day: 'numeric',
                    })}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {members.map((member) => {
                const memberLoad = load.get(member.id);
                const capacity = member.weekly_capacity || 40;
                return (
                  <tr key={member.id}>
                    <td className="max-w-40 truncate font-medium">
                      {member.name}
                    </td>
                    {weeks.map((week) => {
                      const key = weekKey(week);
                      const points = memberLoad?.get(key) ?? 0;
                      const ratio = points / capacity;
                      const intensity = Math.min(1, ratio);
                      const background =
                        points === 0
                          ? 'transparent'
                          : ratio > 1
                            ? `rgba(220, 38, 38, ${0.25 + intensity * 0.4})`
                            : `rgba(37, 99, 235, ${0.12 + intensity * 0.5})`;
                      return (
                        <td
                          key={key}
                          className="text-center tabular-nums"
                          style={{ background }}
                          title={`${points} of ${capacity} pts`}
                        >
                          {points > 0 ? points : ''}
                        </td>
                      );
                    })}
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>
    </section>
  );
}
