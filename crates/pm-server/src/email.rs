//! SMTP email notifications. Entirely optional: without `PM_SMTP_URL` the
//! module is a no-op and the application behaves exactly as before.
//!
//! Configuration:
//!   PM_SMTP_URL  smtps://user:pass@smtp.example.com:465 or smtp://host:587
//!   PM_SMTP_FROM "OpenPM <openpm@example.com>" (defaults to openpm@localhost)
//!
//! Emails are best-effort notifications for task assignment and @mentions;
//! failures are logged and never block the triggering write.

use lettre::message::Mailbox;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{Message, SmtpTransport, Transport};

#[derive(Clone)]
pub struct Mailer {
    transport: SmtpTransport,
    from: Mailbox,
}

pub fn mailer_from_env() -> Option<Mailer> {
    let url = std::env::var("PM_SMTP_URL").ok()?;
    let parsed = url::Url::parse(&url).ok()?;
    let host = parsed.host_str()?.to_string();
    let credentials = if parsed.username().is_empty() {
        None
    } else {
        Some(Credentials::new(
            parsed.username().to_string(),
            parsed.password().unwrap_or_default().to_string(),
        ))
    };
    let secure = parsed.scheme() == "smtps";
    let port = parsed.port().unwrap_or(if secure { 465 } else { 587 });
    let builder = if secure {
        SmtpTransport::relay(&host).ok()?.port(port)
    } else {
        SmtpTransport::starttls_relay(&host).ok()?.port(port)
    };
    let builder = match credentials {
        Some(credentials) => builder.credentials(credentials),
        None => builder,
    };
    let from = std::env::var("PM_SMTP_FROM")
        .unwrap_or_else(|_| "OpenPM <openpm@localhost>".to_string())
        .parse()
        .ok()?;
    Some(Mailer {
        transport: builder.build(),
        from,
    })
}

impl Mailer {
    /// Sends a plain-text notification. Errors are swallowed by callers; this
    /// is a side channel, never the source of truth.
    pub fn send(&self, to: &str, subject: &str, body: &str) -> Result<(), String> {
        let to_mailbox: Mailbox = to.parse().map_err(|error| format!("recipient: {error}"))?;
        let message = Message::builder()
            .from(self.from.clone())
            .to(to_mailbox)
            .subject(subject)
            .body(body.to_string())
            .map_err(|error| format!("build message: {error}"))?;
        self.transport
            .send(&message)
            .map(|_| ())
            .map_err(|error| format!("smtp send: {error}"))
    }
}

/// Fire-and-forget notification for a workspace mutation. Looks up recipient
/// emails for the given member ids and emails those who have one. Runs inline
/// but cheap: self-hosted SMTP on localhost is millisecond-scale, and failures
/// cost one log line.
pub fn notify_members(
    mailer: &Mailer,
    conn: &rusqlite::Connection,
    member_ids: &[String],
    subject: &str,
    body: &str,
) {
    for member_id in member_ids {
        let email: Option<String> = conn
            .query_row(
                "SELECT NULLIF(email, '') FROM members WHERE id = ?1",
                rusqlite::params![member_id],
                |row| row.get(0),
            )
            .unwrap_or(None);
        let Some(email) = email else {
            continue;
        };
        if let Err(error) = mailer.send(&email, subject, body) {
            eprintln!("email to member {member_id} failed: {error}");
        }
    }
}
