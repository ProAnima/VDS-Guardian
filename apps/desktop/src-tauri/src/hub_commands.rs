//! Settings, consent and feedback commands for the window (ADR 0025).

use crate::app_settings::{Channel, SettingsStore};
use crate::hub::{self, FeedbackError, FeedbackMeta};
use crate::usage::Usage;
use guardian_core::Timestamp;
use serde::Serialize;
use std::sync::Arc;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppView {
    pub statistics_enabled: bool,
    pub statistics_asked: Option<String>,
    pub updates_auto: bool,
    pub updates_channel: Channel,
    pub first_run_done: bool,
    pub tours: bool,
    pub version: &'static str,
    /// The commit this build was made from, shown beside the version.
    pub build: &'static str,
    pub os: &'static str,
    pub arch: &'static str,
    /// Whether this build can update itself (a release key is built in).
    pub updates_available: bool,
    /// The language picked in the installer, given once (`inst-handoff`).
    pub setup_language: Option<String>,
    /// The install's random number for Privacy (`stat-number`); none until the first need.
    pub install_id: Option<String>,
    /// The number before statistics were turned off, shown in its place until the person closes
    /// it (`stat-number-old`).
    pub previous_install_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HubFailure {
    pub code: &'static str,
    pub message: &'static str,
    pub remediation: &'static str,
}

pub fn view(store: &SettingsStore) -> AppView {
    let settings = store.get();
    AppView {
        statistics_enabled: settings.statistics_on(),
        statistics_asked: settings.statistics_asked,
        updates_auto: settings.updates_auto,
        updates_channel: settings.updates_channel,
        first_run_done: settings.first_run_done,
        tours: settings.tours,
        version: env!("CARGO_PKG_VERSION"),
        build: env!("VDS_GUARDIAN_BUILD"),
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        updates_available: false,
        setup_language: None,
        install_id: settings.install_id,
        previous_install_id: store.previous_install_id(),
    }
}

pub fn statistics(
    store: &SettingsStore,
    usage: &Arc<Usage>,
    enabled: bool,
) -> Result<AppView, HubFailure> {
    let asked = Timestamp::now()
        .map(|now| now.as_str().to_owned())
        .map_err(|_| HubFailure::storage())?;
    // Off makes a new id (stat-switch): what was sent cannot be tied to this install's later
    // update checks or to a later yes.
    store
        .update(|settings| settings.answer_statistics(enabled, asked))
        .map_err(|_| HubFailure::storage())?;
    if enabled {
        usage.consented();
    } else {
        usage.forget();
    }
    Ok(view(store))
}

pub fn updates(store: &SettingsStore, auto: bool, channel: Channel) -> Result<AppView, HubFailure> {
    store
        .update(|settings| {
            settings.updates_auto = auto;
            settings.updates_channel = channel;
        })
        .map(|_| view(store))
        .map_err(|_| HubFailure::storage())
}

pub fn tours(store: &SettingsStore, enabled: bool) -> Result<AppView, HubFailure> {
    store
        .update(|settings| settings.tours = enabled)
        .map(|_| view(store))
        .map_err(|_| HubFailure::storage())
}

pub fn first_run_done(store: &SettingsStore) -> Result<AppView, HubFailure> {
    store
        .update(|settings| settings.first_run_done = true)
        .map(|_| view(store))
        .map_err(|_| HubFailure::storage())
}

pub async fn feedback(
    message: String,
    email: Option<String>,
    lang: String,
    screen: String,
) -> Result<String, HubFailure> {
    let message = message.trim();
    let email = email
        .as_deref()
        .map(str::trim)
        .filter(|email| !email.is_empty());
    if message.is_empty()
        || message.chars().count() > 20_000
        || email.is_some_and(|email| email.len() > 254 || !email.contains('@'))
    {
        return Err(HubFailure::new("feedback_invalid"));
    }
    let meta = FeedbackMeta {
        version: env!("CARGO_PKG_VERSION"),
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        lang: short(&lang, 16),
        screen: short(&screen, 64),
    };
    let client = hub::client().ok_or_else(|| HubFailure::new("feedback_unavailable"))?;
    hub::send_feedback(&client, message, email, &meta)
        .await
        .map_err(|error| {
            HubFailure::new(match error {
                FeedbackError::Invalid => "feedback_invalid",
                FeedbackError::RateLimited => "feedback_rate_limited",
                FeedbackError::Unavailable => "feedback_unavailable",
            })
        })
}

fn short(value: &str, max: usize) -> String {
    value
        .chars()
        .filter(|char| !char.is_control())
        .take(max)
        .collect()
}

impl HubFailure {
    fn storage() -> Self {
        Self::new("local_storage_unavailable")
    }

    fn new(code: &'static str) -> Self {
        let (message, remediation) = match code {
            "feedback_invalid" => (
                "The message is empty, too long, or the reply address is not valid.",
                "Check the form and send again.",
            ),
            "feedback_rate_limited" => {
                ("Too many messages were sent recently.", "Try again later.")
            }
            "feedback_unavailable" => (
                "The message could not be sent.",
                "Check the connection; the text is kept, try again.",
            ),
            _ => (
                "Local application storage is unavailable.",
                "Check local storage and try again.",
            ),
        };
        Self {
            code,
            message,
            remediation,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning_statistics_off_gives_the_install_a_new_id() -> Result<(), Box<dyn std::error::Error>>
    {
        let dir = tempfile::tempdir()?;
        let store = Arc::new(SettingsStore::open(dir.path()));
        let usage = Arc::new(Usage::new(Arc::clone(&store), dir.path()));
        // A yes given earlier; set directly, so the test sends nothing to the hub.
        let before = store.update(|settings| {
            settings.statistics_enabled = true;
            settings.statistics_asked = Some("2026-12-18T10:00:00Z".to_owned());
            settings.install_id();
        })?;
        let shown = statistics(&store, &usage, false).map_err(|_| "turning them off failed")?;
        let after = store.get();
        assert!(!after.statistics_on());
        assert_eq!(after.statistics_asked, before.statistics_asked);
        assert!(after.install_id.is_some() && after.install_id != before.install_id);
        assert_eq!(shown.install_id, after.install_id);
        assert_eq!(shown.previous_install_id, before.install_id);
        // Every later answer to the window still has it, a second no included.
        let later = [statistics(&store, &usage, false), tours(&store, false)];
        for view in later {
            let view = view.map_err(|_| "a later change failed")?;
            assert_eq!(view.install_id, after.install_id);
            assert_eq!(view.previous_install_id, before.install_id);
        }
        Ok(())
    }

    #[test]
    fn a_first_no_leaves_the_install_id_as_it_is() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let store = Arc::new(SettingsStore::open(dir.path()));
        let usage = Arc::new(Usage::new(Arc::clone(&store), dir.path()));
        assert_eq!(view(&store).install_id, None, "nothing to show yet");
        // An update check went out with the id before the tour asked.
        let before = store.update(|settings| {
            settings.install_id();
        })?;
        let shown = statistics(&store, &usage, false).map_err(|_| "the answer was not taken")?;
        assert!(shown.statistics_asked.is_some() && !shown.statistics_enabled);
        assert_eq!(shown.install_id, before.install_id);
        assert_eq!(shown.previous_install_id, None);
        Ok(())
    }
}
