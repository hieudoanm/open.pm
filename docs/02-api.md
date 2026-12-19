# API

The API is JSON-only. Errors use:

```json
{ "error": "human-readable message" }
```

The current version is unauthenticated. Protect it with a reverse proxy, private
network or identity-aware proxy before exposing it beyond localhost.

## System

### `GET /api/health`

```json
{
  "status": "ok",
  "service": "open-pm",
  "version": "0.1.0"
}
```

### `GET /api/dashboard`

Returns aggregate counts, project summaries, workload and recent activity.

### `GET /api/export`

Returns the complete portable workspace representation. CLI equivalent:

```bash
pm export openpm-backup.json
```

### `POST /api/seed`

Seeds the demo workspace only when the database is empty.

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
curl 'http://localhost:8080/api/tasks?status=in_progress&search=api'
```

### `POST /api/tasks`

```json
{
  "project_id": "project-uuid",
  "title": "Implement board movement",
  "description": "Drag cards and preserve ordering.",
  "status": "todo",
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
backlog, todo, in_progress, in_review, done, cancelled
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
  "status": "in_review",
  "position": 0
}
```

This endpoint is optimized for board movement and records a `task.moved`
activity event.

### `DELETE /api/tasks/{id}`

Deletes the task, its comments and label links. Returns `204`.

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
