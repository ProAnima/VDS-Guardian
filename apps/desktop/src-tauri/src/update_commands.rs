//! Signed updates (ADR 0025): the hub first, the GitHub release second; an update installs only if
//! its signature matches the key built into the app, and never while a job runs.

use crate::app_settings::{Channel, SettingsStore};
use crate::hub::{HUB, PROJECT};
use guardian_core::JobRegistry;
use serde::Serialize;
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::{Emitter, Manager, Url};
use tauri_plugin_updater::{Update, UpdaterExt};

const RELEASES: &str =
    "https://github.com/ProAnima/VDS-Guardian/releases/latest/download/latest.json";
const FIRST_CHECK: Duration = Duration::from_secs(20);
const DAILY: Duration = Duration::from_secs(24 * 60 * 60);
const NOTES_MAX: usize = 4_000;

/// The update found last, kept for the Install button.
#[derive(Default)]
pub struct Updates(Mutex<Option<Update>>);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub notes: Option<String>,
    pub date: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateFailure {
    pub code: &'static str,
}

/// The minisign public key in tauri.conf.json; empty means this build does not update itself.
pub fn release_key(app: &tauri::AppHandle) -> Option<String> {
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|updater| updater.get("pubkey"))
        .and_then(|key| key.as_str())
        .map(str::trim)
        .filter(|key| !key.is_empty())
        .map(str::to_owned)
}

/// The hub's answer for the channel; GitHub's latest release only for stable, when the hub fails.
pub fn endpoints(channel: Channel) -> Vec<String> {
    let hub = format!(
        "{HUB}/v1/{PROJECT}/update/{{{{target}}}}/{{{{arch}}}}/{{{{current_version}}}}?channel={}",
        channel.as_str()
    );
    match channel {
        Channel::Stable => vec![hub, RELEASES.to_owned()],
        Channel::Beta => vec![hub],
    }
}

pub async fn check(app: &tauri::AppHandle) -> Result<Option<UpdateInfo>, UpdateFailure> {
    release_key(app).ok_or(UpdateFailure {
        code: "updates_unavailable",
    })?;
    let store = app.state::<Arc<SettingsStore>>();
    let mut settings = store.get();
    if settings.install_id.is_none() {
        settings = store
            .update(|settings| {
                settings.install_id();
            })
            .unwrap_or(settings);
        // Privacy shows the number from its first use on (`stat-number`).
        if let Some(id) = &settings.install_id {
            let _ = app.emit("install-id", id);
        }
    }
    let urls = endpoints(settings.updates_channel)
        .iter()
        .map(|url| Url::parse(url))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| UpdateFailure {
            code: "updates_unavailable",
        })?;
    let mut builder = app
        .updater_builder()
        .endpoints(urls)
        .map_err(|_| UpdateFailure {
            code: "updates_unavailable",
        })?
        .timeout(Duration::from_secs(30));
    // The install id goes with every check (upd-rollout): it is not statistics; it keeps this
    // install's place in a partial rollout, which the hub gives an install without one only at 100 %.
    if let Some(id) = settings.install_id {
        builder = builder
            .header("X-Install-Id", id)
            .map_err(|_| UpdateFailure {
                code: "updates_unavailable",
            })?;
    }
    let updater = builder.build().map_err(|_| UpdateFailure {
        code: "updates_unavailable",
    })?;
    let found = updater.check().await.map_err(|_| UpdateFailure {
        code: "update_check_failed",
    })?;
    let info = found.as_ref().map(|update| UpdateInfo {
        version: update.version.clone(),
        notes: update
            .body
            .as_deref()
            .map(|notes| notes.chars().take(NOTES_MAX).collect()),
        date: update
            .raw_json
            .get("pub_date")
            .and_then(|date| date.as_str())
            .map(|date| date.chars().take(40).collect()),
    });
    if let Ok(mut pending) = app.state::<Updates>().0.lock() {
        *pending = found;
    }
    Ok(info)
}

/// Downloads, checks the signature, installs and restarts; refused while a job runs.
pub async fn install(app: &tauri::AppHandle) -> Result<(), UpdateFailure> {
    if !app.state::<JobRegistry>().is_idle() {
        return Err(UpdateFailure {
            code: "update_busy",
        });
    }
    let update = app
        .state::<Updates>()
        .0
        .lock()
        .ok()
        .and_then(|mut pending| pending.take())
        .ok_or(UpdateFailure {
            code: "update_check_failed",
        })?;
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|_| UpdateFailure {
            code: "update_install_failed",
        })?;
    app.restart();
}

/// When updates are automatic: a quiet check 20 seconds after start and then once a day; a find is
/// announced to the window as `update-available`.
pub fn schedule(app: &tauri::AppHandle) {
    if release_key(app).is_none() || cfg!(debug_assertions) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK).await;
        loop {
            if app.state::<Arc<SettingsStore>>().get().updates_auto
                && let Ok(Some(info)) = check(&app).await
            {
                let _ = app.emit("update-available", info);
            }
            tokio::time::sleep(DAILY).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_falls_back_to_github_and_beta_asks_only_the_hub() {
        let stable = endpoints(Channel::Stable);
        assert_eq!(
            stable[0],
            "https://hub.proanima.net/v1/vds-guardian/update/{{target}}/{{arch}}/{{current_version}}?channel=stable"
        );
        assert_eq!(stable[1], RELEASES);
        assert_eq!(endpoints(Channel::Beta).len(), 1);
        assert!(endpoints(Channel::Beta)[0].ends_with("?channel=beta"));
    }
}
