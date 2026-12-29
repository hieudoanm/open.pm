# API

The API is JSON-only. Errors use:

```json
{ "error": "human-readable message" }
```

## Authentication and roles

Authentication uses session tokens. `POST /api/auth/login` and
`POST /api/auth/setup` both return the token in the JSON body and set it in an
`HttpOnly` cookie named `pm_session` (30-day expiry). Browser clients can rely
on the cookie; CLI or integration clients should send:

```text
Authorization: Bearer <token>
```

Unauthenticated requests to protected endpoints receive `401`; authenticated
users without the required role receive `403`.

Roles:

| Role     | Capabilities                                                                    |
| -------- | ------------------------------------------------------------------------------- |
| `admin`  | everything, including user management, `GET /api/export` and `POST /api/seed`   |
| `member` | read everything; create/update/delete tasks, comments and attachments           |
| `viewer` | read-only access to all non-admin endpoints                                     |

### `GET /api/auth/status`

Public. Reports whether initial setup has run and whether the caller is signed
in:

```json
{
  "initialized": true,
  "authenticated": true,
  "user": {
    "id": "user-uuid",
    "name": "Ada Lovelace",
    "email": "ada@example.com",
    "role": "admin",
    "member_id": "member-uuid",
    "created_at": "2026-01-05T09:00:00Z"
  }
}
```

### `POST /api/auth/setup`

Public, first-run only. Creates the initial administrator and a matching team
member record. Fails with `409` once any user exists.

```json
{
  "name": "Ada Lovelace",
  "email": "ada@example.com",
  "password": "at-least-8-characters"
}
```

### `POST /api/auth/login`

```json
{ "email": "ada@example.com", "password": "at-least-8-characters" }
```

Successful setup and login responses share this shape:

```json
{
  "user": { "id": "user-uuid", "role": "admin", "...": "..." },
  "token": "session-token",
  "expires_at": "2026-02-04T09:00:00Z"
}
```

### `POST /api/auth/logout`

Deletes the caller's session and clears the cookie. Returns `204`.

### `GET /api/auth/me`

Returns the authenticated user.

### `POST /api/auth/password`

Changes the caller's password and invalidates every other session for that
user. Returns `204`.

```json
{ "current_password": "old", "new_password": "at-least-8-characters" }
```

### User management (admin)

`GET /api/auth/users` lists users. `POST /api/auth/users` creates one:

```json
{
  "name": "Grace Hopper",
  "email": "grace@example.com",
  "password": "at-least-8-characters",
  "role": "member",
  "member_id": null
}
```

`PATCH /api/auth/users/{id}` accepts any subset of `name`, `email`, `role`,
`member_id` and `password`. `DELETE /api/auth/users/{id}` removes the user and
their sessions. The last remaining administrator cannot be demoted or deleted,
and users cannot delete their own active account. Setting a password through
either route invalidates that user's existing sessions.

## Realtime events

### `GET /api/events`

A server-sent events stream for realtime invalidation. The stream emits a
`ready` event on connect and a `workspace` event after every successful
mutating request. Clients should refetch workspace state when a `workspace`
event arrives; the payload is informational only. A keep-alive comment is sent
every 20 seconds. Browser `EventSource` clients connect with credentials so the
session cookie is included.

## System

### `GET /api/health`

```json
{
  "status": "ok",
  "service": "open-pm",
  "version": "0.0.1"
}
```

### `GET /api/dashboard`

Returns aggregate counts, project summaries, workload and recent activity.

### `GET /api/export`

Admin only. Returns the complete portable workspace representation, including
attachment metadata (not file bytes) and user accounts without password hashes.
CLI equivalent:

```bash
pm export openpm-backup.json
```

### `POST /api/seed`

Admin only. Seeds the demo workspace only when the database is empty.

```json
{ "seeded": false }
```

## Projects

### `GET /api/projects`

Returns all projects ordered by status and name.

### `POST /api/projects`

```json
{
  "key": "PLAT",
  "name": "Platform",
  "description": "Core API and data model",
  "status": "active",
  "lead_id": null,
  "color": "#2563eb",
  "start_date": "2026-01-05",
  "due_date": "2026-03-31"
}
```

Statuses are currently string values. The UI uses `planned`, `active`,
`on_hold`, `completed` and `archived`.

