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
  "version": "0.1.0"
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
