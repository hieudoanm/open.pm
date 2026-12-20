//! Glue between task mutations and optional SMTP email notifications. All of
//! this is inert unless `PM_SMTP_URL` is configured.

use std::sync::Arc;

use pm_core::Task;

use crate::state::AppState;

/// Sends a plain-text email to the task assignee after (re)assignment. Cheap
/// and synchronous is fine for self-hosted SMTP; errors are logged only.
pub fn after_assignment(state: &Arc<AppState>, conn: &rusqlite::Connection, task: &Task) {
    let Some(mailer) = &state.mailer else {
        return;
    };
    let Some(assignee) = &task.assignee_id else {
        return;
    };
    crate::email::notify_members(
        mailer,
        conn,
        std::slice::from_ref(assignee),
        &format!("[OpenPM] Assigned: {}", task.title),
        &format!(
            "You were assigned to \"{}\".\n\nStatus: {}\nPriority: {}\n\n— OpenPM",
            task.title, task.status, task.priority
        ),
    );
}