### `GET /api/projects/{id}`

Returns one project or `404`.

### `PATCH /api/projects/{id}`

Accepts any subset of create fields. Nullable references can be cleared with
JSON `null`.

### `DELETE /api/projects/{id}`

Deletes the project and cascades to its sprints, tasks, comments and task-label
links. Returns `204`.

## Tasks

### `GET /api/tasks`

Optional query parameters:

- `project_id`
- `status`
- `assignee_id`
- `sprint_id`
- `search`

Example:

```bash
curl 'http://localhost:8080/api/tasks?status=dev&search=api'
```

### `POST /api/tasks`

```json
{
  "project_id": "project-uuid",
  "title": "Implement board movement",
  "description": "Drag cards and preserve ordering.",
  "status": "backlog",
  "priority": "high",
  "kind": "story",
  "sprint_id": null,
  "parent_id": null,
  "assignee_id": null,
  "reporter_id": null,
  "estimate": 5,
  "start_date": null,
  "due_date": "2026-02-04",
  "labels": []
}
```

Statuses used by the UI:

```text
backlog, dev, test, release
```

Priorities:

```text
urgent, high, medium, low, none
```

Kinds:

```text
epic, story, task, bug, chore
```

### `PATCH /api/tasks/{id}`

Accepts a subset of task fields. Nullable fields use the double-option API
convention: omit the field to leave it unchanged or send `null` to clear it.

### `POST /api/tasks/{id}/move`

```json
{
  "status": "test",
  "position": 0
}
```

This endpoint is optimized for board movement and records a `task.moved`
activity event. Legacy statuses are normalized onto the canonical factory
columns: `todo` → `backlog`, `in_progress` → `dev`, `in_review` → `test`, and
`done`/`cancelled` → `release`.

## Agent software factory

The factory API is the machine-facing operating contract for coding agents.
Project path parameters accept either the project id or its key (for example
`PLAT`). Agent tokens should belong to users linked to member profiles because
claiming assigns work to that member.

The operating model is a closed loop:

1. read the board and project policy
2. atomically claim ready backlog work
3. read the task brief before implementing
4. heartbeat while the lease is active
5. submit implementation to test
6. run both unit and end-to-end verification
7. release with structured evidence, or fail the attempt with an actionable reason
8. recover expired/failed work explicitly rather than letting it disappear

### `GET /api/factory/projects/{id_or_key}/board`

Returns the project, four ordered columns (`backlog`, `dev`, `test`, `release`),
tasks, per-task factory state, transitions, agent instructions, project policy
and WIP capacity. Task states expose `claimable`, `blocked`, `open_blocker_ids`,
`needs_human`, `attempt_count`, `attempts_remaining` and the active run/lease.
`GET /api/factory/projects/{id_or_key}` remains a compatibility alias.

### `GET /api/factory/projects/{id_or_key}/metrics`

Returns the operating scorecard: column counts, active/finished runs, expired
and requeued leases, needs-human count, blocked backlog count, release cadence,
mean/median lead time, run success rate, first-pass yield, verification pass
rate and WIP-limit state.

### Project factory policy

Factory policy lives in `project.workflow_rules.factory` and is returned by the
board and brief endpoints. Configure it through the normal project update API:

```json
{
  "workflow_rules": {
    "factory": {
      "lease_seconds": 1800,
      "max_attempts": 3,
      "dev_wip_limit": 4,
      "test_wip_limit": 2,
      "require_release_approval": false,
      "require_evidence": true,
      "unit_test_command": "cargo test --workspace",
      "e2e_test_command": "pnpm test:e2e"
    }
  }
}
```

Defaults are safe for unattended operation: 30-minute leases, three attempts,
and evidence required. Lease seconds are clamped to 60–14400; attempts are
clamped to 1–20. Omit WIP limits for unlimited flow.

### `POST /api/factory/projects/{id_or_key}/claim`

Atomically claims the highest-priority ready backlog item, assigns it to the
authenticated member and moves it to `dev`. Ready means unblocked, not marked
needs-human, without an active run, and either unassigned or already assigned
to the claiming member. The conditional update prevents two agents from
claiming the same item. A response with `"task": null` means no claimable work
or a full dev WIP limit; inspect `message`.

A successful response includes one-time lease credentials:

