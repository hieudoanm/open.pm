//! SQLite storage for OpenPM.
//!
//! The store crate owns schema migrations, seed data and every SQL statement.
//! HTTP handlers compose these small repository functions instead of embedding
//! SQL in the API layer.

pub mod activity;
pub mod attachments;
pub mod auth;
pub mod connection;
pub mod dashboard;
pub mod export;
pub mod members;
pub mod migrate;
pub mod projects;
pub mod seed;
pub mod tasks;
pub mod taxonomy;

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
