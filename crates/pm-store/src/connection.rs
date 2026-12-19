use std::path::PathBuf;

/// Returns OpenPM's data directory: `$PM_DATA` or `~/.open.pm`.
pub fn data_dir() -> PathBuf {
    let configured = std::env::var("PM_DATA").unwrap_or_default();
    if configured.is_empty() {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
        PathBuf::from(home).join(".open.pm")
    } else {
        PathBuf::from(configured)
    }
}

pub struct ConnectionManager {
    pub path: PathBuf,
}

impl deadpool::managed::Manager for ConnectionManager {
    type Type = rusqlite::Connection;
    type Error = rusqlite::Error;

    async fn create(&self) -> std::result::Result<Self::Type, Self::Error> {
        let conn = rusqlite::Connection::open(&self.path)?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        Ok(conn)
    }

    async fn recycle(
        &self,
        _: &mut Self::Type,
        _: &deadpool::managed::Metrics,
    ) -> deadpool::managed::RecycleResult<Self::Error> {
        Ok(())
    }
}
