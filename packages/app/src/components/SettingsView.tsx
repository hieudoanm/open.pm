'use client';

import { ChangeEvent, FormEvent, useEffect, useState } from 'react';
import {
  PiCopy,
  PiDownloadSimple,
  PiKey,
  PiPaperPlaneTilt,
  PiShieldCheck,
  PiTrash,
  PiUploadSimple,
  PiWebhooksLogo,
} from 'react-icons/pi';

import { api, patch, post, remove } from '@/lib/api';
import type {
  ApiToken,
  AuthEvent,
  CreatedApiToken,
  Webhook,
  WebhookDelivery,
} from '@/lib/types';

function useLoaded<T>(path: string, deps: unknown[] = []) {
  const [data, setData] = useState<T | null>(null);
  const [error, setError] = useState<string | null>(null);
  const load = async () => {
    try {
      setData(await api<T>(path));
      setError(null);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Unable to load');
    }
  };
  useEffect(() => {
    const frame = window.requestAnimationFrame(() => void load());
    return () => window.cancelAnimationFrame(frame);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps);
  return { data, error, reload: load };
}

function TokensSection() {
  const { data: tokens, reload } = useLoaded<ApiToken[]>('/api/auth/tokens');
  const [name, setName] = useState('');
  const [created, setCreated] = useState<CreatedApiToken | null>(null);
  const [error, setError] = useState<string | null>(null);

  async function createToken(event: FormEvent) {
    event.preventDefault();
    try {
      const token = await post<CreatedApiToken>('/api/auth/tokens', { name });
      setCreated(token);
      setName('');
      setError(null);
      await reload();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Unable to create token');
    }
  }

  return (
    <section className="rounded-box border-base-300 bg-base-100 border p-5">
      <div className="flex items-center gap-2">
        <PiKey className="size-4 text-base-content/50" />
        <h2 className="font-semibold">API tokens</h2>
      </div>
      <p className="text-base-content/55 mt-1 text-sm">
        Personal access tokens authenticate scripts, the <code>pm tasks</code>{' '}
        CLI and CI without a browser session.
      </p>
      {created ? (
        <div className="rounded-box border-success/40 bg-success/10 mt-3 flex items-center justify-between gap-3 border p-3">
          <div className="min-w-0">
            <p className="text-sm font-medium">Copy this token now — it is never shown again.</p>
            <code className="mt-1 block truncate text-xs">{created.secret}</code>
          </div>
          <button
            className="btn btn-sm btn-outline shrink-0"
            onClick={() => void navigator.clipboard.writeText(created.secret)}>
            <PiCopy /> Copy
          </button>
        </div>
      ) : null}
      <form onSubmit={createToken} className="mt-3 flex gap-2">
        <input
          className="input input-bordered input-sm w-56"
          placeholder="Token name (e.g. ci pipeline)"
          value={name}
          onChange={(event) => setName(event.target.value)}
        />
        <button className="btn btn-sm btn-primary" disabled={!name.trim()}>
          Create token
        </button>
      </form>
      {error ? <p className="text-error mt-2 text-sm">{error}</p> : null}
      <div className="mt-3 divide-y divide-base-200">
        {tokens?.map((token) => (
          <div key={token.id} className="flex items-center justify-between py-2.5">
            <div>
              <p className="text-sm font-medium">{token.name}</p>
              <p className="text-base-content/45 text-xs">
                {token.token_prefix}… · created{' '}
                {new Date(token.created_at).toLocaleDateString()}
                {token.last_used_at
                  ? ` · last used ${new Date(token.last_used_at).toLocaleDateString()}`
                  : ' · never used'}
              </p>
            </div>
            <button
              className="btn btn-sm btn-ghost text-error"
              onClick={() =>
                void remove(`/api/auth/tokens/${token.id}`).then(() => reload())
              }>
              <PiTrash /> Revoke
            </button>
          </div>
        ))}
        {tokens && !tokens.length ? (
          <p className="text-base-content/45 py-3 text-sm">No tokens yet.</p>
        ) : null}
      </div>
    </section>
  );
}

function WebhooksSection() {
  const { data: webhooks, reload } = useLoaded<Webhook[]>('/api/webhooks');
  const [url, setUrl] = useState('');
  const [secret, setSecret] = useState('');
  const [events, setEvents] = useState('*');
  const [error, setError] = useState<string | null>(null);
  const [deliveries, setDeliveries] = useState<Record<string, WebhookDelivery[]>>({});
  const [expanded, setExpanded] = useState<string | null>(null);

  async function createWebhook(event: FormEvent) {
    event.preventDefault();
    try {
      await post('/api/webhooks', { url, secret, events });
      setUrl('');
      setSecret('');
      setEvents('*');
      setError(null);
      await reload();
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Unable to create webhook');
    }
  }

  async function toggleDeliveries(webhook: Webhook) {
    if (expanded === webhook.id) {
      setExpanded(null);
      return;
    }
    setExpanded(webhook.id);
    try {
      const items = await api<WebhookDelivery[]>(`/api/webhooks/${webhook.id}/deliveries`);
      setDeliveries((current) => ({ ...current, [webhook.id]: items }));
    } catch {
      setDeliveries((current) => ({ ...current, [webhook.id]: [] }));
    }
  }

  return (
    <section className="rounded-box border-base-300 bg-base-100 border p-5">
      <div className="flex items-center gap-2">
        <PiWebhooksLogo className="size-4 text-base-content/50" />
        <h2 className="font-semibold">Webhooks</h2>
      </div>
      <p className="text-base-content/55 mt-1 text-sm">
        Outbound HTTP callbacks for workspace events. Payloads are signed with
        HMAC-SHA256 in the <code>x-openpm-signature</code> header when a secret is set.
        Event filters accept <code>*</code>, exact events like{' '}
        <code>tasks.created</code> or prefixes like <code>tasks.*</code>.
      </p>
      <form onSubmit={createWebhook} className="mt-3 grid gap-2 sm:grid-cols-[1fr_180px_140px_auto]">
        <input
          className="input input-bordered input-sm"
          placeholder="https://example.com/hook"
          value={url}
          onChange={(event) => setUrl(event.target.value)}
        />
        <input
          className="input input-bordered input-sm"
          placeholder="Secret (optional)"
          value={secret}
          onChange={(event) => setSecret(event.target.value)}
        />
        <input
          className="input input-bordered input-sm"
          placeholder="Events"
          value={events}
          onChange={(event) => setEvents(event.target.value)}
        />
        <button className="btn btn-sm btn-primary" disabled={!url.trim()}>
          Add webhook
        </button>
      </form>
      {error ? <p className="text-error mt-2 text-sm">{error}</p> : null}
      <div className="mt-3 divide-y divide-base-200">
        {webhooks?.map((webhook) => (
          <div key={webhook.id} className="py-2.5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="min-w-0">
                <p className="truncate text-sm font-medium">{webhook.url}</p>
                <p className="text-base-content/45 text-xs">
                  {webhook.events} ·{' '}
                  <span className={webhook.active ? 'text-success' : 'text-base-content/40'}>
                    {webhook.active ? 'active' : 'paused'}
                  </span>
                </p>
              </div>
              <div className="flex shrink-0 gap-1">
                <button
                  className="btn btn-xs btn-outline"
                  onClick={() => void post(`/api/webhooks/${webhook.id}/test`, {}).then(() => toggleDeliveries(webhook))}>
                  <PiPaperPlaneTilt /> Test
                </button>
                <button
                  className="btn btn-xs btn-outline"
                  onClick={() =>
                    void patch(`/api/webhooks/${webhook.id}`, { active: !webhook.active }).then(() => reload())
                  }>
                  {webhook.active ? 'Pause' : 'Resume'}
                </button>
                <button
                  className="btn btn-xs btn-ghost"
                  onClick={() => void toggleDeliveries(webhook)}>
                  {expanded === webhook.id ? 'Hide' : 'Deliveries'}
                </button>
                <button
                  className="btn btn-xs btn-ghost text-error"
                  onClick={() => {
                    if (window.confirm('Delete this webhook?'))
                      void remove(`/api/webhooks/${webhook.id}`).then(() => reload());
                  }}>
                  <PiTrash />
                </button>
              </div>
            </div>
            {expanded === webhook.id ? (
              <div className="mt-2 max-h-44 overflow-y-auto rounded-box bg-base-200/60 p-2">
                {!deliveries[webhook.id]?.length ? (
                  <p className="text-base-content/45 px-2 py-1 text-xs">No deliveries yet.</p>
                ) : null}
                {deliveries[webhook.id]?.map((delivery) => (
                  <div key={delivery.id} className="flex items-center justify-between gap-3 px-2 py-1 text-xs">
                    <span className="font-mono">{delivery.event}</span>
                    <span className={delivery.status === 'delivered' ? 'text-success' : 'text-error'}>
                      {delivery.status}
                    </span>
                    <span className="text-base-content/40 truncate">{delivery.detail}</span>
                    <span className="text-base-content/40 shrink-0">
                      {new Date(delivery.created_at).toLocaleTimeString()}
                    </span>
                  </div>
                ))}
              </div>
            ) : null}
          </div>
        ))}
        {webhooks && !webhooks.length ? (
          <p className="text-base-content/45 py-3 text-sm">No webhooks configured.</p>
        ) : null}
      </div>
    </section>
  );
}

function ImportExportSection({ onImported }: { onImported: () => Promise<void> }) {
  const [message, setMessage] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function downloadExport() {
    try {
      const data = await api<unknown>('/api/export');
      const blob = new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' });
      const link = document.createElement('a');
      link.href = URL.createObjectURL(blob);
      link.download = `openpm-export-${new Date().toISOString().slice(0, 10)}.json`;
      link.click();
      URL.revokeObjectURL(link.href);
    } catch (cause) {
      setMessage(cause instanceof Error ? cause.message : 'Export failed');
    }
  }

  async function importWorkspace(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    event.target.value = '';
    if (!file) return;
    if (
      !window.confirm(
        'Importing replaces nothing but requires an EMPTY workspace. Continue?'
      )
    )
      return;
    setBusy(true);
    try {
      const parsed: unknown = JSON.parse(await file.text());
      await post('/api/import', parsed);
      setMessage('Workspace imported successfully.');
      await onImported();
    } catch (cause) {
      setMessage(cause instanceof Error ? cause.message : 'Import failed');
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="rounded-box border-base-300 bg-base-100 border p-5">
      <div className="flex items-center gap-2">
        <PiDownloadSimple className="size-4 text-base-content/50" />
        <h2 className="font-semibold">Backup &amp; migration</h2>
      </div>
      <p className="text-base-content/55 mt-1 text-sm">
        Export the full workspace as versioned JSON, or restore an export into
        an empty workspace. For routine backups of a live instance copy the
        SQLite database and attachments directory instead.
      </p>
      <div className="mt-3 flex flex-wrap gap-2">
        <button className="btn btn-sm btn-outline" onClick={() => void downloadExport()}>
          <PiDownloadSimple /> Export workspace
        </button>
        <label className={`btn btn-sm btn-outline ${busy ? 'btn-disabled' : ''}`}>
          <PiUploadSimple /> Import workspace
          <input
            type="file"
            accept="application/json"
            className="hidden"
            disabled={busy}
            onChange={(event) => void importWorkspace(event)}
          />
        </label>
      </div>
      {message ? <p className="mt-2 text-sm text-base-content/70">{message}</p> : null}
    </section>
  );
}

function AuditSection() {
  const { data: events } = useLoaded<AuthEvent[]>('/api/auth/events');
  return (
    <section className="rounded-box border-base-300 bg-base-100 border p-5">
      <div className="flex items-center gap-2">
        <PiShieldCheck className="size-4 text-base-content/50" />
        <h2 className="font-semibold">Authentication audit</h2>
      </div>
      <p className="text-base-content/55 mt-1 text-sm">
        Sign-in attempts, password changes and administrative user events. Login
        attempts are rate limited after repeated failures.
      </p>
      <div className="mt-3 max-h-72 divide-y divide-base-200 overflow-y-auto">
        {events?.map((event) => (
          <div key={event.id} className="flex items-center justify-between gap-3 py-2 text-sm">
            <div className="min-w-0">
              <span className="font-mono text-xs">{event.kind}</span>{' '}
              <span className="text-base-content/60">{event.email}</span>
              {event.detail ? (
                <span className="text-base-content/40 block truncate text-xs">{event.detail}</span>
              ) : null}
            </div>
            <span className="text-base-content/40 shrink-0 text-xs">
              {new Date(event.created_at).toLocaleString()}
            </span>
          </div>
        ))}
        {events && !events.length ? (
          <p className="text-base-content/45 py-3 text-sm">No events recorded yet.</p>
        ) : null}
      </div>
    </section>
  );
}

export default function SettingsView({ onImported }: { onImported: () => Promise<void> }) {
  return (
    <div className="mx-auto max-w-3xl space-y-5">
      <div>
        <h1 className="text-xl font-semibold">Workspace settings</h1>
        <p className="text-base-content/55 text-sm">
          Automation, integrations, backup and security audit for this OpenPM instance.
        </p>
      </div>
      <TokensSection />
      <WebhooksSection />
      <ImportExportSection onImported={onImported} />
      <AuditSection />
    </div>
  );
}
