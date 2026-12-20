use pm_core::{AppError, Result};
use rusqlite::Connection;

/// Applies the complete schema. All migrations are idempotent so the single
/// binary can upgrade an existing self-hosted data directory in place.
pub fn migrate_db(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;

        CREATE TABLE IF NOT EXISTS members (
            id              TEXT PRIMARY KEY,
            name            TEXT NOT NULL,
            email           TEXT NOT NULL DEFAULT '',
            role            TEXT NOT NULL DEFAULT '',
            avatar_color    TEXT NOT NULL DEFAULT '#2563eb',
            weekly_capacity REAL NOT NULL DEFAULT 40,
            created_at      TEXT NOT NULL,
            updated_at      TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS projects (
            id          TEXT PRIMARY KEY,
            key         TEXT UNIQUE NOT NULL,
            name        TEXT NOT NULL,
            description TEXT NOT NULL DEFAULT '',
            status      TEXT NOT NULL DEFAULT 'active',
            lead_id     TEXT REFERENCES members(id) ON DELETE SET NULL,
            color       TEXT NOT NULL DEFAULT '#2563eb',
            start_date  TEXT,
            due_date    TEXT,
            created_at  TEXT NOT NULL,
            updated_at  TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS sprints (
            id          TEXT PRIMARY KEY,
            project_id  TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            name        TEXT NOT NULL,
            goal        TEXT NOT NULL DEFAULT '',
            status      TEXT NOT NULL DEFAULT 'planned',
            start_date  TEXT,
            end_date    TEXT,
            created_at  TEXT NOT NULL,
            updated_at  TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS labels (
            id         TEXT PRIMARY KEY,
            name       TEXT UNIQUE NOT NULL,
            color      TEXT NOT NULL DEFAULT '#2563eb',
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS tasks (
            id           TEXT PRIMARY KEY,
            project_id   TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            sprint_id    TEXT REFERENCES sprints(id) ON DELETE SET NULL,
            parent_id    TEXT REFERENCES tasks(id) ON DELETE SET NULL,
            title        TEXT NOT NULL,
            description  TEXT NOT NULL DEFAULT '',
            status       TEXT NOT NULL DEFAULT 'backlog',
            priority     TEXT NOT NULL DEFAULT 'medium',
            kind         TEXT NOT NULL DEFAULT 'task',
            assignee_id  TEXT REFERENCES members(id) ON DELETE SET NULL,
            reporter_id  TEXT REFERENCES members(id) ON DELETE SET NULL,
            estimate     REAL NOT NULL DEFAULT 0,
            position     INTEGER NOT NULL DEFAULT 0,
            start_date   TEXT,
            due_date     TEXT,
            created_at   TEXT NOT NULL,
            updated_at   TEXT NOT NULL,
            completed_at TEXT
        );

        CREATE TABLE IF NOT EXISTS task_labels (
            task_id  TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
            label_id TEXT NOT NULL REFERENCES labels(id) ON DELETE CASCADE,
            PRIMARY KEY (task_id, label_id)
        );

        CREATE TABLE IF NOT EXISTS comments (
            id         TEXT PRIMARY KEY,
            task_id    TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
            author_id  TEXT REFERENCES members(id) ON DELETE SET NULL,
            body       TEXT NOT NULL,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS activity (
            id         TEXT PRIMARY KEY,
            project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
            task_id    TEXT REFERENCES tasks(id) ON DELETE SET NULL,
            actor_id   TEXT REFERENCES members(id) ON DELETE SET NULL,
            action     TEXT NOT NULL,
            message    TEXT NOT NULL,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS users (
            id            TEXT PRIMARY KEY,
            email         TEXT UNIQUE NOT NULL,
            name          TEXT NOT NULL,
            password_hash TEXT NOT NULL,
            role          TEXT NOT NULL DEFAULT 'member',
            member_id     TEXT REFERENCES members(id) ON DELETE SET NULL,
            created_at    TEXT NOT NULL,
            updated_at    TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS sessions (
            token      TEXT PRIMARY KEY,
            user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            created_at TEXT NOT NULL,
            expires_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS attachments (
            id           TEXT PRIMARY KEY,
            task_id      TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
            filename     TEXT NOT NULL,
            content_type TEXT NOT NULL DEFAULT 'application/octet-stream',
            size_bytes   INTEGER NOT NULL DEFAULT 0,
            storage_path TEXT NOT NULL,
            uploaded_by  TEXT REFERENCES members(id) ON DELETE SET NULL,
            created_at   TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_projects_status ON projects(status);
        CREATE INDEX IF NOT EXISTS idx_sprints_project ON sprints(project_id);
        CREATE INDEX IF NOT EXISTS idx_tasks_project ON tasks(project_id);
        CREATE INDEX IF NOT EXISTS idx_tasks_status ON tasks(status);
        CREATE INDEX IF NOT EXISTS idx_tasks_assignee ON tasks(assignee_id);
        CREATE INDEX IF NOT EXISTS idx_tasks_sprint ON tasks(sprint_id);
        CREATE INDEX IF NOT EXISTS idx_tasks_due_date ON tasks(due_date);
        CREATE INDEX IF NOT EXISTS idx_comments_task ON comments(task_id);
        CREATE INDEX IF NOT EXISTS idx_activity_created ON activity(created_at DESC);
        CREATE INDEX IF NOT EXISTS idx_users_email ON users(email);
        CREATE INDEX IF NOT EXISTS idx_sessions_user ON sessions(user_id);
        CREATE INDEX IF NOT EXISTS idx_attachments_task ON attachments(task_id);

        CREATE TABLE IF NOT EXISTS task_dependencies (
            blocker_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
            blocked_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
            created_at TEXT NOT NULL,
            PRIMARY KEY (blocker_id, blocked_id)
        );

        CREATE TABLE IF NOT EXISTS task_watchers (
            task_id    TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
            member_id  TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
            created_at TEXT NOT NULL,
            PRIMARY KEY (task_id, member_id)
        );

        CREATE TABLE IF NOT EXISTS notifications (
            id         TEXT PRIMARY KEY,
            member_id  TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
            task_id    TEXT REFERENCES tasks(id) ON DELETE CASCADE,
            kind       TEXT NOT NULL,
            message    TEXT NOT NULL,
            read_at    TEXT,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS saved_views (
            id         TEXT PRIMARY KEY,
            user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            name       TEXT NOT NULL,
            view       TEXT NOT NULL,
            filters    TEXT NOT NULL DEFAULT '{}',
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS milestones (
            id         TEXT PRIMARY KEY,
            project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            name       TEXT NOT NULL,
            date       TEXT NOT NULL,
            color      TEXT NOT NULL DEFAULT '#f59e0b',
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS api_tokens (
            id           TEXT PRIMARY KEY,
            user_id      TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            name         TEXT NOT NULL,
            token_prefix TEXT NOT NULL,
            token_hash   TEXT NOT NULL,
            created_at   TEXT NOT NULL,
            last_used_at TEXT,
            revoked_at   TEXT
        );

        CREATE TABLE IF NOT EXISTS webhooks (
            id         TEXT PRIMARY KEY,
            url        TEXT NOT NULL,
            secret     TEXT NOT NULL DEFAULT '',
            events     TEXT NOT NULL DEFAULT '*',
            active     INTEGER NOT NULL DEFAULT 1,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS webhook_deliveries (
            id          TEXT PRIMARY KEY,
            webhook_id  TEXT NOT NULL REFERENCES webhooks(id) ON DELETE CASCADE,
            event       TEXT NOT NULL,
            status      TEXT NOT NULL,
            detail      TEXT NOT NULL DEFAULT '',
            created_at  TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS auth_events (
            id         TEXT PRIMARY KEY,
            email      TEXT NOT NULL,
            kind       TEXT NOT NULL,
            detail     TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_dependencies_blocked ON task_dependencies(blocked_id);
        CREATE INDEX IF NOT EXISTS idx_notifications_member ON notifications(member_id, read_at);
        CREATE INDEX IF NOT EXISTS idx_saved_views_user ON saved_views(user_id);
        CREATE INDEX IF NOT EXISTS idx_milestones_project ON milestones(project_id);
        CREATE INDEX IF NOT EXISTS idx_api_tokens_user ON api_tokens(user_id);
        CREATE INDEX IF NOT EXISTS idx_auth_events_email ON auth_events(email, created_at);",
    )
    .map_err(|error| AppError::Internal(format!("migrate: {error}")))?;

    add_column_if_missing(conn, "tasks", "recurrence", "TEXT NOT NULL DEFAULT 'none'")?;
    add_column_if_missing(conn, "tasks", "recurrence_of", "TEXT")?;
    add_column_if_missing(conn, "comments", "updated_at", "TEXT")?;
    Ok(())
}

/// SQLite has no `ADD COLUMN IF NOT EXISTS`; inspect the table metadata first
/// so upgrades remain idempotent for existing self-hosted data directories.
fn add_column_if_missing(
    conn: &Connection,
    table: &str,
    column: &str,
    definition: &str,
) -> Result<()> {
    let mut statement = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|error| AppError::Internal(format!("inspect {table}: {error}")))?;
    let columns = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|error| AppError::Internal(format!("inspect {table}: {error}")))?
        .collect::<std::result::Result<Vec<String>, _>>()
        .map_err(|error| AppError::Internal(format!("inspect {table}: {error}")))?;
    if columns.iter().any(|name| name == column) {
        return Ok(());
    }
    conn.execute_batch(&format!(
        "ALTER TABLE {table} ADD COLUMN {column} {definition}"
    ))
    .map_err(|error| AppError::Internal(format!("migrate {table}.{column}: {error}")))?;
    Ok(())
}
