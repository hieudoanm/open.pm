'use client';

import { FormEvent, useCallback, useEffect, useState } from 'react';
import { PiPencilSimple, PiPlus, PiShieldCheck, PiTrash } from 'react-icons/pi';

import { api, patch, post, remove } from '@/lib/api';
import type { CreateUserInput, Member, UpdateUserInput, User } from '@/lib/types';

import { EmptyState, Field, Modal, PageHeader } from './ui';

function errorMessage(cause: unknown): string {
  return cause instanceof Error ? cause.message : 'User operation failed';
}

function roleBadge(role: string): string {
  if (role === 'admin') return 'badge-primary';
  if (role === 'member') return 'badge-secondary';
  return 'badge-ghost';
}

function UserFormModal({
  user,
  members,
  onSubmit,
  onClose,
}: {
  user?: User;
  members: Member[];
  onSubmit: (input: CreateUserInput | UpdateUserInput) => Promise<void>;
  onClose: () => void;
}) {
  const [form, setForm] = useState({
    name: user?.name ?? '',
    email: user?.email ?? '',
    password: '',
    role: user?.role ?? 'member',
    member_id: user?.member_id ?? '',
  });
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  async function submit(event: FormEvent) {
    event.preventDefault();
    setSubmitting(true);
    setError(null);
    try {
      const payload: CreateUserInput | UpdateUserInput = {
        name: form.name,
        email: form.email,
        role: form.role,
        member_id: form.member_id || null,
      };
      if (form.password) payload.password = form.password;
      if (!user) payload.password = form.password;
      await onSubmit(payload);
      onClose();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <Modal title={user ? `Edit ${user.name}` : 'Invite user'} onClose={onClose}>
      <form className="grid gap-4" onSubmit={submit}>
        <div className="grid gap-4 sm:grid-cols-2">
          <Field label="Name">
            <input
              className="input input-bordered"
              value={form.name}
              onChange={(event) => setForm({ ...form, name: event.target.value })}
              required
            />
          </Field>
          <Field label="Email">
            <input
              className="input input-bordered"
              type="email"
              value={form.email}
              onChange={(event) => setForm({ ...form, email: event.target.value })}
              required
            />
          </Field>
        </div>
        <div className="grid gap-4 sm:grid-cols-2">
          <Field label="Workspace role">
            <select
              className="select select-bordered"
              value={form.role}
              onChange={(event) => setForm({ ...form, role: event.target.value })}>
              <option value="admin">Admin — full control</option>
              <option value="member">Member — work items and comments</option>
              <option value="viewer">Viewer — read only</option>
            </select>
          </Field>
          <Field label="Linked team member">
            <select
              className="select select-bordered"
              value={form.member_id}
              onChange={(event) => setForm({ ...form, member_id: event.target.value })}>
              <option value="">No team member link</option>
              {members.map((member) => (
                <option key={member.id} value={member.id}>
                  {member.name}
                </option>
              ))}
            </select>
          </Field>
        </div>
        <Field label={user ? 'Reset password (optional)' : 'Password'}>
          <input
            className="input input-bordered"
            type="password"
            value={form.password}
            onChange={(event) => setForm({ ...form, password: event.target.value })}
            minLength={8}
            required={!user}
            autoComplete="new-password"
          />
        </Field>
        {error ? <p className="text-error text-sm">{error}</p> : null}
        <div className="flex justify-end gap-2">
          <button type="button" className="btn btn-ghost" onClick={onClose}>
            Cancel
          </button>
          <button className="btn btn-primary" disabled={submitting}>
            {submitting ? <span className="loading loading-spinner loading-sm" /> : null}
            {user ? 'Save user' : 'Create user'}
          </button>
        </div>
      </form>
    </Modal>
  );
}

export default function UsersView({
  members,
  currentUser,
}: {
  members: Member[];
  currentUser: User;
}) {
  const [users, setUsers] = useState<User[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [modal, setModal] = useState<{ user?: User } | null>(null);

  const load = useCallback(async () => {
    try {
      setUsers(await api<User[]>('/api/auth/users'));
      setError(null);
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    let cancelled = false;
    void Promise.resolve().then(() => {
      if (!cancelled) void load();
    });
    return () => {
      cancelled = true;
    };
  }, [load]);

  async function save(user: User | undefined, input: CreateUserInput | UpdateUserInput) {
    if (user) await patch(`/api/auth/users/${user.id}`, input);
    else await post('/api/auth/users', input);
    await load();
  }

  async function deleteUser(user: User) {
    if (!window.confirm(`Delete ${user.name}'s account? Their sessions will be revoked.`)) return;
    try {
      await remove(`/api/auth/users/${user.id}`);
      await load();
      setError(null);
    } catch (cause) {
      setError(errorMessage(cause));
    }
  }

  return (
    <div>
      <PageHeader
        eyebrow="Access control"
        title="Users and roles"
        description="Manage sign-in accounts, revoke access and link accounts to team members."
        actions={
          <button className="btn btn-primary" onClick={() => setModal({})}>
            <PiPlus /> Invite user
          </button>
        }
      />
      {error ? <div className="alert alert-error mb-4">{error}</div> : null}
      {loading ? (
        <div className="grid py-16 place-items-center">
          <span className="loading loading-spinner loading-lg" />
        </div>
      ) : !users.length ? (
        <EmptyState title="No users" body="Create the first workspace account." />
      ) : (
        <div className="card bg-base-100 overflow-hidden">
          <div className="overflow-x-auto">
            <table className="table">
              <thead>
                <tr>
                  <th>User</th>
                  <th>Role</th>
                  <th>Team member</th>
                  <th>Created</th>
                  <th className="text-right">Actions</th>
                </tr>
              </thead>
              <tbody>
                {users.map((user) => {
                  const member = members.find((item) => item.id === user.member_id);
                  return (
                    <tr key={user.id}>
                      <td>
                        <div className="flex items-center gap-3">
                          <span className="bg-base-300 grid size-9 place-items-center rounded-full text-xs font-bold">
                            {user.name.slice(0, 2).toUpperCase()}
                          </span>
                          <div>
                            <p className="font-medium">
                              {user.name}
                              {user.id === currentUser.id ? (
                                <span className="text-base-content/45 text-xs"> (you)</span>
                              ) : null}
                            </p>
                            <p className="text-base-content/50 text-xs">{user.email}</p>
                          </div>
                        </div>
                      </td>
                      <td>
                        <span className={`badge ${roleBadge(user.role)}`}>
                          <PiShieldCheck className="mr-1" /> {user.role}
                        </span>
                      </td>
                      <td>{member?.name ?? <span className="text-base-content/40">Not linked</span>}</td>
                      <td className="text-base-content/55 text-sm">
                        {new Date(user.created_at).toLocaleDateString()}
                      </td>
                      <td>
                        <div className="flex justify-end gap-1">
                          <button
                            className="btn btn-sm btn-ghost"
                            onClick={() => setModal({ user })}
                            aria-label={`Edit ${user.name}`}>
                            <PiPencilSimple /> Edit
                          </button>
                          <button
                            className="btn btn-sm btn-ghost text-error"
                            disabled={user.id === currentUser.id}
                            onClick={() => void deleteUser(user)}
                            aria-label={`Delete ${user.name}`}>
                            <PiTrash /> Delete
                          </button>
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </div>
      )}
      {modal ? (
        <UserFormModal
          key={modal.user?.id ?? 'new'}
          user={modal.user}
          members={members}
          onSubmit={(input) => save(modal.user, input)}
          onClose={() => setModal(null)}
        />
      ) : null}
    </div>
  );
}
