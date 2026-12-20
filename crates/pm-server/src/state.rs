use std::path::PathBuf;
use std::sync::Arc;

use pm_store::{ConnectionManager, webhooks};
use tokio::sync::broadcast;

pub struct AppState {
    pub db: deadpool::managed::Pool<ConnectionManager>,
    pub data_dir: PathBuf,
    pub events: broadcast::Sender<String>,
    pub oidc: crate::oidc::OidcState,
    pub presence: tokio::sync::RwLock<std::collections::HashMap<String, pm_core::PresenceEntry>>,
    pub mailer: Option<crate::email::Mailer>,
}

fn event_matches(patterns: &str, event: &str) -> bool {
    patterns.split(',').map(str::trim).any(|pattern| {
        pattern == "*"
            || pattern == event
            || pattern
                .strip_suffix(".*")
                .is_some_and(|prefix| event.starts_with(&format!("{prefix}.")))
    })
}

/// Signs the payload with the webhook secret using HMAC-SHA256, hex encoded.
fn signature(secret: &str, body: &str) -> String {
    use hmac::{Hmac, KeyInit, Mac};
    type HmacSha256 = Hmac<sha2::Sha256>;
    let mut mac = <HmacSha256 as KeyInit>::new_from_slice(secret.as_bytes())
        .unwrap_or_else(|_| unreachable!("hmac accepts any key length"));
    mac.update(body.as_bytes());
    let bytes = mac.finalize().into_bytes();
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!("sha256={hex}")
}

async fn deliver_webhooks(
    pool: deadpool::managed::Pool<ConnectionManager>,
    event: String,
    payload: serde_json::Value,
) {
    let Ok(conn) = pool.get().await else {
        return;
    };
    let Ok(hooks) = webhooks::list_active_webhooks(&conn) else {
        return;
    };
    drop(conn);
    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
    {
        Ok(client) => client,
        Err(_) => return,
    };
    for hook in hooks {
        if !event_matches(&hook.events, &event) {
            continue;
        }
        let body = payload.to_string();
        let mut request = client
            .post(&hook.url)
            .header("content-type", "application/json")
            .header("x-openpm-event", &event)
            .body(body.clone());
        if !hook.secret.is_empty() {
            request = request.header("x-openpm-signature", signature(&hook.secret, &body));
        }
        let (status, detail) = match request.send().await {
            Ok(response) if response.status().is_success() => {
                ("delivered".to_string(), response.status().to_string())
            }
            Ok(response) => ("failed".to_string(), response.status().to_string()),
            Err(error) => ("failed".to_string(), error.to_string()),
        };
        if let Ok(conn) = pool.get().await {
            let _ = webhooks::record_delivery(&conn, &hook.id, &event, &status, &detail);
        }
    }
}

impl AppState {
    pub fn new(db: deadpool::managed::Pool<ConnectionManager>, data_dir: PathBuf) -> Self {
        let (events, _) = broadcast::channel(256);
        Self {
            db,
            data_dir,
            events,
            oidc: crate::oidc::OidcState::new(),
            presence: tokio::sync::RwLock::new(std::collections::HashMap::new()),
            mailer: crate::email::mailer_from_env(),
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

    /// Broadcasts realtime invalidation and delivers webhook notifications for
    /// a successful mutation. Webhook delivery is fire-and-forget; delivery
    /// outcomes are recorded in the database for the admin audit view.
    pub fn publish_mutation(self: &Arc<Self>, method: &str, path: &str) {
        self.publish_workspace_change();
        let resource = path
            .trim_start_matches("/api/")
            .split('/')
            .next()
            .unwrap_or("workspace");
        let action = match method {
            "POST" => "created",
            "PATCH" => "updated",
            "DELETE" => "deleted",
            _ => "changed",
        };
        let event = format!("{resource}.{action}");
        let payload = serde_json::json!({
            "type": event,
            "method": method,
            "path": path,
            "at": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        });
        let pool = self.db.clone();
        tokio::spawn(deliver_webhooks(pool, event, payload));
    }

    /// Delivers one test event to a single webhook regardless of its event
    /// filter or active state, so admins can verify a receiver before enabling
    /// it. Used by the admin test endpoint.
    pub fn test_webhook(self: &Arc<Self>, webhook_id: &str) {
        let event = "webhook.test".to_string();
        let payload = serde_json::json!({
            "type": event,
            "method": "TEST",
            "path": "/api/webhooks",
            "at": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        });
        let pool = self.db.clone();
        let webhook_id = webhook_id.to_string();
        tokio::spawn(async move {
            let Ok(conn) = pool.get().await else {
                return;
            };
            let Ok(Some(hook)) = webhooks::get_webhook(&conn, &webhook_id) else {
                return;
            };
            drop(conn);
            let client = match reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(5))
                .build()
            {
                Ok(client) => client,
                Err(_) => return,
            };
            let body = payload.to_string();
            let mut request = client
                .post(&hook.url)
                .header("content-type", "application/json")
                .header("x-openpm-event", &event)
                .body(body.clone());
            if !hook.secret.is_empty() {
                request = request.header("x-openpm-signature", signature(&hook.secret, &body));
            }
            let (status, detail) = match request.send().await {
                Ok(response) if response.status().is_success() => {
                    ("delivered".to_string(), response.status().to_string())
                }
                Ok(response) => ("failed".to_string(), response.status().to_string()),
                Err(error) => ("failed".to_string(), error.to_string()),
            };
            if let Ok(conn) = pool.get().await {
                let _ = webhooks::record_delivery(&conn, &hook.id, &event, &status, &detail);
            }
        });
    }
}
