'use client';

import { useEffect, useState } from 'react';

import { heartbeatPresence, listPresence } from '@/lib/api';
import type { PresenceEntry } from '@/lib/types';

const INTERVAL_MS = 20_000;

/// Heartbeats the current view every 20 seconds and renders the other users
/// looking at the same view. Entirely inert when the server is unreachable —
/// presence is ambient, never blocking.
export default function PresenceAvatars({
  view,
  currentUserId,
}: {
  view: string;
  currentUserId: string;
}) {
  const [entries, setEntries] = useState<PresenceEntry[]>([]);

  useEffect(() => {
    let cancelled = false;
    const tick = () => {
      heartbeatPresence(view).catch(() => undefined);
      listPresence(view)
        .then((items) => {
          if (!cancelled) setEntries(items);
        })
        .catch(() => undefined);
    };
    const frame = window.requestAnimationFrame(tick);
    const interval = window.setInterval(tick, INTERVAL_MS);
    return () => {
      cancelled = true;
      window.cancelAnimationFrame(frame);
      window.clearInterval(interval);
    };
  }, [view]);

  const others = entries.filter((entry) => entry.user_id !== currentUserId);
  if (!others.length) return null;

  return (
    <div
      className="flex items-center -space-x-2"
      title={`${others.map((entry) => entry.user_name).join(', ')} viewing`}
      data-testid="presence-avatars">
      {others.slice(0, 5).map((entry) => (
        <span
          key={entry.user_id}
          className="bg-primary text-primary-content ring-base-100 grid size-7 place-items-center rounded-full text-xs font-bold ring-2">
          {entry.user_name
            .split(' ')
            .map((part) => part[0])
            .join('')
            .slice(0, 2)
            .toUpperCase()}
        </span>
      ))}
      {others.length > 5 ? (
        <span className="bg-base-300 ring-base-100 grid size-7 place-items-center rounded-full text-xs ring-2">
          +{others.length - 5}
        </span>
      ) : null}
    </div>
  );
}
