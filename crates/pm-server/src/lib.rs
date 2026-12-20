//! OpenPM HTTP API server.
//!
//! Routes are deliberately thin: handlers validate identifiers and ownership,
//! while `pm-store` owns persistence and SQL.

pub mod app;
pub mod auth;
pub mod automation_hooks;
pub mod email;
pub mod email_notifications;
pub mod escalation;
pub mod handlers;
pub mod oidc;
pub mod state;

pub use state::AppState;

#[cfg(test)]
mod tests;
