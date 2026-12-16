//! One server's capture runs, read from the journals of every storage (ADR 0023): when each run
//! started and ended, how it ended, and what it produced. Derived on demand, never stored.

use crate::{
    BackupId, ProfileId, RepositoryId, RunFailureCode, RunId, RunKind, RunRecord, RunState,
    Timestamp,
};
use serde::Serialize;
use std::collections::BTreeMap;

pub const MAX_HISTORY_RUNS: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureRun {
    pub run_id: RunId,
    pub repository_id: RepositoryId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at: Option<Timestamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<Timestamp>,
    /// The last state written; `started` means the run is still going (or the app has not yet
    /// noticed that it was interrupted).
    pub state: RunState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<RunFailureCode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backup_id: Option<BackupId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warnings: Option<u32>,
}

/// Newest first, at most [`MAX_HISTORY_RUNS`].
#[must_use]
pub fn capture_history(
    profile_id: &ProfileId,
    journals: &[(RepositoryId, Vec<RunRecord>)],
) -> Vec<CaptureRun> {
    let mut runs: Vec<CaptureRun> = journals
        .iter()
        .flat_map(|(repository_id, records)| runs_in(profile_id, repository_id, records))
        .collect();
    runs.sort_by(|a, b| latest(b).cmp(&latest(a)));
    runs.truncate(MAX_HISTORY_RUNS);
    runs
}

fn runs_in(
    profile_id: &ProfileId,
    repository_id: &RepositoryId,
    records: &[RunRecord],
) -> Vec<CaptureRun> {
    let mut runs: BTreeMap<&str, CaptureRun> = BTreeMap::new();
    let ours = records.iter().filter(|record| {
        record.kind == RunKind::Capture && record.profile_id.as_ref() == Some(profile_id)
    });
    for record in ours {
        let run = runs
            .entry(record.run_id.as_str())
            .or_insert_with(|| CaptureRun {
                run_id: record.run_id.clone(),
                repository_id: repository_id.clone(),
                started_at: None,
                ended_at: None,
                state: record.state,
                code: None,
                backup_id: None,
                warnings: None,
            });
        if record.state == RunState::Started {
            run.started_at = Some(record.at.clone());
            continue;
        }
        run.ended_at = Some(record.at.clone());
        run.state = record.state;
        run.code = record.code;
        run.backup_id = record.backup_id.clone();
        run.warnings = record.warnings;
    }
    runs.into_values().collect()
}

/** ISO-8601 UTC times sort as text. */
fn latest(run: &CaptureRun) -> Option<&str> {
    run.ended_at
        .as_ref()
        .or(run.started_at.as_ref())
        .map(Timestamp::as_str)
}
