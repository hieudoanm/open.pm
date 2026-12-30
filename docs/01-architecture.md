# Architecture

OpenPM is intentionally small enough for one team to understand, fork and
operate.

## Process topology

```text
Production (integrated):
Browser
  │ same-origin HTML/static assets + /api/* JSON
  ▼
crates/pm-server (axum, port 8080)
  │ repository calls
  ▼
crates/pm-store (rusqlite, deadpool)
  │
  ▼
SQLite file: $PM_DATA/open-pm.db

Development:
Next.js dev UI (:3100) ── browser fetch ──> axum API (:8080)
```

`packages/apps/cross/tauri` builds to static files in `packages/apps/cross/tauri/out`. The Rust server
serves those files for non-API routes from `PM_WEB_DIST` (default
`packages/apps/cross/tauri/out`) and serves the JSON API beneath `/api`. The static export
can also be hosted separately when an organization prefers a split web tier.

## Crate responsibilities

### `pm-core`

Contains only shared types:

- API entities (`Project`, `Task`, `Member`, `Sprint`, `Label`, `Comment`,
  `Activity`, `User`, `Attachment`)
- authentication request/response shapes (`SetupRequest`, `LoginRequest`,
  `CreateUserRequest`, `UpdateUserRequest`, `AuthStatus`, `LoginResponse`)
- Dashboard and export shapes
- create/update/move request bodies
- `AppError`, including conversion into JSON HTTP responses

It does not know about SQL or routing.

### `pm-store`

Owns all persistence behavior:

- `$PM_DATA` resolution and connection management
- schema creation and idempotent migrations
- CRUD repositories by domain
- users and session-token persistence (`auth` module)
- attachment metadata (`attachments` module); file bytes stay on disk
- task ordering, completion timestamps and label assignment
- dashboard aggregation SQL
- workspace JSON export
- demo seed data for a completely empty workspace

No axum handlers or HTTP-specific logic belong here.

### `pm-server`

Owns HTTP behavior:

- route registration
- extraction of path/query/body values
- authentication middleware (cookie/bearer session resolution) and
  role-based access control for every API route
- bcrypt password hashing and session lifecycle endpoints
- multipart attachment upload/download/delete with data-directory storage
- server-sent events endpoint broadcasting workspace-change notifications
- not-found mapping
- activity events for mutations
- CORS and request-size limits
- static UI fallback for the exported Next.js assets
- server startup and graceful shutdown

Handlers compose store functions; they do not contain SQL.

### `pm`

Thin executable exposing:

- `pm serve`
- `pm migrate`
- `pm seed`
- `pm export [file]`

Operational behavior should be added to library crates first and delegated here.

### Collaboration and automation subsystems

Beyond the core portfolio tables, the schema includes:

- `task_dependencies` — directed blocker/blocked edges with transitive cycle
  prevention enforced in `pm_store::dependencies`
- `task_watchers` — member/task subscriptions that drive notifications
- `notifications` — per-member inbox rows with read state
- `milestones` — project-scoped date markers for the roadmap
- `saved_views` — per-user named filter sets
- `api_tokens` — hashed personal access tokens (`opm_…`) with usage tracking
- `webhooks` + `webhook_deliveries` — outbound event hooks and their audit
  trail; delivery is asynchronous (`tokio::spawn`) and signed with HMAC-SHA256
- `auth_events` — authentication audit log feeding the admin security view

Recurring tasks store a `recurrence` cadence on the task itself; completing one
spawns the next instance with shifted due dates. Workspace export/import is
versioned (`schema_version`) and restores a full workspace into an empty
database only. OIDC single sign-on lives in `pm_server::oidc`: discovery and
JWKS are fetched from the provider, ID tokens are validated for signature,
issuer, audience, expiry and nonce, and users are auto-provisioned on first
sign-in.

## Data model

