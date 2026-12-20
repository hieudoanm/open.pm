use std::path::PathBuf;

use pm_store::ConnectionManager;
use tokio::sync::broadcast;

pub struct AppState {
    pub db: deadpool::managed::Pool<ConnectionManager>,
    pub data_dir: PathBuf,
    pub events: broadcast::Sender<String>,
}

impl AppState {
    pub fn new(db: deadpool::managed::Pool<ConnectionManager>, data_dir: PathBuf) -> Self {
        let (events, _) = broadcast::channel(256);
        Self {
            db,
            data_dir,
            events,
        }
    }

    pub fn publish_workspace_change(&self) {
        let payload = serde_json::json!({
            "type": "workspace.changed",
            "at": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        })
        .to_string();
        // No subscribers is a normal condition, not an error.
        let _ = self.events.send(payload);
    }
}
