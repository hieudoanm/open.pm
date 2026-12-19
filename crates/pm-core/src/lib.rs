//! Shared OpenPM domain types.
//!
//! `pm-core` is deliberately small: it contains the API wire model and the
//! error type shared by storage, HTTP handlers, tests and client tooling.

pub mod models;

pub use models::*;

#[cfg(test)]
mod tests;
