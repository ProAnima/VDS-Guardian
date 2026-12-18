//! Usage statistics (ADR 0025): only after the person said yes, only the studio's event kinds,
//! only install id, version, OS, architecture and channel. Quiet on any failure.

use crate::app_settings::SettingsStore;
use crate::hub::{self, Event, Install};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

const HEARTBEAT: Duration = Duration::from_secs(5 * 60);

pub struct Usage {
    settings: Arc<SettingsStore>,
    started: Instant,
}

impl Usage {
    #[must_use]
    pub fn new(settings: Arc<SettingsStore>) -> Self {
        Self {
            settings,
            started: Instant::now(),
        }
    }

    /// At start: a launch (and `updated` when the version changed), then a heartbeat every 5 minutes
    /// for as long as statistics stay on.
    pub fn start(self: &Arc<Self>) {
        let previous = self.settings.get().last_version;
        let current = env!("CARGO_PKG_VERSION");
        let _ = self
            .settings
            .update(|settings| settings.last_version = Some(current.to_owned()));
        let mut first = vec![Event {
            kind: "launch",
            duration_s: None,
        }];
        if previous
            .as_deref()
            .is_some_and(|version| version != current)
        {
            first.push(Event {
                kind: "updated",
                duration_s: None,
            });
        }
        let usage = Arc::clone(self);
        tauri::async_runtime::spawn(async move {
            usage.send(&first).await;
            loop {
                tokio::time::sleep(HEARTBEAT).await;
                usage
                    .send(&[Event {
                        kind: "heartbeat",
                        duration_s: None,
                    }])
                    .await;
            }
        });
    }

    /// The person just said yes: count this launch.
    pub fn consented(self: &Arc<Self>) {
        let usage = Arc::clone(self);
        tauri::async_runtime::spawn(async move {
            usage
                .send(&[Event {
                    kind: "launch",
                    duration_s: None,
                }])
                .await
        });
    }

    /// At exit: the session's length, waiting at most 3 seconds.
    pub fn finish(&self) {
        let seconds = self.started.elapsed().as_secs();
        let session = [Event {
            kind: "session",
            duration_s: Some(seconds),
        }];
        tauri::async_runtime::block_on(async {
            let _ = tokio::time::timeout(Duration::from_secs(3), self.send(&session)).await;
        });
    }

    async fn send(&self, events: &[Event]) {
        let settings = self.settings.get();
        if !settings.statistics_on() {
            return;
        }
        let Some(install_id) = settings.install_id.clone() else {
            return;
        };
        if let Some(client) = hub::client() {
            hub::send_events(
                &client,
                &Install::new(install_id, settings.updates_channel.as_str()),
                events,
            )
            .await;
        }
    }
}
