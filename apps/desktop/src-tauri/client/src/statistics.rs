//! Usage statistics: `launch` (and `updated` after an update), a `heartbeat` every five minutes,
//! `session` with its length when the product closes.

use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::consent::Consent;
use crate::hub::{arch, os, Hub, Transport};
use crate::queue::{Batch, Event, Kind, Queue, MAX_AGE};

/// How often [`Statistics::beat`] is due.
pub const BEAT: Duration = Duration::from_secs(5 * 60);
/// A server that asks to wait longer is asked again after this all the same.
const LONGEST_WAIT: u64 = 6 * 3_600;

/// One for the whole product, shared by the background task and the settings.
///
/// The product calls [`beat`](Self::beat) at its start, after every answer of the person and then
/// each time the returned pause is over; [`erase`](Self::erase) as soon as statistics are turned
/// off and the "no" is in the settings; [`finish`](Self::finish) when it closes. `consent` is read
/// again around every request, so a "no" stops a queue half sent.
///
/// One process owns the file: two would send the same events twice.
pub struct Statistics {
    hub: Hub,
    source: Option<&'static str>,
    state: Mutex<State>,
    sending: AtomicBool,
    /// Unix seconds, for the events.
    clock: fn() -> i64,
    /// Seconds that only go forward, for lengths: the clock may be put right during a run.
    uptime: fn() -> i64,
}

struct State {
    queue: Queue,
    /// This run was counted under the queue's owner.
    launched: bool,
    /// When the counted run began, in `uptime`.
    since: i64,
    finished: bool,
    /// How many times [`Statistics::erase`] was called. An answer read before the last one is out
    /// of date, whatever it says.
    erased: u64,
}

impl State {
    /// Whether statistics are on under `install_id`. If not, everything recorded goes; under a new
    /// number the run is counted from its beginning again.
    fn stands(&mut self, consent: &Consent, install_id: &str) -> bool {
        let on = consent.is_on() && consent.install_id == install_id;
        if !on || self.queue.owner != install_id {
            let _ = self.queue.erase();
            self.launched = false;
            if on {
                self.queue.owner = install_id.into();
            }
        }
        on
    }
}

#[derive(Serialize)]
struct Body<'a> {
    install_id: &'a str,
    version: &'a str,
    os: &'static str,
    arch: &'static str,
    channel: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<&'static str>,
    events: &'a [Event],
}

struct Sending<'a>(&'a AtomicBool);

impl Drop for Sending<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| i64::try_from(time.as_secs()).unwrap_or(i64::MAX))
}

fn uptime() -> i64 {
    static START: OnceLock<Instant> = OnceLock::new();
    let seconds = START.get_or_init(Instant::now).elapsed().as_secs();
    i64::try_from(seconds).unwrap_or(i64::MAX)
}

impl Statistics {
    /// `file` belongs to this crate alone; it exists only while statistics are on.
    #[must_use]
    pub fn open(hub: Hub, file: &Path) -> Self {
        Self::with_clock(hub, file, now, uptime)
    }

    fn with_clock(hub: Hub, file: &Path, clock: fn() -> i64, uptime: fn() -> i64) -> Self {
        Self {
            hub,
            source: None,
            state: Mutex::new(State {
                queue: Queue::open(file),
                launched: false,
                since: 0,
                finished: false,
                erased: 0,
            }),
            sending: AtomicBool::new(false),
            clock,
            uptime,
        }
    }