```json
{
  "task": { "id": "task-uuid", "status": "dev" },
  "message": "claimed “Implement API” in dev",
  "claim_token": "fc_…",
  "run": {
    "id": "run-uuid",
    "status": "active",
    "phase": "dev",
    "attempt": 1,
    "lease_expires_at": "2026-01-05T10:30:00Z"
  }
}
```

Store `claim_token` for the duration of the run. OpenPM stores only a hash.
The token is required for heartbeat, failure and normal advancement. While the
run is active, ordinary task move/update APIs cannot change its column; agents
must use factory advancement or failure, and operators can use factory requeue.

### `GET /api/factory/tasks/{id}/brief`

Returns the implementation contract for one task: task and project details,
factory policy, current state/lease, blockers and blocked downstream tasks,
comments, checklists, verification history, recent factory events and explicit
agent instructions. Agents should read this before implementing.

### `POST /api/factory/tasks/{id}/heartbeat`

Renews the active lease and records a phase/progress event:

```json
{
  "claim_token": "fc_…",
  "phase": "implementing-api",
  "note": "routes complete; writing tests"
}
```

A stale or foreign token returns `409`. An expired lease is recovered lazily:
the run is marked `expired`, the task returns to backlog, and the attempt count
is increased. After `max_attempts`, the task is marked needs-human.

### `POST /api/factory/tasks/{id}/advance`

Moves an active leased task `dev` → `test` or `test` → `release`; use the claim
endpoint for `backlog` → `dev`. Use this for `dev` → `test`:

```json
{
  "claim_token": "fc_…"
}
```

For `test` → `release`, both quality gates must be explicit and evidence is
required unless disabled by policy:

```json
{
  "claim_token": "fc_…",
  "unit_tests_passed": true,
  "e2e_tests_passed": true,
  "evidence": "cargo test --workspace: pass; playwright e2e: pass",
  "commit_sha": "0123456789abcdef0123456789abcdef01234567",
  "unit_test_command": "cargo test --workspace",
  "e2e_test_command": "pnpm test:e2e"
}
```

Release writes a structured verification record, records `factory.verified` and
`factory.advanced` events, stores evidence as a task comment, and completes the
run. If `require_release_approval` is enabled, release approval must come from
a different authenticated member than the claimant.

### `POST /api/factory/tasks/{id}/fail`

Ends the current attempt without hiding the reason:

```json
{
  "claim_token": "fc_…",
  "failure_kind": "verification_failed",
  "reason": "unit test project_board_reorders_cards fails"
}
```

The task returns to backlog with its assignee cleared. Failure kinds such as
`spec_gap`, `design_conflict`, `dependency_blocked` and `human_required` mark
the task needs-human immediately; ordinary failures do so when the attempt cap
is reached. The response includes `needs_human`, `human_reason`, the finished
run and a machine-readable message.

### `POST /api/factory/tasks/{id}/requeue`

Admin/operator recovery path. It clears needs-human state, finishes any active run as
`requeued`, returns the task to backlog and optionally records a reason:

```json
{ "reason": "requirements clarified by product owner" }
```

### `GET /api/factory/tasks/{id}/events`

Returns the chronological factory event trail (`factory.claimed`,
`factory.heartbeat`, `factory.advanced`, `factory.verified`, `factory.failed`,
`factory.expired`, `factory.requeued`) with actor, run id and structured payload.
Use it for debugging, audit and agent memory. Secret claim tokens are never
written to events or comments.

### `DELETE /api/tasks/{id}`

Deletes the task, its comments and label links. Returns `204`.

## Attachments

Work items can carry file attachments. Metadata is stored in SQLite; bytes are
stored on disk beneath the data directory (`$PM_DATA/attachments/`). The maximum
attachment size is 20 MiB and the overall request body limit is 25 MiB.

### `GET /api/tasks/{id}/attachments`

Returns attachment metadata for one task:

```json
[
  {
    "id": "attachment-uuid",
    "task_id": "task-uuid",
    "filename": "spec.pdf",
    "content_type": "application/pdf",
    "size": 10240,
    "storage_path": "attachments/attachment-uuid",
    "uploaded_by_id": "user-uuid",
    "created_at": "2026-01-05T09:00:00Z"
  }
]
```

### `POST /api/tasks/{id}/attachments`

