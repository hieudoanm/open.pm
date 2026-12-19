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
- **Next.js UI** — React, Tailwind CSS and DaisyUI in `packages/app`
- **Landing/docs site** — static Next.js site in `packages/landing`
- **Self-host first** — one Rust process can serve the API and static UI; no
  external service, queue, cache or database server is required

## Features

### Portfolio and projects

- Project CRUD with keys, leads, descriptions, colors, status, start and target
  dates
- Portfolio health cards with completion, overdue count and open estimate
- Project archive and deletion workflows

### Work-item management

- Work-item CRUD with status, priority, type, estimate, dates, sprint, assignee,
  reporter and labels
- Statuses: backlog, to do, in progress, in review, done and cancelled
- Drag-and-drop kanban board plus accessible forward/backward controls
- Dense operational table with search and inline editing
- Detailed side panel with metadata, description, workflow controls and comments

### Planning and delivery insight

- Sprint CRUD with goals and date windows
- Portfolio roadmap with project bars, sprint windows and dated work items
- Team capacity and workload view
- Dashboard metrics for active projects, open work, points and overdue
  commitments
- Activity/audit feed for workspace mutations

### Local-first administration

- Demo workspace seeded only on a fresh database (disable with
  `PM_SEED_DEMO=false`)
- JSON workspace export through the CLI and `GET /api/export`
- SQLite foreign keys, indexes and idempotent migrations
- No secrets committed or required for local development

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

Open <http://localhost:8080>. The server reads `packages/app/out` by default;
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
| `PM_WEB_DIST`  | `packages/app/out` | Static UI export served by the Rust process |

Frontend environment:

| Variable                 | Default                                                       | Purpose                      |
| ------------------------ | ------------------------------------------------------------- | ---------------------------- |
| `NEXT_PUBLIC_PM_API_URL` | development: `http://localhost:8080`; production: same origin | Browser-visible API base URL |

Copy `packages/app/.env.example` to `packages/app/.env.local` when the API is
hosted elsewhere.

## API overview

All endpoints are JSON. The API currently has no authentication layer; deploy it
behind your own reverse proxy, VPN or zero-trust access control until identity
management is implemented.

```text
GET    /api/health
GET    /api/dashboard
GET    /api/export
POST   /api/seed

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
GET    /api/tasks/{id}/comments
POST   /api/tasks/{id}/comments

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
