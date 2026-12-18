//! Usage events waiting to be sent (studio standard `stat-queue`): kept while offline in
//! `<app config>/statistics-queue.json`, sent oldest first in batches of 50, dropped after seven
//! days. The file exists only while something waits, and is erased when statistics are turned off.

use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// The hub takes at most this many events a request.
pub const BATCH: usize = 50;
/// An event older than this is never sent.
const MAX_AGE_S: i64 = 7 * 86_400;
/// Bounds the file: about two days of heartbeats offline; the oldest go first.
const MAX_WAITING: usize = 600;

/// The studio's event kinds this product sends (`stat-events`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EventKind {
    Launch,
    Session,
    Updated,
    Heartbeat,
}

/// One event, with when it happened (Unix seconds) and a session's length.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub kind: EventKind,
    pub at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_s: Option<u64>,
}

impl Event {
    #[must_use]
    pub fn new(kind: EventKind, at: i64) -> Self {
        Self {
            kind,
            at,
            duration_s: None,
        }
    }
}

pub struct EventQueue {
    path: PathBuf,
    waiting: Vec<Event>,
}

impl EventQueue {
    /// Reads what an earlier run left; an unreadable file is treated as empty.
    #[must_use]
    pub fn open(config_dir: &Path) -> Self {
        let path = config_dir.join("statistics-queue.json");
        let waiting = fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self { path, waiting }
    }

    /// Adds events and forgets the ones too old to send or past the bound.
    pub fn push(&mut self, events: impl IntoIterator<Item = Event>, now: i64) {
        self.waiting.extend(events);
        self.waiting.retain(|event| now - event.at <= MAX_AGE_S);
        let extra = self.waiting.len().saturating_sub(MAX_WAITING);
        self.waiting.drain(..extra);
    }

    /// The oldest events, at most one batch.
    #[must_use]
    pub fn batch(&self) -> &[Event] {
        &self.waiting[..self.waiting.len().min(BATCH)]
    }

    /// The first `count` events were delivered.
    pub fn sent(&mut self, count: usize) {
        self.waiting.drain(..count.min(self.waiting.len()));
    }

    /// Statistics turned off: nothing that waits is ever sent.
    pub fn clear(&mut self) {
        self.waiting.clear();
    }

    /// Writes what waits atomically, or removes the file when nothing does.
    pub fn save(&self) -> std::io::Result<()> {
        if self.waiting.is_empty() {
            return match fs::remove_file(&self.path) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            };
        }
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let temporary = self.path.with_extension("json.tmp");
        fs::write(
            &temporary,
            serde_json::to_vec(&self.waiting).map_err(std::io::Error::other)?,
        )?;
        fs::rename(&temporary, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;

    #[test]
    fn waits_across_runs_and_leaves_no_file_once_sent() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let mut queue = EventQueue::open(dir.path());
        queue.push(
            [
                Event::new(EventKind::Launch, NOW),
                Event {
                    duration_s: Some(30),
                    ..Event::new(EventKind::Session, NOW + 30)
                },
            ],
            NOW + 30,
        );
        queue.save()?;
        let mut again = EventQueue::open(dir.path());
        assert_eq!(again.batch().len(), 2);
        assert_eq!(again.batch()[1].duration_s, Some(30));
        again.sent(2);
        again.save()?;
        assert!(!dir.path().join("statistics-queue.json").exists());
        Ok(())
    }

    #[test]
    fn sends_oldest_first_in_batches_and_drops_what_is_too_old()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let mut queue = EventQueue::open(dir.path());
        queue.push([Event::new(EventKind::Launch, NOW - MAX_AGE_S - 1)], NOW);
        assert!(queue.batch().is_empty());
        queue.push(
            (0..120).map(|i| Event::new(EventKind::Heartbeat, NOW + i)),
            NOW + 120,
        );
        assert_eq!(queue.batch().len(), BATCH);
        assert_eq!(queue.batch()[0].at, NOW);
        queue.sent(BATCH);
        assert_eq!(queue.batch()[0].at, NOW + 50);
        Ok(())
    }

    #[test]
    fn stays_bounded_and_clears_on_opt_out() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let mut queue = EventQueue::open(dir.path());
        let count = i64::try_from(MAX_WAITING)? + 10;
        queue.push(
            (0..count).map(|i| Event::new(EventKind::Heartbeat, NOW + i)),
            NOW + count,
        );
        assert_eq!(queue.waiting.len(), MAX_WAITING);
        assert_eq!(queue.batch()[0].at, NOW + 10);
        queue.save()?;
        queue.clear();
        queue.save()?;
        assert!(!dir.path().join("statistics-queue.json").exists());
        Ok(())
    }

    #[test]
    fn an_event_is_what_the_hub_reads() -> Result<(), Box<dyn std::error::Error>> {
        let event = Event {
            duration_s: Some(42),
            ..Event::new(EventKind::Session, NOW)
        };
        assert_eq!(
            serde_json::to_value(&event)?,
            serde_json::json!({ "kind": "session", "at": NOW, "duration_s": 42 })
        );
        assert_eq!(
            serde_json::to_value(Event::new(EventKind::Heartbeat, NOW))?,
            serde_json::json!({ "kind": "heartbeat", "at": NOW })
        );
        Ok(())
    }
}
