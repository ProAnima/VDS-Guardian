//! The one service the desktop talks to (ADR 0025): ProAnima Hub, for usage events and feedback.
//! Every call is bounded and quiet on failure; nothing about servers or backups is ever sent.

use crate::event_queue::Event;
use serde::Serialize;
use std::time::Duration;

pub const HUB: &str = "https://hub.proanima.net";
/// The brand's hub id of this product.
pub const PROJECT: &str = "vds-guardian";
const TIMEOUT: Duration = Duration::from_secs(10);

/// What identifies an install, and nothing else.
#[derive(Debug, Clone, Serialize)]
pub struct Install {
    pub install_id: String,
    pub version: &'static str,
    pub os: &'static str,
    pub arch: &'static str,
    pub channel: &'static str,
}

impl Install {
    #[must_use]
    pub fn new(install_id: String, channel: &'static str) -> Self {
        Self {
            install_id,
            version: env!("CARGO_PKG_VERSION"),
            os: std::env::consts::OS,
            arch: std::env::consts::ARCH,
            channel,
        }
    }
}

#[derive(Serialize)]
struct EventsBody<'a> {
    #[serde(flatten)]
    install: &'a Install,
    source: &'static str,
    events: &'a [Event],
}

pub fn client() -> Option<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(TIMEOUT)
        .user_agent(concat!("VDS-Guardian/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .build()
        .ok()
}

/// Sends up to one batch of events; false on any failure (offline, unknown project, rate limit),
/// and they stay queued.
pub async fn send_events(client: &reqwest::Client, install: &Install, events: &[Event]) -> bool {
    if events.is_empty() || events.len() > crate::event_queue::BATCH {
        return false;
    }
    let body = EventsBody {
        install,
        source: "github",
        events,
    };
    client
        .post(format!("{HUB}/v1/{PROJECT}/events"))
        .json(&body)
        .send()
        .await
        .is_ok_and(|response| response.status().is_success())
}

/// What goes with a feedback message besides its text and reply address.
#[derive(Debug, Clone, Serialize)]
pub struct FeedbackMeta {
    pub version: &'static str,
    pub os: &'static str,
    pub arch: &'static str,
    pub lang: String,
    pub screen: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum FeedbackError {
    Invalid,
    Unavailable,
    RateLimited,
}

/// Sends one message; returns the hub's id of it.
pub async fn send_feedback(
    client: &reqwest::Client,
    message: &str,
    email: Option<&str>,
    meta: &FeedbackMeta,
) -> Result<String, FeedbackError> {
    let meta = serde_json::to_string(meta).map_err(|_| FeedbackError::Invalid)?;
    let mut form = reqwest::multipart::Form::new()
        .text("message", message.to_owned())
        .text("meta", meta);
    if let Some(email) = email {
        form = form.text("email", email.to_owned());
    }
    let response = client
        .post(format!("{HUB}/v1/{PROJECT}/feedback"))
        .multipart(form)
        .send()
        .await
        .map_err(|_| FeedbackError::Unavailable)?;
    match response.status().as_u16() {
        200..=299 => {
            let body: serde_json::Value = response
                .json()
                .await
                .map_err(|_| FeedbackError::Unavailable)?;
            Ok(body
                .get("id")
                .map(|id| id.to_string().trim_matches('"').to_owned())
                .unwrap_or_default())
        }
        400 | 413 | 422 => Err(FeedbackError::Invalid),
        429 => Err(FeedbackError::RateLimited),
        _ => Err(FeedbackError::Unavailable),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event_queue::EventKind;

    #[test]
    fn an_event_carries_the_install_and_nothing_about_servers()
    -> Result<(), Box<dyn std::error::Error>> {
        let install = Install::new("8d3c…".to_owned(), "stable");
        let events = [Event {
            duration_s: Some(42),
            ..Event::new(EventKind::Session, 1_800_000_000)
        }];
        let body = serde_json::to_value(EventsBody {
            install: &install,
            source: "github",
            events: &events,
        })?;
        let keys: Vec<_> = body.as_object().ok_or("object")?.keys().cloned().collect();
        assert_eq!(
            keys,
            [
                "arch",
                "channel",
                "events",
                "install_id",
                "os",
                "source",
                "version"
            ]
        );
        assert_eq!(
            body["events"][0],
            serde_json::json!({ "kind": "session", "at": 1_800_000_000, "duration_s": 42 })
        );
        Ok(())
    }
}
