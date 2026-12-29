//! SQLite storage for OpenPM.
//!
//! The store crate owns schema migrations, seed data and every SQL statement.
//! HTTP handlers compose these small repository functions instead of embedding
//! SQL in the API layer.

pub mod activity;
pub mod attachments;
pub mod auth;
pub mod automation;
pub mod checklists;
pub mod connection;
pub mod dashboard;
pub mod dependencies;
pub mod export;
pub mod factory;
pub mod health;
pub mod import;
pub mod importers;
pub mod layouts;
pub mod members;
pub mod migrate;
pub mod milestones;
pub mod notifications;
pub mod projects;
pub mod saved_views;
pub mod search;
pub mod seed;
pub mod tasks;
pub mod taxonomy;
pub mod templates;
pub mod tokens;
pub mod votes;
pub mod watchers;
pub mod webhooks;
pub mod workspaces;

pub use connection::{ConnectionManager, data_dir};
pub use migrate::migrate_db;

pub(crate) fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

pub(crate) fn internal(context: &str, error: impl std::fmt::Display) -> pm_core::AppError {
    pm_core::AppError::Internal(format!("{context}: {error}"))
}

pub(crate) fn write_error(context: &str, error: rusqlite::Error) -> pm_core::AppError {
    let message = error.to_string();
    if message.contains("UNIQUE constraint failed") {
        pm_core::AppError::Conflict(format!("duplicate value in {context}"))
    } else if message.contains("FOREIGN KEY constraint failed") {
        pm_core::AppError::BadRequest(format!("invalid reference in {context}"))
    } else {
        internal(context, error)
    }
}

#[cfg(test)]
mod tests;

/// Lowercases bytes as hex; digest 0.11 output arrays no longer implement
/// `LowerHex` directly.
pub(crate) fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
