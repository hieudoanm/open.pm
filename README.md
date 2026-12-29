# OpenPM

OpenPM is an open-source, self-hosted project and product management application
inspired by the practical parts of Jira, Monday, ClickUp and Rally: projects,
work items, kanban execution, sprint planning, roadmaps, workload, comments and
audit history.

It is designed as a small durable system rather than a large SaaS imitation:

- **Rust API** — axum HTTP server in `crates/pm-server`
- **SQLite persistence** — embedded, migration-managed database in
  `crates/pm-store`
- **Typed domain model** — shared wire types in `crates/pm-core`
- **Single CLI** — `pm` binary for serving, migrating, seeding and exporting
- **Next.js UI** — React, Tailwind CSS and DaisyUI in `packages/apps/web`
- **Landing/docs site** — static Next.js site in `packages/landing`
- **Self-host first** — one Rust process can serve the API and static UI; no
  external service, queue, cache or database server is required

## Screenshots

![OpenPM dashboard — portfolio health, completion and open estimates](assets/screenshoots/app/01-dashboard-1600x900.png)

|                                                                             |                                                                       |
| --------------------------------------------------------------------------- | --------------------------------------------------------------------- |
| ![Kanban board execution](assets/screenshoots/app/03-board-1600x900.png)    | ![Sprint roadmap](assets/screenshoots/app/05-roadmap-1600x900.png)    |
| ![Work-item table](assets/screenshoots/app/04-table-1600x900.png)           | ![Team workload](assets/screenshoots/app/06-workload-1600x900.png)    |

## Features

### Portfolio and projects

- Project CRUD with keys, leads, descriptions, colors, status, start and target
  dates
- Portfolio health cards with completion, overdue count and open estimate
- Project archive and deletion workflows

### Work-item management

- Work-item CRUD with status, priority, type, estimate, dates, sprint, assignee,
  reporter and labels
- Software-factory statuses: backlog, dev, test (unit and end-to-end) and release
- Drag-and-drop kanban board plus accessible forward/backward controls
- Dense operational table with search and inline editing
- Detailed side panel with metadata, description, workflow controls and comments

### Planning and delivery insight

- Sprint CRUD with goals and date windows
- Portfolio roadmap with project bars, sprint windows, milestones and dated
  work items
- Sprint velocity, 30-day open-points burndown and average cycle time on the
  dashboard
- Team capacity and workload view with overcommitment warnings
- Dashboard metrics for active projects, open work, points and overdue
  commitments
- Activity/audit feed for workspace mutations
- Task dependencies (blocked-by/blocking) with cycle prevention
- Recurring tasks (daily, weekly, biweekly, monthly) that schedule their next
  instance when completed
- Epic grouping: epics are first-class work-item types and the table can group
  children under them

### Collaboration

- In-app notifications for assignments, `@mentions` and watched-task activity,
  with a live unread badge
- Markdown comments with mention highlighting, editing and per-author/admin
  deletion
- Task watchers: auto-watch on assignment and mention, manual toggle in the
  drawer
- Saved table views per user, bulk status/priority/reassign operations
- Command palette (`Ctrl+K`/`⌘K`) with fuzzy task search plus keyboard
  shortcuts (`c` new task, `1`–`8` switch views)

### Access control, attachments and realtime

- First-run admin setup followed by email/password sign-in, or single sign-on
  through any OpenID Connect provider (Authentik, Keycloak, Pocket ID, Entra
  ID) with PKCE and automatic user provisioning
- Session tokens delivered as an `HttpOnly` cookie or returned for
  `Authorization: Bearer` clients
- Personal API tokens (`opm_…`) for scripts, CI and the remote CLI
- Roles: **admin** (full control, user management, seed/export, webhooks),
  **member** (work-item editing) and **viewer** (read-only)
- Login rate limiting after repeated failures plus an authentication audit log
- File attachments on work items with upload, download, image previews and
  deletion; files are stored under the data directory
- Server-sent events invalidate and refresh every connected browser session
  automatically when the workspace changes

### Integrations and migration

- Outbound webhooks signed with HMAC-SHA256, with event filtering, delivery
  history and test deliveries
- Workspace import: restore a JSON export into an empty workspace through the
  UI, CLI or API