```text
members ─┬─< projects >─┬─ sprints
         │              │
         └──────< tasks >┴─ comments
                      │   └─ attachments
labels ───────────────┘

users optionally link to a member profile and own sessions
activity references members, projects and tasks loosely enough to preserve an
audit trail while allowing assignees to be removed.
```

Important properties:

- foreign keys are enabled per connection
- project deletion cascades to sprints, tasks, comments and label links
- member deletion sets assignee/reporter/lead fields to null
- completion time is maintained when tasks enter or leave the terminal release state
- dates are stored as ISO `YYYY-MM-DD` strings; timestamps use RFC 3339 UTC

## Agent software factory

OpenPM's canonical work-item workflow is intentionally small enough for agents
to operate reliably: `backlog` → `dev` → `test` → `release`. `test` means both
unit-test and end-to-end-test verification. `pm-store` owns status
canonicalization, legacy-status migration, factory leases, recovery, evidence
and metrics; `pm-server` exposes `/api/factory/…` endpoints for machine-readable
boards, task briefs, atomic claims, heartbeats, guarded advancement, explicit
failure, operator requeueing and audit events.

Claims create `factory_runs` with hashed one-time claim tokens and timed leases.
Heartbeat/advance/fail operations prove possession of the active token. Recovery
is lazy rather than daemon-based: board reads, claims and task operations scan the
project for expired leases, finish those runs as `expired`, return work to
backlog and escalate to needs-human after the project attempt cap. Dependencies
and per-column WIP limits constrain autonomous flow. Release writes structured
verification rows containing pass booleans, evidence, commit SHA and the actual
unit/e2e commands, while `factory_events` preserves the operational audit trail.
Project policy is stored in `workflow_rules.factory` and controls lease length,
attempts, WIP limits, evidence and independent release approval.

## Frontend architecture

`packages/apps/cross/tauri` is a client-heavy Next.js application because project management
is inherently interactive. `packages/landing` is a separate static marketing and
documentation export; it is not required by the self-hosted runtime.

- `src/lib/types.ts` mirrors the API contract
- `src/lib/api.ts` is the only fetch wrapper and attaches bearer credentials
- `src/lib/useWorkspace.ts` loads and mutates shared workspace state and
  subscribes to `/api/events` for realtime invalidation
- `src/components/AuthGate.tsx` owns first-run setup, sign-in and sign-out
- `src/components/WorkspaceApp.tsx` owns navigation, modal state, role-aware UI
  and destructive confirmation
- `src/components/UsersView.tsx` is the admin-only user management surface
- view components remain mostly presentational; write controls render only for
  roles that may use them
- forms perform local validation and surface API errors inline

## Scaling boundaries

The current design is appropriate for small and medium self-hosted teams.
Natural future extensions are:

1. per-workspace tenancy
2. import/restore with schema versions
3. attachment object storage (S3-compatible) for larger installations
4. passkeys or external identity providers
5. PostgreSQL storage backend behind the same repository contracts

Those extensions should not require changing the UI's resource model.

## Multi-workspace tenancy

Every entity that carries data — projects, tasks, members, labels, sprints,
milestones, notifications, saved views, webhooks — belongs to a workspace.
Users hold per-workspace memberships with roles, so one installation can host
several isolated teams. The API resolves the tenant from the `x-workspace-id`
header or falls back to the user's first workspace; middleware rejects access
to workspaces the user does not belong to. The default workspace created at
migration time keeps single-team installs simple: they never send the header
and never see the switcher.

## Full-text search

A SQLite FTS5 virtual table indexes task titles, descriptions, project names
and comment bodies. Triggers keep the index synchronized with writes, so
search results are always current without a reindexing job. Queries run
inside the workspace scope and rank by FTS5's built-in relevance.

## Due-date escalation

A background task in `pm-server` wakes every few minutes and scans for tasks
that are overdue or due within two days. Assignees and watchers receive
notifications; a dedupe marker per escalation state prevents repeat spam for
the same task.