    /// Where this copy came from: `site`, `github` or `store`. The hub keeps the first one.
    #[must_use]
    pub fn source(mut self, source: &'static str) -> Self {
        self.source = Some(source);
        self
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Records this beat and sends what waits, oldest first. Returns the pause before the next.
    pub async fn beat<T: Transport>(
        &self,
        transport: &T,
        consent: impl Fn() -> Consent,
    ) -> Duration {
        // One request at a time: two would send the same events twice.
        if self.sending.swap(true, Ordering::SeqCst) {
            return BEAT;
        }
        let _sending = Sending(&self.sending);
        // Counted before the answer is read: a "no" between the two is seen.
        let erased = self.state().erased;
        let Some(answer) = self.record(erased, &consent()) else {
            return BEAT;
        };
        loop {
            let batch = self.state().queue.batch((self.clock)());
            let Some(batch) = batch else {
                return BEAT;
            };
            let Some(request) = self.request(&answer, &batch) else {
                return BEAT;
            };
            let reply = transport.send(request).await;
            let status = reply.as_ref().map_or(0, |reply| reply.status);
            // The answer may have changed while the request was out.
            let erased = self.state().erased;
            let consent = consent();
            let mut state = self.state();
            let stands = state.erased == erased && state.stands(&consent, &answer.install_id);
            if stands && is_final(status) {
                state.queue.sent(batch.last);
                if state.queue.save().is_err() {
                    // The old file still holds what was just sent: better none than twice.
                    let _ = state.queue.remove_file();
                }
            } else {
                let asked = reply.ok().and_then(|reply| reply.retry_after).unwrap_or(0);
                return BEAT.max(Duration::from_secs(asked.min(LONGEST_WAIT)));
            }
        }
    }

    fn request(&self, answer: &Consent, batch: &Batch) -> Option<crate::hub::Request> {
        let mut request = self.hub.request("POST", "events", 20);
        request
            .headers
            .push(("Content-Type", "application/json".into()));
        request.body = serde_json::to_vec(&Body {
            install_id: &answer.install_id,
            version: &batch.version,
            os: os(),
            arch: arch(),
            channel: &answer.channel,
            source: self.source,
            events: &batch.events,
        })
        .ok()?;
        Some(request)
    }

    /// Adds this beat's events; `None` when nothing may be sent.
    fn record(&self, erased: u64, consent: &Consent) -> Option<Consent> {
        let now = (self.clock)();
        let mut state = self.state();
        if state.erased != erased || !state.stands(consent, &consent.install_id) || state.finished {
            return None;
        }
        if state.launched {
            state.queue.push(Event::new(Kind::Heartbeat, now), now);
        } else {
            let before = std::mem::replace(&mut state.queue.version, self.hub.version().into());
            state.queue.push(Event::new(Kind::Launch, now), now);
            if !before.is_empty() && before != self.hub.version() {
                state.queue.push(Event::new(Kind::Updated, now), now);
            }
            state.launched = true;
            state.since = (self.uptime)();
        }
        let _ = state.queue.save();
        Some(consent.clone())
    }

    /// Statistics were turned off: what waits goes at once, with its file. Save the "no" first;
    /// with a "yes" still in the settings the run would be counted again from its launch.
    ///
    /// # Errors
    /// The file could not be removed. Its events are not sent all the same: they are another
    /// number's.
    pub fn erase(&self) -> io::Result<()> {
        let mut state = self.state();
        state.erased += 1;
        state.launched = false;
        state.queue.erase()
    }

    /// The product closes: the session joins the queue and leaves with the next start. Does not
    /// touch the network, so closing takes no longer. After it nothing more is recorded.
    pub fn finish(&self, consent: &Consent) {
        let now = (self.clock)();
        let mut state = self.state();
        let on = state.stands(consent, &consent.install_id);
        if on && state.launched && !state.finished {
            let session = Event {
                duration_s: Some(((self.uptime)() - state.since).clamp(0, MAX_AGE)),
                ..Event::new(Kind::Session, now)
            };
            state.queue.push(session, now);
            let _ = state.queue.save();
        }
        state.finished = true;
    }

    /// The product did not close after all, as when an update's installer could not be started:
    /// what follows is a new session of the same run.
    pub fn resume(&self) {
        let mut state = self.state();
        if std::mem::take(&mut state.finished) {
            state.since = (self.uptime)();
        }
    }
}

/// The hub has the events (202, or 204 when the project keeps none), or will never take them:
/// 400, 413 and 422 are about the events themselves, and sending them again would hold back all
/// the others. Any other answer, a 200 included, may come from a proxy on the way, so the events
/// wait, as they do without a network.
fn is_final(status: u16) -> bool {
    matches!(status, 202 | 204 | 400 | 413 | 422)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::path::PathBuf;

    use serde_json::{json, Value};

    use super::*;
    use crate::hub::{Reply, Request, Unreachable};
    use crate::new_install_id;
    use crate::tests::run;

    const NOW: i64 = 1_800_000_000;
    thread_local! {
        static CLOCK: Cell<i64> = const { Cell::new(NOW) };
        /// How far the computer's clock is off.
        static WRONG: Cell<i64> = const { Cell::new(0) };
    }

    fn clock() -> i64 {
        CLOCK.get() + WRONG.get()
    }

    fn uptime() -> i64 {
        CLOCK.get()
    }

    /// Answers as told and remembers the bodies; `during` runs while a request is out.
    struct FakeHub<F: Fn() + Sync = fn()> {
        status: Mutex<u16>,
        retry_after: Option<u64>,
        seen: Mutex<Vec<Value>>,
        during: F,
    }

    fn hub(status: u16) -> FakeHub {
        FakeHub {
            status: Mutex::new(status),
            retry_after: None,
            seen: Mutex::new(Vec::new()),
            during: || {},
        }
    }

    impl<F: Fn() + Sync> FakeHub<F> {
        fn kinds(&self) -> Vec<String> {
            let seen = std::mem::take(&mut *self.seen.lock().unwrap());
            seen.iter()
                .flat_map(|body| body["events"].as_array().unwrap().clone())
                .map(|event| event["kind"].as_str().unwrap().to_owned())
                .collect()
        }
    }

    impl<F: Fn() + Sync> Transport for FakeHub<F> {
        async fn send(&self, request: Request) -> Result<Reply, Unreachable> {
            (self.during)();
            let status = *self.status.lock().unwrap();
            if status == 0 {
                return Err(Unreachable);
            }
            assert_eq!(request.url, "https://hub.proanima.net/v1/demo/events");
            self.seen
                .lock()
                .unwrap()
                .push(serde_json::from_slice(&request.body).unwrap());
            Ok(Reply {
                status,
                retry_after: self.retry_after,
                body: Vec::new(),
            })
        }
    }

    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            CLOCK.set(NOW);
            WRONG.set(0);
            Self(std::env::temp_dir().join(format!("proanima-client-{}", new_install_id())))
        }
        fn file(&self) -> PathBuf {
            self.0.join("statistics.json")
        }
        fn start(&self, version: &str) -> Statistics {
            Statistics::with_clock(Hub::new("demo", version), &self.file(), clock, uptime)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn yes() -> Consent {
        Consent {
            enabled: true,
            asked: true,
            install_id: new_install_id(),
            channel: "beta".into(),
        }
    }

    #[test]
    fn nothing_is_recorded_or_sent_before_the_answer_and_after_a_no() {
        let folder = Folder::new();
        let (statistics, hub) = (folder.start("1.0.0"), hub(202));
        for (enabled, asked) in [(false, false), (true, false), (false, true)] {
            let consent = Consent {
                enabled,
                asked,
                ..yes()
            };
            assert_eq!(run(statistics.beat(&hub, || consent.clone())), BEAT);
            statistics.finish(&consent);
            assert!(
                hub.kinds().is_empty() && !folder.0.exists(),
                "{enabled} {asked}"
            );
        }
    }

    #[test]
    fn a_run_is_a_launch_heartbeats_and_a_session() {
        let folder = Folder::new();
        let consent = yes();
        let (statistics, hub) = (folder.start("1.0.0"), hub(202));
        run(statistics.beat(&hub, || consent.clone()));
        let body = hub.seen.lock().unwrap()[0].clone();
        assert_eq!(
            body,
            json!({
                "install_id": consent.install_id, "version": "1.0.0", "os": os(), "arch": arch(),
                "channel": "beta", "events": [{ "kind": "launch", "at": NOW }],
            }),
            "this and nothing else (stat-content)"
        );
        CLOCK.set(NOW + 300);
        run(statistics.beat(&hub, || consent.clone()));
        CLOCK.set(NOW + 420);
        statistics.finish(&consent);
        assert_eq!(
            hub.kinds(),
            ["launch", "heartbeat"],
            "closing sends nothing itself"
        );
        run(statistics.beat(&hub, || consent.clone()));
        assert!(hub.kinds().is_empty(), "closed is closed");

        CLOCK.set(NOW + 9_000);
        run(folder.start("1.0.0").beat(&hub, || consent.clone()));
        let seen = hub.seen.lock().unwrap()[0]["events"].clone();
        assert_eq!(
            seen[0],
            json!({ "kind": "session", "at": NOW + 420, "duration_s": 420 })
        );
        assert_eq!(seen[1]["kind"], "launch");
    }

    #[test]
    fn a_new_version_is_told_once() {
        let folder = Folder::new();
        let consent = yes();
        let hub = hub(202);
        for (version, kinds) in [
            ("1.0.0", vec!["launch"]),
            ("1.0.1", vec!["launch", "updated"]),
            ("1.0.1", vec!["launch"]),
        ] {
            run(folder.start(version).beat(&hub, || consent.clone()));
            assert_eq!(hub.kinds(), kinds, "{version}");
        }
    }

    #[test]
    fn events_wait_without_the_hub_and_go_when_it_is_back() {
        let folder = Folder::new();
        let consent = yes();
        let hub = hub(0);
        // No network, busy, a proxy's page in place of the hub: each run leaves its launch.
        for status in [0, 503, 302, 404, 200] {
            *hub.status.lock().unwrap() = status;
            run(folder.start("1.0.0").beat(&hub, || consent.clone()));
        }
        hub.kinds();
        *hub.status.lock().unwrap() = 202;
        run(folder.start("1.0.0").beat(&hub, || consent.clone()));
        assert_eq!(hub.kinds(), ["launch"; 6]);
        *hub.status.lock().unwrap() = 422;
        run(folder.start("1.0.0").beat(&hub, || consent.clone()));
        hub.kinds();
        *hub.status.lock().unwrap() = 202;
        run(folder.start("1.0.0").beat(&hub, || consent.clone()));
        assert_eq!(
            hub.kinds(),
            ["launch"],
            "what the hub refused is not repeated"
        );
    }

    #[test]
    fn the_hub_may_ask_for_a_longer_pause() {
        let folder = Folder::new();
        let consent = yes();
        for (asked, pause) in [
            (10, BEAT.as_secs()),
            (3_000, 3_000),
            (u64::MAX, LONGEST_WAIT),
        ] {
            let hub = FakeHub {
                retry_after: Some(asked),
                ..hub(429)
            };
            let next = run(folder.start("1.0.0").beat(&hub, || consent.clone()));
            assert_eq!(next.as_secs(), pause);
        }
    }

    #[test]
    fn a_long_queue_goes_in_parts_and_a_no_stops_it() {
        let folder = Folder::new();
        let settings = Mutex::new(yes());
        let consent = || settings.lock().unwrap().clone();
        let offline = hub(0);
        for run_number in 0..120 {
            CLOCK.set(NOW + run_number);
            run(folder.start("1.0.0").beat(&offline, consent));
        }
        let statistics = folder.start("1.0.0");
        let refusing = FakeHub {
            status: Mutex::new(202),
            retry_after: None,
            seen: Mutex::new(Vec::new()),
            during: || settings.lock().unwrap().answer(false),
        };
        run(statistics.beat(&refusing, consent));
        assert_eq!(
            refusing.seen.lock().unwrap().len(),
            1,
            "the second part never left"
        );
        assert!(!folder.file().exists());

        // Yes again: a new number, counted from a launch, without the old events.
        settings.lock().unwrap().answer(true);
        let hub = hub(202);
        run(statistics.beat(&hub, consent));
        assert_eq!(
            hub.seen.lock().unwrap()[0]["install_id"],
            json!(consent().install_id)
        );
        assert_eq!(hub.kinds(), ["launch"]);
    }

    #[test]
    fn a_queue_is_never_sent_under_another_number() {
        let folder = Folder::new();
        run(folder.start("1.0.0").beat(&hub(0), yes));
        let mine = yes();
        let hub = hub(202);
        run(folder.start("1.0.1").beat(&hub, || mine.clone()));
        assert_eq!(
            hub.kinds(),
            ["launch"],
            "neither the other's launch nor its version"
        );
    }

    #[test]
    fn turning_it_off_erases_the_file_at_once() {
        let folder = Folder::new();
        let consent = yes();
        let statistics = folder.start("1.0.0");
        run(statistics.beat(&hub(0), || consent.clone()));
        assert!(folder.file().exists());
        statistics.erase().unwrap();
        assert!(!folder.file().exists());
    }

    #[test]
    fn closing_while_a_request_is_out_keeps_the_session() {
        let folder = Folder::new();
        let consent = yes();
        let statistics = folder.start("1.0.0");
        let closing = FakeHub {
            status: Mutex::new(202),
            retry_after: None,
            seen: Mutex::new(Vec::new()),
            during: || statistics.finish(&consent),
        };
        run(statistics.beat(&closing, || consent.clone()));
        let kinds = closing.kinds();
        assert_eq!(
            kinds,
            ["launch", "session"],
            "the launch once, the session kept"
        );
    }

    #[test]
    fn a_no_between_reading_the_answer_and_recording_is_seen() {
        let folder = Folder::new();
        let statistics = folder.start("1.0.0");
        let consent = yes();
        let hub = hub(202);
        // The answer was read as "yes"; before it is used, the person says no.
        let late = || {
            statistics.erase().unwrap();
            consent.clone()
        };
        run(statistics.beat(&hub, late));
        assert!(hub.kinds().is_empty() && !folder.file().exists());

        // The same while a request is out: nothing is written back under the old number.
        let calls = Cell::new(0);
        let late = || {
            calls.set(calls.get() + 1);
            if calls.get() == 2 {
                statistics.erase().unwrap();
            }
            consent.clone()
        };
        run(statistics.beat(&hub, late));
        assert_eq!(hub.kinds(), ["launch"]);
        assert!(!folder.file().exists());
    }

    #[test]
    fn events_leave_with_the_version_that_made_them() {
        let folder = Folder::new();
        let consent = yes();
        let hub = hub(202);
        let old = folder.start("1.0.0");
        run(old.beat(&hub, || consent.clone()));
        CLOCK.set(NOW + 60);
        old.finish(&consent);
        hub.kinds();
        run(folder.start("2.0.0").beat(&hub, || consent.clone()));
        let seen = std::mem::take(&mut *hub.seen.lock().unwrap());
        let told: Vec<_> = seen
            .iter()
            .map(|body| (body["version"].clone(), body["events"].clone()))
            .collect();
        let at = NOW + 60;
        assert_eq!(
            told,
            [
                (
                    json!("1.0.0"),
                    json!([{ "kind": "session", "at": at, "duration_s": 60 }])
                ),
                (
                    json!("2.0.0"),
                    json!([{ "kind": "launch", "at": at }, { "kind": "updated", "at": at }])
                ),
            ]
        );
    }

    #[test]
    fn a_clock_put_right_is_not_a_long_session() {
        let folder = Folder::new();
        let consent = yes();
        let statistics = folder.start("1.0.0");
        let hub = hub(202);
        WRONG.set(-5 * 86_400);
        run(statistics.beat(&hub, || consent.clone()));
        WRONG.set(0);
        CLOCK.set(NOW + 60);
        statistics.finish(&consent);
        hub.seen.lock().unwrap().clear();
        run(folder.start("1.0.0").beat(&hub, || consent.clone()));
        let seen = hub.seen.lock().unwrap()[0]["events"][0].clone();
        assert_eq!(
            seen,
            json!({ "kind": "session", "at": NOW + 60, "duration_s": 60 })
        );
    }

    #[test]
    fn a_product_that_did_not_close_goes_on() {
        let folder = Folder::new();
        let consent = yes();
        let statistics = folder.start("1.0.0");
        let hub = hub(202);
        run(statistics.beat(&hub, || consent.clone()));
        CLOCK.set(NOW + 100);
        statistics.finish(&consent);
        statistics.resume();
        CLOCK.set(NOW + 400);
        run(statistics.beat(&hub, || consent.clone()));
        assert_eq!(hub.kinds(), ["launch", "session", "heartbeat"]);
        CLOCK.set(NOW + 500);
        statistics.finish(&consent);
        run(folder.start("1.0.0").beat(&hub, || consent.clone()));
        let seen = hub.seen.lock().unwrap()[0]["events"][0].clone();
        assert_eq!(seen["duration_s"], 400, "from where it went on");
    }

    #[test]
    fn what_was_sent_does_not_come_back_from_a_file_that_cannot_be_written() {
        let folder = Folder::new();
        let consent = yes();
        run(folder.start("1.0.0").beat(&hub(0), || consent.clone()));
        let hub = hub(202);
        let statistics = folder.start("1.0.0");
        // A folder in the place of the temporary file: writing fails, as on a full disk.
        let blocked = folder.file().with_extension("tmp");
        std::fs::create_dir_all(&blocked).unwrap();
        run(statistics.beat(&hub, || consent.clone()));
        assert_eq!(hub.kinds(), ["launch", "launch"]);
        assert!(!folder.file().exists());
    }
}
