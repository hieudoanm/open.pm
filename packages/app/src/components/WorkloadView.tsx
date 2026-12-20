import { PiPlus, PiTrash, PiUserPlus } from 'react-icons/pi';

import type { Dashboard, Member, Task } from '@/lib/types';
import { clamp, formatDate, isOverdue } from '@/lib/workflow';

import { Avatar, EmptyState, PageHeader, PriorityBadge } from './ui';
import WorkloadHeatmap from './WorkloadHeatmap';

export default function WorkloadView({
  members,
  tasks,
  dashboard,
  onAddMember,
  onDeleteMember,
  onOpenTask,
  canAdmin = true,
}: {
  members: Member[];
  tasks: Task[];
  dashboard: Dashboard | null;
  onAddMember: () => void;
  onDeleteMember: (member: Member) => Promise<void>;
  onOpenTask: (task: Task) => void;
  canAdmin?: boolean;
}) {
  return (
    <div>
      <PageHeader
        eyebrow="Team"
        title="Capacity and workload"
        description="Balance assignment load, expose overdue commitments and keep ownership visible."
        actions={
          canAdmin ? (
            <button className="btn btn-primary" onClick={onAddMember}>
              <PiUserPlus /> Add member
            </button>
          ) : null
        }
      />
      <WorkloadHeatmap members={members} tasks={tasks} />
      {!members.length ? (
        <EmptyState
          title="No team members"
          body="Add people before assigning work and reviewing capacity."
          action={
            canAdmin ? (
              <button className="btn btn-primary" onClick={onAddMember}>
                <PiPlus /> Add member
              </button>
            ) : null
          }
        />
      ) : (
        <div className="grid gap-4 xl:grid-cols-2">
          {members.map((member) => {
            const summary = dashboard?.workload.find(
              (item) => item.member.id === member.id
            );
            const assigned = tasks.filter(
              (task) =>
                task.assignee_id === member.id && task.status !== 'cancelled'
            );
            const openPoints =
              summary?.open_points ??
              assigned.reduce((sum, task) => sum + task.estimate, 0);
            const utilization = member.weekly_capacity
              ? clamp(
                  Math.round((openPoints / member.weekly_capacity) * 100),
                  0,
                  140
                )
              : 0;
            const overcommitted = utilization > 100;
            return (
              <article key={member.id} className="card bg-base-100">
                <div className="card-body p-5">
                  <div className="flex items-start justify-between gap-3">
                    <div className="flex items-center gap-3">
                      <Avatar member={member} size="size-11" />
                      <div>
                        <h2 className="font-semibold">{member.name}</h2>
                        <p className="text-base-content/55 text-sm">
                          {member.role || member.email || 'Team member'}
                        </p>
                      </div>
                    </div>
                    {canAdmin ? (
                      <button
                        className="btn btn-sm btn-ghost text-error"
                        onClick={() => void onDeleteMember(member)}>
                        <PiTrash /> Remove
                      </button>
                    ) : null}
                  </div>
                  <div className="mt-5 grid grid-cols-4 gap-3 text-center">
                    <div>
                      <p className="text-xl font-semibold tabular-nums">
                        {summary?.assigned_count ?? assigned.length}
                      </p>
                      <p className="text-base-content/45 text-xs">assigned</p>
                    </div>
                    <div>
                      <p className="text-xl font-semibold tabular-nums">
                        {summary?.in_progress_count ?? 0}
                      </p>
                      <p className="text-base-content/45 text-xs">active</p>
                    </div>
                    <div>
                      <p className="text-xl font-semibold tabular-nums">
                        {openPoints}
                      </p>
                      <p className="text-base-content/45 text-xs">open pts</p>
                    </div>
                    <div>
                      <p
                        className={`text-xl font-semibold tabular-nums ${summary?.overdue_count ? 'text-error' : ''}`}>
                        {summary?.overdue_count ?? 0}
                      </p>
                      <p className="text-base-content/45 text-xs">overdue</p>
                    </div>
                  </div>
                  <div className="mt-4">
                    <div className="text-base-content/50 flex justify-between text-xs">
                      <span>Capacity load</span>
                      <span>
                        {utilization}% of {member.weekly_capacity} pts
                        {overcommitted ? (
                          <span className="badge badge-error badge-xs ml-2">
                            overcommitted
                          </span>
                        ) : utilization > 80 ? (
                          <span className="badge badge-warning badge-xs ml-2">
                            near capacity
                          </span>
                        ) : null}
                      </span>
                    </div>
                    <progress
                      className={`progress mt-2 w-full ${utilization > 100 ? 'progress-error' : utilization > 80 ? 'progress-warning' : 'progress-success'}`}
                      value={Math.min(utilization, 100)}
                      max="100"
                    />
                  </div>
                  <div className="border-base-200 mt-4 space-y-2 border-t pt-4">
                    {assigned.slice(0, 4).map((task) => (
                      <button
                        key={task.id}
                        className="rounded-box hover:bg-base-200 flex w-full items-center justify-between gap-3 p-2 text-left"
                        onClick={() => onOpenTask(task)}>
                        <div className="min-w-0">
                          <p className="truncate text-sm font-medium">
                            {task.title}
                          </p>
                          <p
                            className={`text-xs ${isOverdue(task) ? 'text-error' : 'text-base-content/45'}`}>
                            Due {formatDate(task.due_date)}
                          </p>
                        </div>
                        <PriorityBadge priority={task.priority} />
                      </button>
                    ))}
                    {!assigned.length ? (
                      <p className="text-base-content/45 text-sm">
                        No assigned work.
                      </p>
                    ) : null}
                  </div>
                </div>
              </article>
            );
          })}
        </div>
      )}
    </div>
  );
}
