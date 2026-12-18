//! Usage statistics (ADR 0025): only after the person said yes, only the studio's event kinds,
//! only install id, version, OS, architecture and channel. Events wait in a queue while the hub
//! cannot be reached (`stat-queue`); turning statistics off erases it (`stat-switch`).

use crate::app_settings::SettingsStore;
use crate::event_queue::{BATCH, Event, EventKind, EventQueue};
use crate::hub::{self, Install};
use std::{
    path::Path,
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const HEARTBEAT: Duration = Duration::from_secs(5 * 60);
/// Batches sent in one go: everything the queue can hold.
const MAX_BATCHES: usize = 600 / BATCH;

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
        })
}

pub struct Usage {
    settings: Arc<SettingsStore>,
    queue: tokio::sync::Mutex<EventQueue>,
    started: Instant,
}

impl Usage {
    #[must_use]
    pub fn new(settings: Arc<SettingsStore>, config_dir: &Path) -> Self {
        Self {
            settings,
            queue: tokio::sync::Mutex::new(EventQueue::open(config_dir)),
            started: Instant::now(),
        }
    }

    /// At start: a launch (and `updated` when the version changed), then a heartbeat every 5 minutes
    /// for as long as statistics stay on. Each one also sends what an earlier run left waiting.
    pub fn start(self: &Arc<Self>) {
        let previous = self.settings.get().last_version;
        let current = env!("CARGO_PKG_VERSION");
        let _ = self
            .settings
            .update(|settings| settings.last_version = Some(current.to_owned()));
        let mut first = vec![Event::new(EventKind::Launch, now())];
        if previous
            .as_deref()
            .is_some_and(|version| version != current)
        {
            first.push(Event::new(EventKind::Updated, now()));
        }
        let usage = Arc::clone(self);
        tauri::async_runtime::spawn(async move {
            usage.record(first).await;
            loop {
                tokio::time::sleep(HEARTBEAT).await;
                usage
                    .record(vec![Event::new(EventKind::Heartbeat, now())])
                    .await;
            }
        });
    }

    /// The person just said yes: count this launch.
    pub fn consented(self: &Arc<Self>) {
        let usage = Arc::clone(self);
        tauri::async_runtime::spawn(async move {
            usage
                .record(vec![Event::new(EventKind::Launch, now())])
                .await;
        });
    }

    /// The person turned statistics off: what waits is erased at once.
    pub fn forget(self: &Arc<Self>) {
        let usage = Arc::clone(self);
        tauri::async_runtime::spawn(async move {
            let mut queue = usage.queue.lock().await;
            queue.clear();
            let _ = queue.save();
        });
    }

    /// At exit: the session's length, waiting at most 3 seconds; unsent, it waits for the next run.
    pub fn finish(&self) {
        let session = Event {
            duration_s: Some(self.started.elapsed().as_secs()),
            ..Event::new(EventKind::Session, now())
        };
        tauri::async_runtime::block_on(async {
            let _ = tokio::time::timeout(Duration::from_secs(3), self.record(vec![session])).await;
        });
    }

    /// Queues the events (saved before anything is sent), then sends the queue oldest first.
    async fn record(&self, events: Vec<Event>) {
        let mut queue = self.queue.lock().await;
        if !self.settings.get().statistics_on() {
            queue.clear();
            let _ = queue.save();
            return;
        }
        queue.push(events, now());
        let _ = queue.save();
        let Some(client) = hub::client() else { return };
        for _ in 0..MAX_BATCHES {
            let settings = self.settings.get();
            let Some(install_id) = settings
                .install_id
                .clone()
                .filter(|_| settings.statistics_on())
            else {
                break;
            };
            let install = Install::new(install_id, settings.updates_channel.as_str());
            let batch = queue.batch();
            let count = batch.len();
            if count == 0 || !hub::send_events(&client, &install, batch).await {
                break;
            }
            queue.sent(count);
            let _ = queue.save();
        }
    }
}
