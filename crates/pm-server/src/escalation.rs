//! Periodic due-date escalation: scans for tasks approaching or past their
//! due date and creates notifications for assignees and watchers. A dedupe
//! marker in the notification message keeps each task from re-notifying for
//! the same escalation state.

use pm_store::{ConnectionManager, notifications};

const DUE_SOON_DAYS: i64 = 2;

/// Runs one escalation pass over every workspace. Errors are logged and
/// swallowed: a failed pass retries on the next tick.
pub async fn escalation_pass(pool: &deadpool::managed::Pool<ConnectionManager>) {
    let Ok(conn) = pool.get().await else {
        return;
    };
    if let Err(error) = escalate(&conn) {
        eprintln!("due-date escalation pass failed: {error}");
    }
}

fn escalate(conn: &rusqlite::Connection) -> pm_core::Result<()> {
    // Overdue: past due and unfinished. Due soon: due within the horizon.
    let mut statement = conn
        .prepare(
            "SELECT id, title, assignee_id, due_date,
                    CASE WHEN due_date < date('now') THEN 'overdue' ELSE 'due_soon' END AS state
             FROM tasks
             WHERE due_date IS NOT NULL
               AND status NOT IN ('done', 'cancelled')
               AND date(due_date) <= date('now', '+' || ?1 || ' days')",
        )
        .map_err(|error| pm_core::AppError::Internal(format!("prepare escalation: {error}")))?;
    let rows = statement
        .query_map(rusqlite::params![DUE_SOON_DAYS], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        })
        .map_err(|error| pm_core::AppError::Internal(format!("query escalation: {error}")))?;
    let mut candidates = Vec::new();
    for row in rows {
        candidates.push(
            row.map_err(|error| pm_core::AppError::Internal(format!("read escalation: {error}")))?,
        );
    }

    for (task_id, title, assignee_id, due_date, state) in candidates {
        // Recipients: the assignee plus every watcher, deduplicated.
        let mut recipients: Vec<String> = assignee_id.into_iter().collect();
        let watchers = pm_store::watchers::list_watchers(conn, &task_id).unwrap_or_default();
        for watcher in watchers {
            if !recipients.contains(&watcher) {
                recipients.push(watcher);
            }
        }
        for member_id in recipients {
            let marker = format!("escalation.{state}");
            // Skip when the same escalation notification already exists unread
            // or was sent for the current due date state.
            let already: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM notifications
                     WHERE member_id = ?1 AND task_id = ?2 AND kind = ?3
                       AND created_at > datetime('now', '-1 day')",
                    rusqlite::params![member_id, task_id, marker],
                    |row| row.get(0),
                )
                .unwrap_or(1);
            if already > 0 {
                continue;
            }
            let message = if state == "overdue" {
                format!("“{title}” is overdue (was due {due_date})")
            } else {
                format!("“{title}” is due on {due_date}")
            };
            notifications::create_notification(
                conn,
                &member_id,
                Some(&task_id),
                &marker,
                &message,
            )?;
        }
    }
    Ok(())
}

/// Spawns the hourly escalation loop. The first pass runs shortly after boot
/// so a restarted server re-notifies promptly.
pub fn spawn_escalation_loop(pool: deadpool::managed::Pool<ConnectionManager>) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(3600));
        interval.tick().await;
        loop {
            escalation_pass(&pool).await;
            interval.tick().await;
        }
    });
}
