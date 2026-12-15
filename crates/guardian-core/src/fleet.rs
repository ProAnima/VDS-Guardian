//! The backup state of every server, summed up from repository catalogs and run journals.
//!
//! One pure function serves the desktop and `guardian-mcp` alike, so both say the same thing about
//! a server. Nothing here touches the network: the status is what the repositories already know.

use crate::{
    BackupCatalog, BackupId, ProfileId, RepositoryId, RunFailureCode, RunKind, RunRecord, RunState,
    Timestamp,
};
use serde::{Deserialize, Serialize};

/// How many of the latest outcomes a status carries, oldest first.
pub const RECENT_OUTCOMES: usize = 14;

/// One repository as the summary reads it.
pub struct RepositoryHistory<'a> {
    pub repository_id: &'a RepositoryId,
    pub catalog: &'a BackupCatalog,
    pub runs: &'a [RunRecord],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerBackupStatus {
    pub profile_id: ProfileId,
    pub backup_count: u32,
    pub stored_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_backup: Option<LastBackup>,
    /// The latest outcome, which may be newer than the last backup when a run failed since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_outcome: Option<BackupOutcome>,
    pub recent: Vec<BackupOutcome>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LastBackup {
    pub backup_id: BackupId,
    pub repository_id: RepositoryId,
    pub sealed_at: Timestamp,
    pub stored_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupOutcome {
    pub at: Timestamp,
    pub state: RunState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<RunFailureCode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup_id: Option<BackupId>,
}

/// What the desktop and `guardian-mcp` report for "how are my servers' backups".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FleetBackupStatus {
    pub checked_at: Timestamp,
    pub servers: Vec<ServerBackupStatus>,
    pub repositories: Vec<RepositoryCatalogState>,
}

/// One registered repository as the status saw it. An unavailable one (an unplugged disk, a
/// key that does not load) leaves its servers' figures incomplete rather than failing the status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepositoryCatalogState {
    pub repository_id: RepositoryId,
    pub available: bool,
    pub backup_count: u32,
    /// Backup directories that did not pass the catalog check, by directory name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub damaged: Vec<String>,
}

impl RepositoryCatalogState {
    #[must_use]
    pub fn unavailable(repository_id: RepositoryId) -> Self {
        Self {
            repository_id,
            available: false,
            backup_count: 0,
            damaged: Vec::new(),
        }
    }

    #[must_use]
    pub fn read(repository_id: RepositoryId, catalog: &BackupCatalog) -> Self {
        Self {
            repository_id,
            available: true,
            backup_count: u32::try_from(catalog.entries.len()).unwrap_or(u32::MAX),
            damaged: catalog.damaged.clone(),
        }
    }
}

/// The status of each listed server, in the order given.
#[must_use]
pub fn summarize_server_backups(
    profiles: &[ProfileId],
    repositories: &[RepositoryHistory<'_>],
) -> Vec<ServerBackupStatus> {
    profiles
        .iter()
        .map(|profile_id| summarize_one(profile_id, repositories))
        .collect()
}

fn summarize_one(
    profile_id: &ProfileId,
    repositories: &[RepositoryHistory<'_>],
) -> ServerBackupStatus {
    let mut status = ServerBackupStatus {
        profile_id: profile_id.clone(),
        backup_count: 0,
        stored_bytes: 0,
        last_backup: None,
        last_outcome: None,
        recent: Vec::new(),
    };
    let mut outcomes = Vec::new();
    for repository in repositories {
        count_backups(&mut status, &mut outcomes, repository);
        outcomes.extend(unfinished_captures(profile_id, repository.runs));
    }
    outcomes.sort_by(|left, right| left.at.as_str().cmp(right.at.as_str()));
    status.last_outcome = outcomes.last().cloned();
    let skip = outcomes.len().saturating_sub(RECENT_OUTCOMES);
    status.recent = outcomes.into_iter().skip(skip).collect();
    status
}

fn count_backups(
    status: &mut ServerBackupStatus,
    outcomes: &mut Vec<BackupOutcome>,
    repository: &RepositoryHistory<'_>,
) {
    for entry in &repository.catalog.entries {
        if entry.source_profile_id != status.profile_id {
            continue;
        }
        status.backup_count = status.backup_count.saturating_add(1);
        status.stored_bytes = status.stored_bytes.saturating_add(entry.stored_bytes);
        outcomes.push(BackupOutcome {
            at: entry.sealed_at.clone(),
            state: RunState::Sealed,
            code: None,
            backup_id: Some(entry.backup_id.clone()),
        });
        let newer = status
            .last_backup
            .as_ref()
            .is_none_or(|last| entry.sealed_at.as_str() > last.sealed_at.as_str());
        if newer {
            status.last_backup = Some(LastBackup {
                backup_id: entry.backup_id.clone(),
                repository_id: repository.repository_id.clone(),
                sealed_at: entry.sealed_at.clone(),
                stored_bytes: entry.stored_bytes,
            });
        }
    }
}

/// Captures of this server that ended without a backup. Sealed ones come from the catalog
/// instead, so a backup deleted later stops counting.
fn unfinished_captures<'a>(
    profile_id: &'a ProfileId,
    runs: &'a [RunRecord],
) -> impl Iterator<Item = BackupOutcome> + 'a {
    runs.iter()
        .filter(move |run| {
            run.kind == RunKind::Capture
                && run.state.is_final()
                && !run.state.succeeded()
                && run.profile_id.as_ref() == Some(profile_id)
        })
        .map(|run| BackupOutcome {
            at: run.at.clone(),
            state: run.state,
            code: run.code,
            backup_id: None,
        })
}

#[cfg(test)]
#[path = "fleet_tests.rs"]
mod tests;