- Task importers for CSV, GitHub Issues and Jira JSON exports
- Remote CLI: `pm tasks list` and `pm tasks move` against any running instance

### Local-first administration

- Demo workspace seeded only on a fresh database (disable with
  `PM_SEED_DEMO=false`)
- JSON workspace export through the CLI and `GET /api/export`
- SQLite foreign keys, indexes and idempotent migrations
- No secrets committed or required for local development

### Workspace and planning views

- Calendar view with a month grid of due tasks and milestones
- Full-text search across tasks, projects and comments (SQLite FTS5)
- Project-level attachments gallery with image previews
- Multi-workspace tenancy with per-workspace membership and a workspace
  switcher; one installation hosts isolated teams

### Automation and insight

- Due-date escalation: overdue and due-soon tasks notify assignees and watchers
- Per-project workflow rules: require an assignee to start work, block
  release while open blockers remain
- Project health reports with points trends and CSV export
- Workload heatmap forecasting committed estimate load over the next eight weeks
- Customizable dashboard layouts saved per user and workspace
- Bulk task operations and cursor pagination for large workspaces
- Machine-readable OpenAPI description at `/api/openapi.json`
- Agent software-factory API: machine-readable project boards, atomic backlog
  claims, timed leases with recovery, structured verification evidence, WIP
  limits, failure escalation and factory metrics

## Agent software factory

OpenPM can operate as the coordination layer for coding agents. Every project
uses four canonical columns:

1. **Backlog** — specced work waiting for an agent
2. **Dev** — implementation in progress under an attributable lease
3. **Test** — unit tests and end-to-end tests are run and evidence is recorded
4. **Release** — verified terminal state

Agents authenticate with a personal API token whose user is linked to a member
profile. The machine-readable board is available at
`GET /api/factory/projects/{project_id_or_key}/board` and includes columns,
per-task blocked/needs-human/lease state, WIP limits, transitions, project
verification commands and explicit instructions. Claims are atomic and return a
one-time `claim_token` plus a timed run lease; active leases prevent ordinary
move APIs from bypassing the factory gates, heartbeats renew the lease,
expired leases are recovered back to backlog, and repeated failures or unclear
requirements escalate to needs-human instead of retrying forever.

The CLI exposes the same workflow:

```bash
export PM_API_TOKEN=opm_...
pm factory board PLAT
pm factory claim PLAT
pm factory brief <task-id>
pm factory heartbeat <task-id> --claim-token fc_... --phase implementing
pm factory advance <task-id> --claim-token fc_...
pm factory advance <task-id> --claim-token fc_... --unit-tests-passed --e2e-tests-passed --commit-sha <sha> --evidence "cargo test: pass; playwright e2e: pass"
pm factory metrics PLAT
```

If work cannot proceed, use `pm factory fail <task-id> --claim-token fc_... --kind verification_failed --reason "..."`; the factory requeues it or marks it
needs-human after the configured attempt cap. Admin operators can explicitly recover
it with `pm factory requeue <task-id> --reason "clarified"`. The event trail is
available through `pm factory events <task-id>`.

Moving from test to release through the factory API requires both test booleans;
structured verification records include evidence, commit SHA and the actual unit
and e2e commands. Legacy statuses (`todo`, `in_progress`, `in_review`, `done`,
`cancelled`) are accepted as aliases and migrated into the four canonical
columns.

## Quick start

Requirements:

- Rust 1.89 or newer
- Node.js 26 and pnpm 12
- No PostgreSQL, Redis or external service is required

```bash
# install JavaScript dependencies
pnpm install

# terminal 1: API on http://localhost:8080
cargo run -p pm -- serve

# terminal 2: UI on http://localhost:3100
pnpm --filter @open-pm/app dev

# optional terminal 3: landing/docs site on http://localhost:3200
pnpm --filter @open-pm/landing dev
```

Open <http://localhost:3100> for the application or <http://localhost:3200> for
the landing/documentation site during development.

### Integrated production-style run

Build the static UI once, then let the Rust process serve both the UI and API:

```bash
pnpm build
cargo run --release -p pm -- serve
```

Open <http://localhost:8080>. The server reads `packages/apps/web/out` by default;
set `PM_WEB_DIST` when the exported assets live somewhere else.

