//! The desktop's own settings under the studio's shared keys (ADR 0025): statistics consent,
//! update preferences and the random install id, in `<app config>/settings.json`.

use guardian_core::Timestamp;
use proanima_client::Consent;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    #[default]
    Stable,
    Beta,
}

impl Channel {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Beta => "beta",
        }
    }
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSettings {
    /// Whether usage statistics may be sent; off until the person says yes.
    #[serde(rename = "statistics.enabled", default)]
    pub statistics_enabled: bool,
    /// When the person answered (ISO 8601); absent while the question is open.
    #[serde(
        rename = "statistics.asked",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub statistics_asked: Option<String>,
    #[serde(rename = "updates.auto", default = "yes")]
    pub updates_auto: bool,
    #[serde(rename = "updates.channel", default)]
    pub updates_channel: Channel,
    /// A random UUID made on this computer; dropped when statistics are turned off.
    #[serde(
        rename = "install_id",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub install_id: Option<String>,
    /// The version that ran last, to tell an update happened.
    #[serde(
        rename = "vds-guardian.last_version",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub last_version: Option<String>,
    /// The first-run tour was finished or skipped.
    #[serde(rename = "vds-guardian.first_run_done", default)]
    pub first_run_done: bool,
    /// Whether tours open by themselves (`tours`); "Take the tour" works either way.
    #[serde(default = "yes")]
    pub tours: bool,
    /// The `written_at` of the installer's choice already taken (`inst-handoff`).
    #[serde(
        rename = "setup.handoff",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub setup_handoff: Option<u64>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            statistics_enabled: false,
            statistics_asked: None,
            updates_auto: true,
            updates_channel: Channel::Stable,
            install_id: None,
            last_version: None,
            first_run_done: false,
            tours: true,
            setup_handoff: None,
        }
    }
}

impl AppSettings {
    /// A yes counts only with the date of the answer beside it.
    #[must_use]
    pub fn statistics_on(&self) -> bool {
        self.statistics_enabled && self.statistics_asked.is_some()
    }

    /// The install id, made once on first need.
    pub fn install_id(&mut self) -> String {
        self.install_id
            .get_or_insert_with(|| uuid::Uuid::new_v4().to_string())
            .clone()
    }

    /// The answer given in the installer's window (`inst-statistics`); the studio's shared core
    /// decides what it means. A tick left on is a yes dated `written_at`, never over an answer
    /// given here. A tick taken off turns statistics off, with a new install id (`stat-switch`).
    pub fn take_setup_statistics(&mut self, statistics: Option<bool>, written_at: u64) {
        let before = Consent {
            enabled: self.statistics_on(),
            asked: self.statistics_asked.is_some(),
            install_id: self.install_id.clone().unwrap_or_default(),
            channel: self.updates_channel.as_str().to_owned(),
        };
        let mut consent = before.clone();
        consent.take_setup(statistics);
        if consent == before {
            return;
        }
        if self.statistics_asked.is_none() {
            // A yes without a real date is no answer: the app asks.
            let Ok(date) = Timestamp::from_unix_seconds(written_at) else {
                return;
            };
            self.statistics_asked = Some(date.as_str().to_owned());
        }
        self.statistics_enabled = consent.enabled;
        self.install_id = Some(consent.install_id);
    }
}

/// The settings file and the current values, shared by every command.
pub struct SettingsStore {
    path: PathBuf,
    current: Mutex<AppSettings>,
}

impl SettingsStore {
    /// Reads the file; a missing or unreadable file gives the defaults.
    #[must_use]
    pub fn open(config_dir: &Path) -> Self {
        let path = config_dir.join("settings.json");
        let current = fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            path,
            current: Mutex::new(current),
        }
    }

    #[must_use]
    pub fn get(&self) -> AppSettings {
        self.current
            .lock()
            .map(|value| value.clone())
            .unwrap_or_default()
    }

    /// Changes the settings and writes them atomically; returns the new values.
    pub fn update(&self, change: impl FnOnce(&mut AppSettings)) -> std::io::Result<AppSettings> {
        let mut current = self
            .current
            .lock()
            .map_err(|_| std::io::Error::other("settings lock"))?;
        change(&mut current);
        write_atomically(
            &self.path,
            &serde_json::to_vec_pretty(&*current).map_err(std::io::Error::other)?,
        )?;
        Ok(current.clone())
    }
}

fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, bytes)?;
    fs::rename(&temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_follow_the_studio_standard_and_keys_are_shared()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let store = SettingsStore::open(dir.path());
        let settings = store.get();
        assert!(
            !settings.statistics_on()
                && settings.updates_auto
                && settings.updates_channel == Channel::Stable
                && settings.tours
        );
        store.update(|settings| {
            settings.statistics_enabled = true;
            settings.statistics_asked = Some("2026-12-17T10:00:00Z".to_owned());
        })?;
        let text = fs::read_to_string(dir.path().join("settings.json"))?;
        assert!(
            text.contains("\"statistics.enabled\": true")
                && text.contains("\"updates.channel\": \"stable\"")
        );
        assert!(SettingsStore::open(dir.path()).get().statistics_on());
        Ok(())
    }

    #[test]
    fn a_yes_without_the_date_of_the_answer_is_no_answer() {
        let settings = AppSettings {
            statistics_enabled: true,
            ..AppSettings::default()
        };
        assert!(!settings.statistics_on());
    }
}
