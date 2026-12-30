//! Events waiting to be sent (`stat-queue`), in one file next to the product's settings.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The hub takes at most this many in one request.
pub const BATCH: usize = 50;
/// Older ones are never sent.
pub const MAX_AGE: i64 = 7 * 86_400;
/// The most that wait; the oldest go first.
pub const MAX_WAITING: usize = 500;
/// The hub keeps one heartbeat an hour, so the queue does too.
const HOUR: i64 = 3_600;
/// A clock may run ahead of the hub's by this much.
const AHEAD: i64 = 300;
const MAX_FILE_BYTES: u64 = 128 << 10;

/// The kinds of `standard.events` that belong to statistics and updates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Launch,
    Updated,
    Heartbeat,
    Session,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub kind: Kind,
    /// Unix seconds.
    pub at: i64,
    /// A session's length, and only a session's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_s: Option<i64>,
    /// The version it happened in, set by the queue. Only for the file: a request names the
    /// version once, for all its events.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub version: String,
}

impl Event {
    pub fn new(kind: Kind, at: i64) -> Self {
        Self {
            kind,
            at,
            duration_s: None,
            version: String::new(),
        }
    }

    /// The file is input too: what the hub would refuse is not kept.
    fn is_sendable(&self, now: i64) -> bool {
        (now - MAX_AGE..=now + AHEAD).contains(&self.at)
            && match self.kind {
                Kind::Session => self.duration_s.is_some_and(|s| (0..=MAX_AGE).contains(&s)),
                _ => self.duration_s.is_none(),
            }
    }
}

/// What is kept between runs. `owner` is the install's number the events were recorded under:
/// they are never sent under another one.
#[derive(Serialize, Deserialize)]
struct Stored {
    owner: String,
    /// The version that ran last, to tell an update.
    version: String,
    events: Vec<Event>,
}

/// One request's events, all of one version.
pub struct Batch {
    /// To give back to [`Queue::sent`].
    pub last: u64,
    pub version: String,
    pub events: Vec<Event>,
}

pub struct Queue {
    path: PathBuf,
    pub owner: String,
    pub version: String,
    /// Each with a number of its own, so an answer removes what was sent and nothing else.
    waiting: Vec<(u64, Event)>,
    next: u64,
}

impl Queue {
    /// What an earlier run left; an unreadable file is an empty one.
    pub fn open(path: &Path) -> Self {
        let stored = read(path);
        let mut queue = Self {
            path: path.to_owned(),
            owner: String::new(),
            version: String::new(),
            waiting: Vec::new(),
            next: 0,
        };
        if let Some(stored) = stored {
            queue.owner = stored.owner;
            queue.version = stored.version;
            for mut event in stored.events {
                if event.version.is_empty() {
                    event.version.clone_from(&queue.version);
                }
                queue.add(event);
            }
        }
        queue
    }

    fn add(&mut self, event: Event) {
        self.waiting.push((self.next, event));
        self.next += 1;
    }

    /// Adds an event of the version that runs now.
    pub fn push(&mut self, mut event: Event, now: i64) {
        event.version.clone_from(&self.version);
        if event.kind == Kind::Heartbeat {
            // A later mark of the same hour takes the place of the one still waiting.
            self.waiting.retain(|(_, e)| {
                e.kind != Kind::Heartbeat || e.at.div_euclid(HOUR) != event.at.div_euclid(HOUR)
            });
        }
        self.add(event);
        self.trim(now);
    }

    fn trim(&mut self, now: i64) {
        self.waiting.retain(|(_, event)| event.is_sendable(now));
        let extra = self.waiting.len().saturating_sub(MAX_WAITING);
        self.waiting.drain(..extra);
    }

    /// The oldest events, at most one request's.
    pub fn batch(&mut self, now: i64) -> Option<Batch> {
        self.trim(now);
        let version = self.waiting.first()?.1.version.clone();
        let mut batch = Batch {
            last: 0,
            version,
            events: Vec::new(),
        };
        let same = |(_, event): &&(u64, Event)| event.version == batch.version;
        for (number, event) in self.waiting.iter().take(BATCH).take_while(same) {
            batch.last = *number;
            batch.events.push(Event {
                version: String::new(),
                ..event.clone()
            });
        }
        Some(batch)
    }

    /// The hub has everything up to `last`.
    pub fn sent(&mut self, last: u64) {
        self.waiting.retain(|(number, _)| *number > last);
    }

    /// Nothing that waits is ever sent, and nothing of it stays on the disk.
    pub fn erase(&mut self) -> io::Result<()> {
        self.waiting.clear();
        self.owner.clear();
        self.version.clear();
        for path in [self.path.clone(), self.temporary()] {
            match fs::remove_file(path) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        Ok(())
    }

    /// The file alone goes; what waits in memory stays.
    pub fn remove_file(&self) -> io::Result<()> {
        fs::remove_file(&self.path)
    }

    fn temporary(&self) -> PathBuf {
        self.path.with_extension("tmp")
    }

    /// Whole or not at all: a file cut short by a power failure would lose the queue.
    pub fn save(&self) -> io::Result<()> {
        let stored = Stored {
            owner: self.owner.clone(),
            version: self.version.clone(),
            events: self
                .waiting
                .iter()
                .map(|(_, event)| event.clone())
                .collect(),
        };
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(self.temporary(), serde_json::to_vec(&stored)?)?;
        fs::rename(self.temporary(), &self.path)
    }
}

fn read(path: &Path) -> Option<Stored> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;

