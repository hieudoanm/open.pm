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

`packages/app` builds to static files in `packages/app/out`. The Rust server
serves those files for non-API routes from `PM_WEB_DIST` (default
`packages/app/out`) and serves the JSON API beneath `/api`. The static export
can also be hosted separately when an organization prefers a split web tier.

## Crate responsibilities

### `pm-core`

Contains only shared types:

- API entities (`Project`, `Task`, `Member`, `Sprint`, `Label`, `Comment`,
  `Activity`)
- Dashboard and export shapes
- create/update/move request bodies
- `AppError`, including conversion into JSON HTTP responses

It does not know about SQL or routing.

### `pm-store`

Owns all persistence behavior:

- `$PM_DATA` resolution and connection management
- schema creation and idempotent migrations
- CRUD repositories by domain
- task ordering, completion timestamps and label assignment
- dashboard aggregation SQL
- workspace JSON export
- demo seed data for a completely empty workspace

No axum handlers or HTTP-specific logic belong here.

### `pm-server`

Owns HTTP behavior:

- route registration
- extraction of path/query/body values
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

## Data model

```text
members ─┬─< projects >─┬─ sprints
         │              │
         └──────< tasks >┴─ comments
                      │
labels ───────────────┴─ task_labels

activity references members, projects and tasks loosely enough to preserve an
audit trail while allowing assignees to be removed.
```

Important properties:

- foreign keys are enabled per connection
- project deletion cascades to sprints, tasks, comments and label links
- member deletion sets assignee/reporter/lead fields to null
- completion time is maintained when tasks enter or leave done/cancelled states
- dates are stored as ISO `YYYY-MM-DD` strings; timestamps use RFC 3339 UTC

## Frontend architecture

`packages/app` is a client-heavy Next.js application because project management
is inherently interactive. `packages/landing` is a separate static marketing and
documentation export; it is not required by the self-hosted runtime.

- `src/lib/types.ts` mirrors the API contract
- `src/lib/api.ts` is the only fetch wrapper
- `src/lib/useWorkspace.ts` loads and mutates shared workspace state
- `src/components/WorkspaceApp.tsx` owns navigation, modal state and destructive
  confirmation
- view components remain mostly presentational
- forms perform local validation and surface API errors inline

## Scaling boundaries

The current design is appropriate for small and medium self-hosted teams.
Natural future extensions are:

1. authentication and role-based access control
2. per-workspace tenancy
3. import/restore with schema versions
4. attachments and object storage
5. websocket or SSE realtime invalidation
6. PostgreSQL storage backend behind the same repository contracts

Those extensions should not require changing the UI's resource model.
