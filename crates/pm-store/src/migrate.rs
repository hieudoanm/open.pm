use crate::internal;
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

        CREATE TABLE IF NOT EXISTS checklists (
            id         TEXT PRIMARY KEY,
            task_id    TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
            title      TEXT NOT NULL,
            position   INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS checklist_items (
            id           TEXT PRIMARY KEY,
            checklist_id TEXT NOT NULL REFERENCES checklists(id) ON DELETE CASCADE,
            title        TEXT NOT NULL,
            done         INTEGER NOT NULL DEFAULT 0,
            position     INTEGER NOT NULL DEFAULT 0,
            created_at   TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS votes (
            task_id    TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
            member_id  TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
            created_at TEXT NOT NULL,
            PRIMARY KEY (task_id, member_id)
        );

        CREATE TABLE IF NOT EXISTS automation_rules (
            id             TEXT PRIMARY KEY,
            project_id     TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            name           TEXT NOT NULL,
            enabled        INTEGER NOT NULL DEFAULT 1,
            trigger_type   TEXT NOT NULL,
            trigger_config TEXT NOT NULL DEFAULT '{}',
            action_type    TEXT NOT NULL,
            action_config  TEXT NOT NULL DEFAULT '{}',
            created_at     TEXT NOT NULL,
            updated_at     TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS automation_log (
            id       TEXT PRIMARY KEY,
            rule_id  TEXT NOT NULL REFERENCES automation_rules(id) ON DELETE CASCADE,
            task_id  TEXT,
            fired_at TEXT NOT NULL,
            detail   TEXT NOT NULL DEFAULT ''
        );

        CREATE INDEX IF NOT EXISTS idx_checklists_task ON checklists(task_id);
        CREATE INDEX IF NOT EXISTS idx_checklist_items_checklist ON checklist_items(checklist_id);
        CREATE INDEX IF NOT EXISTS idx_automation_rules_project ON automation_rules(project_id);
        CREATE INDEX IF NOT EXISTS idx_automation_log_rule ON automation_log(rule_id);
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
        CREATE INDEX IF NOT EXISTS idx_auth_events_email ON auth_events(email, created_at);

        CREATE TABLE IF NOT EXISTS workspaces (
            id         TEXT PRIMARY KEY,
            name       TEXT NOT NULL,
            slug       TEXT UNIQUE NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS workspace_members (
            workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
            user_id      TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            role         TEXT NOT NULL DEFAULT 'member',
            created_at   TEXT NOT NULL,
            PRIMARY KEY (workspace_id, user_id)
        );

        CREATE TABLE IF NOT EXISTS dashboard_layouts (
            user_id      TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            workspace_id TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
            layout       TEXT NOT NULL DEFAULT '{}',
            updated_at   TEXT NOT NULL,
            PRIMARY KEY (user_id, workspace_id)
        );

        CREATE TABLE IF NOT EXISTS factory_runs (
            id                TEXT PRIMARY KEY,
            task_id           TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
            project_id        TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            member_id         TEXT REFERENCES members(id) ON DELETE SET NULL,
            claim_token_hash  TEXT NOT NULL UNIQUE,
            status            TEXT NOT NULL,
            phase             TEXT NOT NULL DEFAULT 'dev',
            attempt           INTEGER NOT NULL DEFAULT 1,
            lease_expires_at  TEXT NOT NULL,
            heartbeat_at      TEXT,
            failure_kind      TEXT,
            failure_reason    TEXT,
            created_at        TEXT NOT NULL,
            updated_at        TEXT NOT NULL,
            finished_at       TEXT
        );

        CREATE TABLE IF NOT EXISTS factory_task_controls (
            task_id      TEXT PRIMARY KEY REFERENCES tasks(id) ON DELETE CASCADE,
            needs_human  INTEGER NOT NULL DEFAULT 0,
            human_reason TEXT NOT NULL DEFAULT '',
            updated_at   TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS factory_events (
            id             TEXT PRIMARY KEY,
            task_id        TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
            run_id         TEXT REFERENCES factory_runs(id) ON DELETE SET NULL,
            actor_member_id TEXT REFERENCES members(id) ON DELETE SET NULL,
            event_type     TEXT NOT NULL,
            message        TEXT NOT NULL,
            payload        TEXT NOT NULL DEFAULT '{}',
            created_at     TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS factory_verifications (
            id                TEXT PRIMARY KEY,
            task_id           TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
            run_id            TEXT REFERENCES factory_runs(id) ON DELETE SET NULL,
            actor_member_id   TEXT REFERENCES members(id) ON DELETE SET NULL,
            commit_sha        TEXT NOT NULL DEFAULT '',
            unit_tests_passed INTEGER NOT NULL DEFAULT 0,
            e2e_tests_passed  INTEGER NOT NULL DEFAULT 0,
            unit_test_command TEXT NOT NULL DEFAULT '',
            e2e_test_command  TEXT NOT NULL DEFAULT '',
            evidence          TEXT NOT NULL DEFAULT '',
            created_at        TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_factory_runs_task ON factory_runs(task_id, status);
        CREATE UNIQUE INDEX IF NOT EXISTS idx_factory_runs_one_active ON factory_runs(task_id) WHERE status = 'active';
        CREATE INDEX IF NOT EXISTS idx_factory_runs_project ON factory_runs(project_id, status);
        CREATE INDEX IF NOT EXISTS idx_factory_runs_lease ON factory_runs(status, lease_expires_at);
        CREATE INDEX IF NOT EXISTS idx_factory_events_task ON factory_events(task_id, created_at);
        CREATE INDEX IF NOT EXISTS idx_factory_verifications_task ON factory_verifications(task_id, created_at);
        CREATE INDEX IF NOT EXISTS idx_workspace_members_user ON workspace_members(user_id);",
    )
    .map_err(|error| AppError::Internal(format!("migrate: {error}")))?;

    add_column_if_missing(conn, "tasks", "recurrence", "TEXT NOT NULL DEFAULT 'none'")?;
    add_column_if_missing(conn, "tasks", "recurrence_of", "TEXT")?;
    add_column_if_missing(conn, "comments", "updated_at", "TEXT")?;
    add_column_if_missing(conn, "projects", "workspace_id", "TEXT")?;
    add_column_if_missing(conn, "members", "workspace_id", "TEXT")?;
    add_column_if_missing(conn, "labels", "workspace_id", "TEXT")?;
    add_column_if_missing(
        conn,
        "projects",
        "workflow_rules",
        "TEXT NOT NULL DEFAULT '{}'",
    )?;
    add_column_if_missing(conn, "tasks", "cover_color", "TEXT")?;
    add_column_if_missing(conn, "attachments", "external_url", "TEXT")?;
    backfill_default_workspace(conn)?;
    migrate_factory_statuses(conn)?;
    create_search_index(conn)?;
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

/// Converts pre-factory workflow states into the canonical four project
/// columns. Unknown legacy/custom states are kept visible by moving them back
/// to backlog rather than leaving them outside the board.
fn migrate_factory_statuses(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "UPDATE tasks SET status = 'backlog'
         WHERE lower(status) IN ('backlog', 'todo', 'to_do', 'to do', 'to-do', 'triaged');
         UPDATE tasks SET status = 'dev'
         WHERE lower(status) IN ('dev', 'in_progress', 'in progress', 'in-progress', 'doing', 'development', 'implementing');
         UPDATE tasks SET status = 'test'
         WHERE lower(status) IN ('test', 'in_review', 'in review', 'in-review', 'review', 'testing', 'qa', 'verifying');
         UPDATE tasks SET status = 'release'
         WHERE lower(status) IN ('release', 'done', 'complete', 'completed', 'closed', 'released', 'cancelled', 'canceled');
         UPDATE tasks SET status = 'backlog'
         WHERE status NOT IN ('backlog', 'dev', 'test', 'release');",
    )
    .map_err(|error| AppError::Internal(format!("migrate factory statuses: {error}")))?;
    Ok(())
}

/// Every pre-tenancy database belongs to one implicit workspace. Creating it
/// lazily here keeps upgrades non-destructive: existing rows are assigned to
/// the default workspace and every existing user becomes a member.
fn backfill_default_workspace(conn: &Connection) -> Result<()> {
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM workspaces", [], |row| row.get(0))
        .map_err(|error| internal("count workspaces", error))?;
    if count > 0 {
        return Ok(());
    }
    let now = crate::now();
    conn.execute(
        "INSERT INTO workspaces (id, name, slug, created_at, updated_at)
         VALUES ('ws-default', 'Default workspace', 'default', ?1, ?1)",
        rusqlite::params![now],
    )
    .map_err(|error| internal("create default workspace", error))?;
    for table in ["projects", "members", "labels"] {
        conn.execute(
            &format!("UPDATE {table} SET workspace_id = 'ws-default' WHERE workspace_id IS NULL"),
            [],
        )
        .map_err(|error| internal(&format!("backfill {table}"), error))?;
    }
    conn.execute(
        "INSERT OR IGNORE INTO workspace_members (workspace_id, user_id, role, created_at)
         SELECT 'ws-default', id, role, ?1 FROM users",
        rusqlite::params![now],
    )
    .map_err(|error| internal("backfill workspace members", error))?;
    Ok(())
}

/// FTS5 external-content index over task titles/descriptions and comment
/// bodies. Triggers keep it in sync; `rebuild_search_index` repairs drift
/// after imports. FTS5 is compiled into SQLite by default since 3.9.
fn create_search_index(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE VIRTUAL TABLE IF NOT EXISTS search_index USING fts5(
            entity_id UNINDEXED,
            entity_type UNINDEXED,
            project_id UNINDEXED,
            title,
            body
        );

        CREATE TRIGGER IF NOT EXISTS tasks_search_insert AFTER INSERT ON tasks BEGIN
            INSERT INTO search_index (entity_id, entity_type, project_id, title, body)
            VALUES (new.id, 'task', new.project_id, new.title, new.description);
        END;
        CREATE TRIGGER IF NOT EXISTS tasks_search_update AFTER UPDATE ON tasks BEGIN
            DELETE FROM search_index WHERE entity_id = old.id AND entity_type = 'task';
            INSERT INTO search_index (entity_id, entity_type, project_id, title, body)
            VALUES (new.id, 'task', new.project_id, new.title, new.description);
        END;
        CREATE TRIGGER IF NOT EXISTS tasks_search_delete AFTER DELETE ON tasks BEGIN
            DELETE FROM search_index WHERE entity_id = old.id AND entity_type = 'task';
        END;
        CREATE TRIGGER IF NOT EXISTS comments_search_insert AFTER INSERT ON comments BEGIN
            INSERT INTO search_index (entity_id, entity_type, project_id, title, body)
            SELECT new.id, 'comment', t.project_id, '', new.body
            FROM tasks t WHERE t.id = new.task_id;
        END;
        CREATE TRIGGER IF NOT EXISTS comments_search_delete AFTER DELETE ON comments BEGIN
            DELETE FROM search_index WHERE entity_id = old.id AND entity_type = 'comment';
        END;
        CREATE TRIGGER IF NOT EXISTS projects_search_insert AFTER INSERT ON projects BEGIN
            INSERT INTO search_index (entity_id, entity_type, project_id, title, body)
            VALUES (new.id, 'project', new.id, new.name, new.description);
        END;
        CREATE TRIGGER IF NOT EXISTS projects_search_update AFTER UPDATE ON projects BEGIN
            DELETE FROM search_index WHERE entity_id = old.id AND entity_type = 'project';
            INSERT INTO search_index (entity_id, entity_type, project_id, title, body)
            VALUES (new.id, 'project', new.id, new.name, new.description);
        END;
        CREATE TRIGGER IF NOT EXISTS projects_search_delete AFTER DELETE ON projects BEGIN
            DELETE FROM search_index WHERE entity_id = old.id AND entity_type = 'project';
        END;",
    )
    .map_err(|error| AppError::Internal(format!("create search index: {error}")))?;
    // Existing rows predate the triggers; rebuild once when the index is empty.
    let indexed: i64 = conn
        .query_row("SELECT COUNT(*) FROM search_index", [], |row| row.get(0))
        .unwrap_or(0);
    let tasks: i64 = conn
        .query_row("SELECT COUNT(*) FROM tasks", [], |row| row.get(0))
        .unwrap_or(0);
    if indexed == 0 && tasks > 0 {
        rebuild_search_index(conn)?;
    }
    Ok(())
}

/// Rebuilds the FTS index from source tables. Idempotent and cheap at
/// self-hosted scale; used after migrations and workspace imports.
pub fn rebuild_search_index(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "DELETE FROM search_index;
         INSERT INTO search_index (entity_id, entity_type, project_id, title, body)
         SELECT id, 'task', project_id, title, description FROM tasks;
         INSERT INTO search_index (entity_id, entity_type, project_id, title, body)
         SELECT c.id, 'comment', t.project_id, '', c.body
         FROM comments c JOIN tasks t ON t.id = c.task_id;
         INSERT INTO search_index (entity_id, entity_type, project_id, title, body)
         SELECT id, 'project', id, name, description FROM projects;",
    )
    .map_err(|error| AppError::Internal(format!("rebuild search index: {error}")))?;
    Ok(())
}