Accepts `multipart/form-data` with a single `file` field. Returns the created
attachment metadata. Members and admins only.

### `GET /api/attachments/{id}/download`

Streams the stored bytes with the original content type and filename as a
`Content-Disposition` attachment.

### `DELETE /api/attachments/{id}`

Deletes the metadata record and the stored file. Returns `204`. Members and
admins only.

## Comments

### `GET /api/tasks/{id}/comments`

Returns comments ordered by creation time.

### `POST /api/tasks/{id}/comments`

```json
{
  "author_id": "member-uuid-or-null",
  "body": "Decision recorded here."
}
```

### `DELETE /api/comments/{id}`

Deletes one comment. Returns `204`.

## Members

### `GET /api/members`

### `POST /api/members`

```json
{
  "name": "Ada Lovelace",
  "email": "ada@example.com",
  "role": "Product Lead",
  "avatar_color": "#7c3aed",
  "weekly_capacity": 32
}
```

`GET`, `PATCH` and `DELETE` are available under `/api/members/{id}`.

## Sprints

### `GET /api/sprints`

Optional `project_id` query parameter.

### `POST /api/sprints`

```json
{
  "project_id": "project-uuid",
  "name": "Sprint 1 — Foundation",
  "goal": "Ship the first API workflows.",
  "status": "active",
  "start_date": "2026-01-05",
  "end_date": "2026-01-30"
}
```

`GET`, `PATCH` and `DELETE` are available under `/api/sprints/{id}`.

## Labels

### `GET /api/labels`

### `POST /api/labels`

```json
{ "name": "backend", "color": "#2563eb" }
```

`PATCH` and `DELETE` are available under `/api/labels/{id}`.

## Activity

### `GET /api/activity`

Optional query parameters:

- `project_id`
- `limit` (1–500, default 100)

Returns mutation events in reverse chronological order.

## Task dependencies

Dependencies are directed: a blocker blocks a blocked task. Cycles (including
transitive ones) are rejected with `409 Conflict`; self-dependencies and missing
tasks are rejected with `400`/`404`.

```text
GET    /api/tasks/{id}/dependencies
POST   /api/tasks/{id}/dependencies        { "blocker_id": "<task id>" }
DELETE /api/tasks/{id}/dependencies/{blocker_id}
```

`GET` returns `{ "blockers": [Task…], "blocking": [Task…] }` — tasks blocking
this one and tasks this one blocks.

## Watchers

```text
GET    /api/tasks/{id}/watchers            → { "watchers": ["<member id>"], "watching": false }
POST   /api/tasks/{id}/watchers            { "member_id": "<member id>" }
DELETE /api/tasks/{id}/watchers/{member_id}
```

`watching` reflects whether the caller's linked member watches the task.
Assignees and mentioned members are auto-watched; watchers receive
notifications for updates and new comments.

## Notifications

```text
GET    /api/notifications[?unread=true&limit=50]   → { "notifications": […], "unread_count": 3 }
POST   /api/notifications/{id}/read
POST   /api/notifications/read-all
```

Notifications are scoped to the caller's linked member. Kinds: `assignment`,
`mention`, `comment`, `update`. Actors never notify themselves.

## Comment editing

```text
PATCH  /api/comments/{id}    { "body": "updated text" }
```

Authors (by linked member) and admins can edit; responses include `updated_at`
after the first edit. Markdown is rendered in the UI and `@Member Name`
mentions notify the mentioned member.

## Milestones

```text
GET    /api/milestones[?project_id=…]
POST   /api/milestones       { "project_id", "name", "date": "YYYY-MM-DD", "color" }
PATCH  /api/milestones/{id}
DELETE /api/milestones/{id}
```

Milestones are project-scoped date markers rendered as diamonds on the roadmap
timeline. Members and admins can manage them.

## Saved views

```text
GET    /api/views
POST   /api/views            { "name", "view": "table", "filters": { "status": "backlog" } }
PATCH  /api/views/{id}
DELETE /api/views/{id}
```

Views are private to their owner; other users cannot update or delete them
(`403`).

## API tokens

```text
GET    /api/auth/tokens
POST   /api/auth/tokens      { "name": "ci pipeline" } → { "token": {…}, "secret": "opm_…" }
DELETE /api/auth/tokens/{id}
```

