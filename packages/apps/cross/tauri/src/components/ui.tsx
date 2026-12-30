import type { ReactNode } from 'react';
import { PiWarningCircle } from 'react-icons/pi';

import {
  initials,
  priorityLabel,
  priorityTone,
  statusLabel,
  statusTone,
} from '@/lib/workflow';
import type { Member } from '@/lib/types';

export function Avatar({
  member,
  size = 'size-7',
}: {
  member?: Member;
  size?: string;
}) {
  if (!member) {
    return (
      <div
        className={`${size} border-base-content/25 text-base-content/45 grid shrink-0 place-items-center rounded-full border border-dashed text-[10px]`}>
        —
      </div>
    );
  }
  return (
    <div
      className={`${size} grid shrink-0 place-items-center rounded-full text-[10px] font-semibold text-white`}
      style={{ backgroundColor: member.avatar_color }}
      title={member.name}>
      {initials(member.name)}
    </div>
  );
}

export function StatusBadge({ status }: { status: string }) {
  return (
    <span className={`badge badge-sm whitespace-nowrap ${statusTone(status)}`}>
      {statusLabel(status)}
    </span>
  );
}

export function PriorityBadge({ priority }: { priority: string }) {
  return (
    <span
      className={`badge badge-sm whitespace-nowrap ${priorityTone(priority)}`}>
      {priorityLabel(priority)}
    </span>
  );
}

export function EmptyState({
  title,
  body,
  action,
}: {
  title: string;
  body: string;
  action?: ReactNode;
}) {
  return (
    <div className="rounded-box border-base-content/20 bg-base-100 grid place-items-center border border-dashed px-6 py-14 text-center">
      <div className="max-w-md">
        <PiWarningCircle className="text-base-content/35 mx-auto mb-3 size-8" />
        <h3 className="text-lg font-semibold">{title}</h3>
        <p className="text-base-content/60 mt-1 text-sm">{body}</p>
        {action ? <div className="mt-5">{action}</div> : null}
      </div>
    </div>
  );
}

export function Modal({
  title,
  children,
  onClose,
  wide = false,
}: {
  title: string;
  children: ReactNode;
  onClose: () => void;
  wide?: boolean;
}) {
  return (
    <div
      className="fixed inset-0 z-50 overflow-y-auto bg-black/45 p-4 backdrop-blur-sm"
      role="dialog"
      aria-modal="true">
      <button
        className="fixed inset-0 cursor-default"
        aria-label="Close dialog"
        onClick={onClose}
      />
      <div
        className={`card bg-base-100 relative mx-auto mt-10 shadow-2xl ${wide ? 'max-w-4xl' : 'max-w-2xl'}`}>
        <div className="card-body">
          <div className="mb-4 flex items-center justify-between gap-4">
            <h2 className="text-xl font-semibold">{title}</h2>
            <button
              type="button"
              className="btn btn-sm btn-circle btn-ghost"
              onClick={onClose}
              aria-label="Close">
              ×
            </button>
          </div>
          {children}
        </div>
      </div>
    </div>
  );
}

export function Field({
  label,
  children,
}: {
  label: string;
  children: ReactNode;
}) {
  return (
    <label className="form-control w-full">
      <span className="label-text text-base-content/65 mb-1 text-xs font-medium">
        {label}
      </span>
      {children}
    </label>
  );
}

export function PageHeader({
  eyebrow,
  title,
  description,
  actions,
}: {
  eyebrow: string;
  title: string;
  description: string;
  actions?: ReactNode;
}) {
  return (
    <div className="mb-6 flex flex-wrap items-end justify-between gap-4">
      <div>
        <p className="text-base-content/50 text-xs font-semibold tracking-[0.18em] uppercase">
          {eyebrow}
        </p>
        <h1 className="mt-1 text-2xl font-semibold tracking-tight lg:text-3xl">
          {title}
        </h1>
        <p className="text-base-content/60 mt-1 max-w-2xl text-sm">
          {description}
        </p>
      </div>
      {actions ? <div className="flex flex-wrap gap-2">{actions}</div> : null}
    </div>
  );
}
