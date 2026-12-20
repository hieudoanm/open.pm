'use client';

import { FormEvent, useCallback, useEffect, useState } from 'react';

import { API_URL, api, post } from '@/lib/api';
import type { AuthStatus, LoginResponse } from '@/lib/types';

import WorkspaceApp from './WorkspaceApp';

function authError(cause: unknown): string {
  return cause instanceof Error ? cause.message : 'Authentication failed';
}

function OidcButton() {
  const [oidc, setOidc] = useState<{ enabled: boolean; label?: string } | null>(null);
  useEffect(() => {
    let cancelled = false;
    void api<{ enabled: boolean; label?: string }>('/api/auth/oidc/config')
      .then((config) => {
        if (!cancelled) setOidc(config);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);
  if (!oidc?.enabled) return null;
  return (
    <div className="mt-4">
      <div className="divider text-base-content/40 text-xs">or</div>
      <a className="btn btn-outline w-full" href={`${API_URL}/api/auth/oidc/login`}>
        Sign in with {oidc.label ?? 'SSO'}
      </a>
    </div>
  );
}

function CredentialsForm({
  mode,
  error,
  onSubmit,
}: {
  mode: 'setup' | 'login';
  error: string | null;
  onSubmit: (name: string, email: string, password: string) => Promise<void>;
}) {
  const [name, setName] = useState('');
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [submitting, setSubmitting] = useState(false);
  const isSetup = mode === 'setup';

  async function submit(event: FormEvent) {
    event.preventDefault();
    setSubmitting(true);
    try {
      await onSubmit(name, email, password);
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <div className="bg-base-200 grid min-h-screen place-items-center p-4">
      <div className="card bg-base-100 w-full max-w-md shadow-xl">
        <form className="card-body" onSubmit={submit}>
          <div className="mb-4 flex items-center gap-3">
            <span className="bg-primary text-primary-content grid size-11 place-items-center rounded-full font-bold">
              PM
            </span>
            <div>
              <h1 className="text-2xl font-semibold tracking-tight">OpenPM</h1>
              <p className="text-base-content/55 text-sm">
                {isSetup ? 'Create the administrator account' : 'Sign in to your workspace'}
              </p>
            </div>
          </div>
          {isSetup ? (
            <label className="form-control">
              <span className="label-text mb-1 text-sm font-medium">Your name</span>
              <input
                className="input input-bordered"
                value={name}
                onChange={(event) => setName(event.target.value)}
                autoComplete="name"
                required
              />
            </label>
          ) : null}
          <label className="form-control mt-3">
            <span className="label-text mb-1 text-sm font-medium">Email</span>
            <input
              className="input input-bordered"
              type="email"
              value={email}
              onChange={(event) => setEmail(event.target.value)}
              autoComplete="email"
              required
            />
          </label>
          <label className="form-control mt-3">
            <span className="label-text mb-1 text-sm font-medium">Password</span>
            <input
              className="input input-bordered"
              type="password"
              value={password}
              onChange={(event) => setPassword(event.target.value)}
              autoComplete={isSetup ? 'new-password' : 'current-password'}
              minLength={8}
              required
            />
          </label>
          {isSetup ? (
            <p className="text-base-content/50 mt-3 text-xs leading-5">
              This first account becomes an administrator and is also added to
              the team directory. Use at least 8 characters.
            </p>
          ) : null}
          {error ? <p className="text-error mt-3 text-sm">{error}</p> : null}
          <button className="btn btn-primary mt-5" disabled={submitting}>
            {submitting ? <span className="loading loading-spinner loading-sm" /> : null}
            {isSetup ? 'Create workspace account' : 'Sign in'}
          </button>
          {isSetup ? null : <OidcButton />}
        </form>
      </div>
    </div>
  );
}

export default function AuthGate() {
  const [status, setStatus] = useState<AuthStatus | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const loadStatus = useCallback(async () => {
    try {
      const next = await api<AuthStatus>('/api/auth/status');
      setStatus(next);
      setError(null);
    } catch (cause) {
      setError(authError(cause));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    let cancelled = false;
    void Promise.resolve().then(() => {
      if (!cancelled) void loadStatus();
    });
    return () => {
      cancelled = true;
    };
  }, [loadStatus]);

  async function authenticate(path: string, payload: unknown) {
    try {
      const response = await post<LoginResponse>(path, payload);
      setStatus({ initialized: true, authenticated: true, user: response.user });
      setError(null);
    } catch (cause) {
      setError(authError(cause));
    }
  }

  async function logout() {
    try {
      await post('/api/auth/logout', {});
    } finally {
      setStatus((current) =>
        current ? { ...current, authenticated: false, user: null } : current
      );
    }
  }

  if (loading) {
    return (
      <div className="bg-base-200 grid min-h-screen place-items-center">
        <div className="text-center">
          <span className="loading loading-spinner loading-lg" />
          <p className="text-base-content/55 mt-4 text-sm">Loading OpenPM…</p>
        </div>
      </div>
    );
  }

  if (!status) {
    return (
      <div className="bg-base-200 grid min-h-screen place-items-center p-4">
        <div className="alert alert-error max-w-xl">
          <div>
            <p className="font-semibold">OpenPM API unavailable</p>
            <p className="text-sm">{error}. Start it with <code>cargo run -p pm -- serve</code>.</p>
            <button className="btn btn-sm mt-3" onClick={() => void loadStatus()}>
              Retry
            </button>
          </div>
        </div>
      </div>
    );
  }

  if (!status.initialized) {
    return (
      <CredentialsForm
        mode="setup"
        error={error}
        onSubmit={(name, email, password) =>
          authenticate('/api/auth/setup', { name, email, password })
        }
      />
    );
  }

  if (!status.authenticated || !status.user) {
    return (
      <CredentialsForm
        mode="login"
        error={error}
        onSubmit={(_name, email, password) =>
          authenticate('/api/auth/login', { email, password })
        }
      />
    );
  }

  return <WorkspaceApp user={status.user} onLogout={logout} />;
}