    fn queue(name: &str) -> (Queue, PathBuf) {
        let folder =
            std::env::temp_dir().join(format!("proanima-client-{name}-{}", uuid::Uuid::new_v4()));
        (Queue::open(&folder.join("statistics.json")), folder)
    }

    fn count(queue: &mut Queue) -> usize {
        queue.waiting.len()
    }

    #[test]
    fn it_waits_across_runs() {
        let (mut first, folder) = queue("runs");
        first.owner = "me".into();
        first.version = "1.0.0".into();
        first.push(Event::new(Kind::Launch, NOW), NOW);
        let session = Event {
            duration_s: Some(30),
            ..Event::new(Kind::Session, NOW + 30)
        };
        first.push(session.clone(), NOW + 30);
        first.save().unwrap();
        let mut again = Queue::open(&folder.join("statistics.json"));
        assert_eq!(
            (again.owner.as_str(), again.version.as_str()),
            ("me", "1.0.0")
        );
        let batch = again.batch(NOW + 30).unwrap();
        assert_eq!(batch.version, "1.0.0");
        assert_eq!(batch.events, [Event::new(Kind::Launch, NOW), session]);
        again.sent(batch.last);
        assert!(again.batch(NOW + 30).is_none());
        again.erase().unwrap();
        assert!(!folder.join("statistics.json").exists());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn it_is_bounded_and_sends_the_oldest_first() {
        let (mut queue, _) = queue("bounds");
        queue.push(Event::new(Kind::Launch, NOW - MAX_AGE - 1), NOW);
        assert_eq!(count(&mut queue), 0, "too old");
        queue.push(Event::new(Kind::Launch, NOW + AHEAD + 1), NOW);
        assert_eq!(count(&mut queue), 0, "from the future");
        for i in 0..MAX_WAITING as i64 + 10 {
            queue.push(Event::new(Kind::Launch, NOW + i), NOW + i);
        }
        assert_eq!(count(&mut queue), MAX_WAITING);
        let batch = queue.batch(NOW + 600).unwrap();
        assert_eq!((batch.events.len(), batch.events[0].at), (BATCH, NOW + 10));
        queue.push(Event::new(Kind::Session, NOW), NOW);
        queue.sent(batch.last);
        assert_eq!(queue.batch(NOW + 600).unwrap().events[0].at, NOW + 60);
    }

    #[test]
    fn an_hour_without_a_network_is_one_heartbeat() {
        let (mut queue, _) = queue("hour");
        let hour = NOW - NOW % HOUR;
        for minutes in [0, 5, 10, 60, 65] {
            let at = hour + minutes * 60;
            queue.push(Event::new(Kind::Heartbeat, at), at);
        }
        let kept: Vec<i64> = queue
            .waiting
            .iter()
            .map(|(_, e)| (e.at - hour) / 60)
            .collect();
        assert_eq!(kept, [10, 65]);
    }

    #[test]
    fn a_file_someone_changed_is_checked() {
        let (queue, folder) = queue("file");
        fs::create_dir_all(&folder).unwrap();
        for text in [
            "not json".to_owned(),
            r#"{"owner":"me","version":"1","events":[{"kind":"launch","at":1,"path":"C:/x"}]}"#
                .to_owned(),
            r#"{"owner":"me","version":"1","events":[{"kind":"opened_file","at":1}]}"#.to_owned(),
            " ".repeat(MAX_FILE_BYTES as usize + 1),
        ] {
            fs::write(&queue.path, text).unwrap();
            assert!(read(&queue.path).is_none());
        }
        let long = format!(
            r#"{{"owner":"me","version":"1","events":[{{"kind":"session","at":{NOW},"duration_s":-5}}]}}"#
        );
        fs::write(&queue.path, long).unwrap();
        assert!(
            Queue::open(&queue.path).batch(NOW).is_none(),
            "a length below zero"
        );
        fs::remove_dir_all(folder).unwrap();
    }

    /// Only in the brand's repository: a copy in a product has no tokens next to it.
    #[test]
    fn every_kind_is_in_the_brands_dictionary() {
        let tokens = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tokens/tokens.json");
        let Ok(text) = fs::read_to_string(tokens) else {
            return;
        };
        let tokens: serde_json::Value = serde_json::from_str(&text).unwrap();
        for kind in [Kind::Launch, Kind::Updated, Kind::Heartbeat, Kind::Session] {
            let name = serde_json::to_value(kind).unwrap();
            let event = &tokens["standard"]["events"][name.as_str().unwrap()];
            assert_eq!(event["hub"], "accepted", "{name}");
        }
    }
}
