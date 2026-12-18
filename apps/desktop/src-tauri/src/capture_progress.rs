//! Progress of a running capture for the window (ADR 0023): the `capture-progress` event, at most
//! four times a second, until the capture ends.

use guardian_core::RunId;
use guardian_ssh::TransferProgress;
use serde::Serialize;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use tauri::Emitter;

const INTERVAL: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProgressEvent<'a> {
    run_id: &'a str,
    /// `preparing` (connect and checks), `receiving` (the archive stream), `securing` (encrypt,
    /// verify, sign and seal on this computer).
    phase: &'static str,
    bytes: u64,
    elapsed_ms: u64,
}

/// Emits progress from a background thread; dropping it stops the thread.
pub struct ProgressReporter {
    stop: Arc<AtomicBool>,
}

impl ProgressReporter {
    pub fn start(app: tauri::AppHandle, run_id: RunId, progress: Arc<TransferProgress>) -> Self {
        Self::start_as(app, "capture-progress", run_id, progress)
    }

    /// The same progress under another event name (`transfer-progress` for file transfers).
    pub fn start_as(
        app: tauri::AppHandle,
        event: &'static str,
        run_id: RunId,
        progress: Arc<TransferProgress>,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        thread::spawn(move || {
            let started = Instant::now();
            while !stopped.load(Ordering::Relaxed) {
                let _ = app.emit(event, snapshot(&run_id, &progress, started));
                thread::sleep(INTERVAL);
            }
        });
        Self { stop }
    }
}

impl Drop for ProgressReporter {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn snapshot<'a>(
    run_id: &'a RunId,
    progress: &TransferProgress,
    started: Instant,
) -> ProgressEvent<'a> {
    let bytes = progress.received.load(Ordering::Relaxed);
    let phase = if progress.stream_done.load(Ordering::Relaxed) {
        "securing"
    } else if bytes > 0 {
        "receiving"
    } else {
        "preparing"
    };
    ProgressEvent {
        run_id: run_id.as_str(),
        phase,
        bytes,
        elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
    }
}
