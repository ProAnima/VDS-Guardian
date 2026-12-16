//! One line of a repository's run journal: what an operation did to which server, and when.
//!
//! The journal replaces the earlier one-file-per-state audit records. A run writes a line when it
//! starts and one when it ends, so the journal answers "when did this server last back up, and did
//! it work" without opening a single backup.

use crate::{BackupId, CaptureUseCaseError, ProfileId, RunId, Timestamp};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunKind {
    Capture,
    Deploy,
    Replacement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunState {
    Started,
    Attempted,
    Sealed,
    Completed,
    RolledBack,
    Cancelled,
    Failed,
    /// The run was cut short (the app closed, the computer stopped) and cleaned up later (ADR 0023).
    Interrupted,
}

impl RunState {
    /// Whether the run is over: every state except `started` and `attempted`.
    #[must_use]
    pub fn is_final(self) -> bool {
        !matches!(self, Self::Started | Self::Attempted)
    }

    /// Whether the run did what it was asked to do.
    #[must_use]
    pub fn succeeded(self) -> bool {
        matches!(self, Self::Sealed | Self::Completed)
    }
}

/// Why a run failed, as a stable code the interface turns into words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunFailureCode {
    Request,
    Transport,
    Storage,
    RepositoryDiskSpaceLow,
    ArchivePolicy,
    Manifest,
    RecoveryKeyRequired,
    /// None of the selected paths could be read on the server (ADR 0023).
    NothingReadable,
}

impl From<&CaptureUseCaseError> for RunFailureCode {
    fn from(error: &CaptureUseCaseError) -> Self {
        match error {
            CaptureUseCaseError::Request(_) => Self::Request,
            CaptureUseCaseError::Capture(_) => Self::Transport,
            CaptureUseCaseError::Storage(_) => Self::Storage,
            CaptureUseCaseError::InsufficientRepositorySpace { .. } => Self::RepositoryDiskSpaceLow,
            CaptureUseCaseError::Archive => Self::ArchivePolicy,
            CaptureUseCaseError::NothingReadable => Self::NothingReadable,
            CaptureUseCaseError::Manifest(_) => Self::Manifest,
            CaptureUseCaseError::RecoveryKeyRequired => Self::RecoveryKeyRequired,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunRecord {
    pub at: Timestamp,
    pub kind: RunKind,
    pub state: RunState,
    pub run_id: RunId,
    /// The server the run acted on: the source of a capture, the target of a deploy or a
    /// replacement. Absent only on records carried over from the old per-file audit, which did
    /// not name the source server of a capture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_id: Option<ProfileId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup_id: Option<BackupId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safety_backup_id: Option<BackupId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<RunFailureCode>,
    /// On a `sealed` capture: how many files the server could not read cleanly (ADR 0023).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warnings: Option<u32>,
    /// Carried over from an old per-file audit record; `at` is then that file's write time.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub legacy: bool,
}

impl RunRecord {
    #[must_use]
    pub fn new(at: Timestamp, kind: RunKind, state: RunState, run_id: RunId) -> Self {
        Self {
            at,
            kind,
            state,
            run_id,
            profile_id: None,
            backup_id: None,
            safety_backup_id: None,
            code: None,
            warnings: None,
            legacy: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_is_one_compact_json_line() -> Result<(), Box<dyn std::error::Error>> {
        let mut record = RunRecord::new(
            Timestamp::parse("2026-12-15T10:12:00Z")?,
            RunKind::Capture,
            RunState::Failed,
            RunId::parse("0193f2a1-0000-7000-8000-000000000001")?,
        );
        record.profile_id = Some(ProfileId::parse("profile-web")?);
        record.code = Some(RunFailureCode::RepositoryDiskSpaceLow);
        let line = serde_json::to_string(&record)?;
        assert_eq!(
            line,
            r#"{"at":"2026-12-15T10:12:00Z","kind":"capture","state":"failed","runId":"0193f2a1-0000-7000-8000-000000000001","profileId":"profile-web","code":"repository_disk_space_low"}"#
        );
        assert_eq!(serde_json::from_str::<RunRecord>(&line)?, record);
        Ok(())
    }

    #[test]
    fn unknown_fields_and_states_are_rejected() {
        let base = r#""at":"2026-12-15T10:12:00Z","kind":"capture","runId":"run-1""#;
        assert!(
            serde_json::from_str::<RunRecord>(&format!("{{{base},\"state\":\"exploded\"}}"))
                .is_err()
        );
        assert!(
            serde_json::from_str::<RunRecord>(&format!(
                "{{{base},\"state\":\"failed\",\"shell\":\"x\"}}"
            ))
            .is_err()
        );
    }

    #[test]
    fn only_sealed_and_completed_count_as_success() {
        assert!(RunState::Sealed.succeeded() && RunState::Completed.succeeded());
        assert!(!RunState::RolledBack.succeeded() && !RunState::Failed.succeeded());
        assert!(!RunState::Started.is_final() && RunState::Cancelled.is_final());
        assert!(RunState::Interrupted.is_final() && !RunState::Interrupted.succeeded());
    }
}