The first API run creates `~/.open.pm/open-pm.db` and seeds a small demo
portfolio. To start empty:

```bash
PM_SEED_DEMO=false cargo run -p pm -- serve
```

Use a different data directory or port:

```bash
PM_DATA=/var/lib/openpm PORT=8080 cargo run -p pm -- serve
```

### Docker

Build and run the all-in-one image:

```bash
docker build -t openpm .
docker run --rm -p 8080:8080 -v openpm-data:/data openpm
```

Or use Compose:

```bash
docker compose up --build
```

The container stores SQLite data in `/data` and serves the application on
`8080`. Set `PM_SEED_DEMO=false` for a production workspace.

## CLI

```bash
pm serve              # start the API server
pm migrate            # create/upgrade the SQLite database
pm seed               # seed only when the workspace is empty
pm export backup.json # write a complete JSON export
pm import backup.json # restore an export into an empty workspace
pm import-tasks --format csv --project OSS tasks.csv   # import CSV tasks
pm import-tasks --format github --project OSS issues.json
pm import-tasks --format jira --project OSS jira.json
pm tasks list [--status backlog] [--project ID]  # remote mode, needs PM_API_TOKEN
pm tasks move <id> release                    # move a task remotely
pm factory board PLAT                         # agent-readable factory board and policy
pm factory metrics PLAT                       # flow, recovery, lead time and quality metrics
pm factory claim PLAT                         # atomically claim backlog work into dev
pm factory brief <id>                         # task brief, blockers, policy and lease state
pm factory heartbeat <id> --claim-token fc_... --phase implementing
pm factory advance <id> --claim-token fc_... --unit-tests-passed --e2e-tests-passed --evidence "passing"
pm factory fail <id> --claim-token fc_... --kind verification_failed --reason "test failed"
pm factory requeue <id> --reason "clarified"  # operator recovery
pm factory events <id>                        # chronological factory audit trail
pm --help             # all commands and environment variables
```

## Verification

```bash
make verify
```

Equivalent detailed checks:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm lint
pnpm typecheck
pnpm test
pnpm build
```

Coverage gates (80% line coverage per Rust crate; 80% statement, branch,
function and line coverage in each Next.js package):

```bash
make coverage
```

## Branding assets

Canonical SVG masters live in `assets/branding/svg/`; generated PNGs live in
`assets/branding/png/`. Regenerate and sync browser icons, touch icons, logo
files and social images into both Next.js packages with:

```bash
make assets
```

See `assets/README.md` for colors, dimensions, tooling and pipeline rules.

## Repository layout

```text
crates/
  pm-core/      domain models, API request types and AppError
  pm-store/     SQLite schema, migrations, repositories, dashboard, export and seed
  pm-server/    axum routes, handlers, CORS and server bootstrap
  pm/           thin pm executable
packages/
  app/          Next.js, Tailwind CSS and DaisyUI workspace UI
  landing/      static marketing and documentation site
assets/         branding masters, generated icons/social images and screenshots
docs/           architecture, API and deployment documentation
```

## Configuration

Backend environment:

| Variable       | Default            | Purpose                                     |
| -------------- | ------------------ | ------------------------------------------- |
| `HOST`         | `0.0.0.0`          | HTTP bind host                              |
| `PORT`         | `8080`             | HTTP port                                   |
| `PM_DATA`      | `~/.open.pm`       | SQLite data directory                       |
| `PM_SEED_DEMO` | `true`             | Seed demo data only when empty              |
| `PM_WEB_DIST`  | `packages/apps/web/out` | Static UI export served by the Rust process |

Single sign-on (optional — OIDC is disabled unless both values are set):

| Variable                | Default  | Purpose                                        |
| ----------------------- | -------- | ---------------------------------------------- |
| `PM_OIDC_ISSUER`        | —        | OIDC issuer URL (e.g. `https://id.example.com`) |
| `PM_OIDC_CLIENT_ID`     | —        | OIDC client id                                 |
| `PM_OIDC_CLIENT_SECRET` | —        | Optional client secret (public clients use PKCE) |
| `PM_OIDC_DEFAULT_ROLE`  | `viewer` | Role for auto-provisioned SSO users            |
| `PM_OIDC_LABEL`         | `SSO`    | Label on the sign-in button                    |

