'use client';

import { useEffect, useRef, useState } from 'react';
import { PiBell, PiCheckCircle, PiCircle } from 'react-icons/pi';

import { api, post } from '@/lib/api';
import type { Member, NotificationFeed, User } from '@/lib/types';

export default function NotificationsMenu({
  user,
  onOpenTask,
  canSee,
}: {
  user: User;
  members: Member[];
  onOpenTask: (taskId: string) => void;
  canSee: boolean;
}) {
  const [open, setOpen] = useState(false);
  const [feed, setFeed] = useState<NotificationFeed | null>(null);
  const container = useRef<HTMLDivElement>(null);

  const memberId = user.member_id;

  async function load() {
    if (!memberId) return;
    try {
      setFeed(await api<NotificationFeed>('/api/notifications'));
    } catch {
      // The menu is auxiliary chrome; failures surface nowhere loudly.
    }
  }

  useEffect(() => {
    if (!canSee) return;
    const frame = window.requestAnimationFrame(() => {
      void load();
    });
    const interval = window.setInterval(() => void load(), 30_000);
    return () => {
      window.cancelAnimationFrame(frame);
      window.clearInterval(interval);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [memberId, canSee]);

  useEffect(() => {
    if (!open) return;
    function close(event: MouseEvent) {
      if (!container.current?.contains(event.target as Node)) setOpen(false);
    }
    window.addEventListener('mousedown', close);
    return () => window.removeEventListener('mousedown', close);
  }, [open]);

  if (!canSee) return null;

  const unread = feed?.unread_count ?? 0;

  async function openNotification(notificationId: string, taskId: string | null) {
    try {
      await post(`/api/notifications/${notificationId}/read`, {});
    } catch {
      // Read state is best-effort; opening the task still works.
    }
    void load();
    if (taskId) {
      setOpen(false);
      onOpenTask(taskId);
    }
  }

  return (
    <div className="relative" ref={container}>
      <button
        className="btn btn-sm btn-circle btn-ghost relative"
        aria-label={`Notifications${unread ? ` (${unread} unread)` : ''}`}
        onClick={() => {
          setOpen((value) => !value);
          void load();
        }}>
        <PiBell className="size-4" />
        {unread ? (
          <span className="badge badge-error badge-xs absolute -top-1 -right-1 px-1 tabular-nums">
            {unread > 9 ? '9+' : unread}
          </span>
        ) : null}
      </button>
      {open ? (
        <div className="rounded-box border-base-300 bg-base-100 absolute right-0 z-50 mt-2 w-96 max-w-[90vw] border shadow-xl">
          <div className="border-base-300 flex items-center justify-between border-b px-4 py-3">
            <h2 className="text-sm font-semibold">Notifications</h2>
            {unread ? (
              <button
                className="btn btn-xs btn-ghost"
                onClick={() => {
                  void post('/api/notifications/read-all', {}).then(() => load());
                }}>
                Mark all read
              </button>
            ) : null}
          </div>
          <div className="max-h-96 overflow-y-auto">
            {!feed?.notifications.length ? (
              <p className="text-base-content/45 px-4 py-6 text-sm">
                {user.member_id ? 'Nothing to review yet.' : 'Link your account to a member to receive notifications.'}
              </p>
            ) : null}
            {feed?.notifications.map((notification) => (
              <button
                key={notification.id}
                className={`flex w-full items-start gap-3 px-4 py-3 text-left transition hover:bg-base-200 ${
                  notification.read_at ? 'opacity-60' : ''
                }`}
                onClick={() =>
                  void openNotification(notification.id, notification.task_id)
                }>
                <span className="mt-0.5 shrink-0 text-primary">
                  {notification.read_at ? <PiCheckCircle /> : <PiCircle />}
                </span>
                <span className="min-w-0">
                  <span className="block truncate text-sm">{notification.message}</span>
                  <span className="text-base-content/40 text-xs capitalize">
                    {notification.kind} ·{' '}
                    {new Date(notification.created_at).toLocaleString(undefined, {
                      month: 'short',
                      day: 'numeric',
                      hour: '2-digit',
                      minute: '2-digit',
                    })}
                  </span>
                </span>
              </button>
            ))}
          </div>
        </div>
      ) : null}
    </div>
  );
}