The plaintext secret is returned exactly once at creation. Tokens authenticate
as `Authorization: Bearer opm_…` with the owning user's role; `last_used_at` is
updated on use, and revocation takes effect immediately.

## Webhooks (admin)

```text
GET    /api/webhooks
POST   /api/webhooks         { "url": "https://…", "secret": "optional", "events": "*" }
PATCH  /api/webhooks/{id}    { "active": false, "events": "tasks.*", … }
DELETE /api/webhooks/{id}
GET    /api/webhooks/{id}/deliveries
POST   /api/webhooks/{id}/test
```

Every successful mutation emits `{resource}.{action}` events such as
`tasks.created` or `comments.updated`. The `events` filter accepts `*`, exact
events, comma-separated lists, or `prefix.*` wildcards. Payloads are posted as
JSON with an `x-openpm-event` header; when a secret is configured the body is
signed with HMAC-SHA256 in `x-openpm-signature` (`sha256=<hex>`). Delivery
outcomes (status plus response detail or transport error) are recorded for the
delivery history. Test deliveries target only that webhook and bypass both the
event filter and active state so receivers can be verified before enabling
them. Secrets are write-only: API responses mask them.

## Workspace import (admin)

```text
POST   /api/import           body: a workspace export JSON document
```

Restores projects, members, sprints, labels, tasks, comments, dependencies,
milestones, attachments metadata and settings from an export. Import requires
an **empty** workspace (no existing projects or tasks) and returns `409`
otherwise; exports with a newer unsupported `schema_version` are rejected with
`400`. The operation never deletes existing data.

## Dashboard analytics

`GET /api/dashboard` additionally returns:

- `velocity` — completed points per sprint
  (`{ sprint_id, sprint_name, completed_points, completed_count }`)
- `burndown` — 30 daily points of reconstructed open work
  (`{ date, open_points, open_count }`), derived from creation and completion
  timestamps
- `avg_cycle_days` — mean creation-to-completion time for completed tasks

## Single sign-on (OIDC)

```text
GET    /api/auth/oidc/config     → { "enabled": true, "label": "SSO" }   (public)
GET    /api/auth/oidc/login      → 307 redirect to the provider          (public)
GET    /api/auth/oidc/callback   → establishes a session, redirects to / (public)
```

Configured with `PM_OIDC_ISSUER` and `PM_OIDC_CLIENT_ID`. Implements the
authorization code flow with PKCE (S256); the client secret is optional for
public clients. ID tokens are validated against the provider JWKS for
signature, issuer, audience, expiry and nonce. First sign-in auto-provisions a
member-linked user with `PM_OIDC_DEFAULT_ROLE` (default `viewer`); subsequent
sign-ins reuse the account. States are single-use and expire after ten minutes.

## Workspaces

OpenPM is multi-tenant: every project, task, member, label and milestone
belongs to a workspace. Requests are scoped with the `x-workspace-id` header;
when it is absent the server uses the authenticated user's first workspace, so
single-workspace installations never need the header. Users must be members of
a workspace to access it.

### `GET /api/workspaces`

Lists workspaces the authenticated user belongs to.

### `POST /api/workspaces`

Creates a workspace (`{ "name": "..." }`); the creator joins as its admin.

### `PATCH /api/workspaces/{id}` / `DELETE /api/workspaces/{id}`

Renames or deletes a workspace. The default workspace cannot be deleted.

### `GET /api/workspaces/{id}/members`

Lists workspace memberships with user details.

### `POST /api/workspaces/{id}/members`

Adds a user to the workspace: `{ "user_id": "...", "role": "admin|member|viewer" }`.

### `DELETE /api/workspaces/{id}/members/{user_id}`

Removes a user from the workspace.

## Search

### `GET /api/search?q=...&project_id=...&limit=25`

Full-text search over task titles, descriptions, project names and comment
bodies, backed by a SQLite FTS5 index. Returns ranked results with snippets:

```json
[
  {
    "entity_id": "task-1",
    "entity_type": "task",
    "project_id": "proj-1",
    "title": "Dark mode",
    "snippet": "…matching text…"
  }
]
```

## Project health reports

### `GET /api/projects/{id}/health`

Per-project metrics: task counts, completion progress, overdue counts and
ratio, open/total estimate points, a weekly completed-points trend and a
generation timestamp.

### `GET /api/projects/{id}/health.csv`