Frontend environment:

| Variable                 | Default                                                       | Purpose                      |
| ------------------------ | ------------------------------------------------------------- | ---------------------------- |
| `NEXT_PUBLIC_PM_API_URL` | development: `http://localhost:8080`; production: same origin | Browser-visible API base URL |

Copy `packages/apps/web/.env.example` to `packages/apps/web/.env.local` when the API is
hosted elsewhere.

## API overview

All endpoints are JSON. Authentication uses session tokens: sign in through the
UI or `POST /api/auth/login`, then send the `HttpOnly` cookie or an
`Authorization: Bearer <token>` header. Mutating endpoints enforce role
permissions; the first-run setup screen creates the initial administrator.

```text
GET    /api/health
GET    /api/events            # server-sent realtime workspace events

GET    /api/auth/status
POST   /api/auth/setup        # first-run only: create the initial admin
POST   /api/auth/login
POST   /api/auth/logout
GET    /api/auth/me
POST   /api/auth/password
GET    /api/auth/users        # admin
POST   /api/auth/users        # admin
PATCH  /api/auth/users/{id}   # admin
DELETE /api/auth/users/{id}   # admin
GET    /api/auth/events       # admin — authentication audit log
GET    /api/auth/tokens
POST   /api/auth/tokens
DELETE /api/auth/tokens/{id}
GET    /api/auth/oidc/config  # public: SSO availability
GET    /api/auth/oidc/login   # public: redirect to the provider
GET    /api/auth/oidc/callback

GET    /api/dashboard
GET    /api/export            # admin
POST   /api/seed              # admin

GET    /api/projects
POST   /api/projects
GET    /api/projects/{id}
PATCH  /api/projects/{id}
DELETE /api/projects/{id}

GET    /api/tasks
POST   /api/tasks
GET    /api/tasks/{id}
PATCH  /api/tasks/{id}
DELETE /api/tasks/{id}
POST   /api/tasks/{id}/move

GET    /api/factory/projects/{id_or_key}/board
GET    /api/factory/projects/{id_or_key}       # compatibility alias
GET    /api/factory/projects/{id_or_key}/metrics
POST   /api/factory/projects/{id_or_key}/claim
GET    /api/factory/tasks/{id}/brief
GET    /api/factory/tasks/{id}/events
POST   /api/factory/tasks/{id}/heartbeat
POST   /api/factory/tasks/{id}/advance
POST   /api/factory/tasks/{id}/fail
POST   /api/factory/tasks/{id}/requeue

GET    /api/tasks/{id}/comments
POST   /api/tasks/{id}/comments
PATCH  /api/comments/{id}
DELETE /api/comments/{id}

GET    /api/tasks/{id}/dependencies
POST   /api/tasks/{id}/dependencies
DELETE /api/tasks/{id}/dependencies/{blocker_id}
GET    /api/tasks/{id}/watchers
POST   /api/tasks/{id}/watchers
DELETE /api/tasks/{id}/watchers/{member_id}

GET    /api/notifications
POST   /api/notifications/{id}/read
POST   /api/notifications/read-all

GET    /api/milestones
POST   /api/milestones
PATCH  /api/milestones/{id}
DELETE /api/milestones/{id}

GET    /api/views
POST   /api/views
PATCH  /api/views/{id}
DELETE /api/views/{id}

GET    /api/webhooks            # admin
POST   /api/webhooks            # admin
PATCH  /api/webhooks/{id}       # admin
DELETE /api/webhooks/{id}       # admin
GET    /api/webhooks/{id}/deliveries
POST   /api/webhooks/{id}/test

POST   /api/import              # admin — restore an export into an empty workspace

GET    /api/tasks/{id}/attachments
POST   /api/tasks/{id}/attachments
GET    /api/attachments/{id}/download
DELETE /api/attachments/{id}

GET    /api/members
POST   /api/members
GET    /api/sprints
POST   /api/sprints
GET    /api/labels
POST   /api/labels
GET    /api/activity
```

See [`docs/02-api.md`](docs/02-api.md) for query parameters, payloads and
examples.

## License

MIT. See [`LICENSE`](LICENSE).