The same report as a CSV download for spreadsheets and archival.

## Dashboard layouts

### `GET /api/dashboard/layout`

Returns the authenticated user's saved dashboard layout for the current
workspace, or `{ "layout": null }` when none has been saved.

### `PUT /api/dashboard/layout`

Saves a layout document: `{ "layout": { "widgets": { "metrics": true, ... } } }`.
The shape is opaque to the server and versioned by the client.

## Bulk operations

### `POST /api/tasks/bulk`

Applies one mutation to many tasks at once:

```json
{
  "ids": ["task-1", "task-2"],
  "status": "dev",
  "assignee_id": "member-1",
  "sprint_id": null
}
```

All fields are optional; `assignee_id`/`sprint_id` use the outer-null pattern.
The response reports per-task successes and failures so partial application is
visible.

## Attachments gallery

### `GET /api/gallery`

Lists every attachment in the workspace with task titles and project ids, for
the project-level file browser.

## OpenAPI

### `GET /api/openapi.json`

A machine-readable OpenAPI 3 description of the public API surface.

## Due-date escalation

The server runs a periodic escalation pass (every few minutes) that creates
notifications for assignees and watchers of tasks that are overdue or due
within two days. Each task notifies once per escalation state.

## Workflow rules

Projects carry an optional `workflow_rules` document, editable in project
settings:

```json
{
  "require_assignee_to_start": true,
  "block_release_with_open_blockers": true
}
```

`require_assignee_to_start` rejects moves into `dev` without an assignee;
`block_release_with_open_blockers` rejects moves into `release` while any
blocking dependency is unfinished. The legacy key
`block_done_with_open_blockers` remains a read-compatible alias. Violations
return `400` with an explanatory message.

## Cursor pagination

`GET /api/tasks` accepts `cursor` and `limit` (max 500) parameters for
incremental syncing of large workspaces. Pages are ordered by task id; pass
the id of the last task in a page as the `cursor` of the next request until a
page returns fewer than `limit` items.

## Collaboration endpoints (Trello parity)

| Endpoint | Description |
| --- | --- |
| `GET/POST /api/tasks/{id}/checklists` | List or create checklists on a task |
| `DELETE /api/checklists/{id}` | Delete a checklist |
| `POST /api/checklists/{id}/items` | Add a checklist item |
| `PATCH/DELETE /api/checklist-items/{id}` | Toggle/rename or delete an item |
| `POST /api/tasks/{id}/vote` | Vote for a task (`{"member_id": "…"}`) |
| `DELETE /api/tasks/{task_id}/vote/{member_id}` | Remove a vote |
| `POST /api/tasks/{id}/duplicate` | Duplicate a task including checklists (votes reset) |
| `POST /api/projects/{id}/duplicate` | Duplicate a project with its tasks, labels and structure |
| `POST /api/tasks/{id}/link-attachment` | Attach an external URL (`http(s)` only) |
| `GET/POST /api/projects/{id}/automation` | List automation rules / activity log at `…/automation/log` |
| `POST /api/automation` | Create a rule — triggers: `status_change`, `task_created`, `due_approaching`, `schedule`; actions: `move_status`, `set_assignee`, `add_label`, `notify`, `create_task` |
| `PATCH/DELETE /api/automation/{id}` | Update or delete a rule |
| `GET /api/templates` | Built-in project template catalog |
| `POST /api/templates/instantiate` | Create a project from a template (`{"template_id", "key", "name"}`) |
| `GET/POST /api/presence` | List presence for a view / heartbeat (`{"view": "board"}`); entries expire after 45 s without a heartbeat |
| `POST /api/inbound-email` | **Public.** File an email as a task. Body: `{"secret", "project_key", "title", "body", "from"}`; the secret must match `PM_INBOUND_EMAIL_TOKEN` |

Tasks carry `cover_color` (hex or null), `vote_count`, `voter_ids` and
`checklist_progress: [done, total] | null` so boards can render badges without
extra requests. `PATCH /api/tasks/{id}` accepts `cover_color`.

## Email notifications

Set `PM_SMTP_URL` (`smtps://user:pass@host:465` or `smtp://host:587`) and
optionally `PM_SMTP_FROM` to email assignees on (re)assignment. Members need an
email address; email is best-effort and never blocks writes.

