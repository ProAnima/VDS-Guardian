//! One server's capture runs and a backup's capture warnings (ADR 0023). Read-only: journals and
//! reports are read without the repository lock, so they stay readable during a backup.

use crate::restore_commands::resolve_repository_for_reading;
use guardian_configuration::RepositoryStore;
use guardian_core::{BackupId, CaptureRun, CaptureWarnings, ProfileId, capture_history};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::Manager;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryFailure {
    pub code: &'static str,
    pub message: &'static str,
    pub remediation: &'static str,
}

pub async fn run_history(
    app: tauri::AppHandle,
    profile_id: String,
) -> Result<Vec<CaptureRun>, HistoryFailure> {
    let root = config_root(&app)?;
    tauri::async_runtime::spawn_blocking(move || history_blocking(&root, &profile_id))
        .await
        .map_err(|_| HistoryFailure::storage())?
}

pub async fn capture_warnings(
    app: tauri::AppHandle,
    repository_id: String,
    backup_id: String,
) -> Result<CaptureWarnings, HistoryFailure> {
    let root = config_root(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let backup_id = BackupId::parse(backup_id).map_err(|_| HistoryFailure::not_found())?;
        let (repository, _) = resolve_repository_for_reading(&root, &repository_id)
            .map_err(|_| HistoryFailure::not_found())?;
        repository
            .capture_warnings(&backup_id)
            .map_err(|_| HistoryFailure::report())
    })
    .await
    .map_err(|_| HistoryFailure::storage())?
}

fn config_root(app: &tauri::AppHandle) -> Result<PathBuf, HistoryFailure> {
    app.path()
        .app_config_dir()
        .map_err(|_| HistoryFailure::storage())
}

/// Storages that cannot be read now (an unplugged disk) are left out, not an error.
fn history_blocking(root: &Path, profile_id: &str) -> Result<Vec<CaptureRun>, HistoryFailure> {
    let profile_id = ProfileId::parse(profile_id).map_err(|_| HistoryFailure::not_found())?;
    let registrations = RepositoryStore::at(root.join("repositories"))
        .list()
        .map_err(|_| HistoryFailure::storage())?;
    let journals: Vec<_> = registrations
        .into_iter()
        .filter_map(|registration| {
            let (repository, _) =
                resolve_repository_for_reading(root, registration.repository_id.as_str()).ok()?;
            Some((registration.repository_id, repository.run_records().ok()?))
        })
        .collect();
    Ok(capture_history(&profile_id, &journals))
}

impl HistoryFailure {
    fn storage() -> Self {
        Self {
            code: "local_storage_unavailable",
            message: "Local application storage is unavailable.",
            remediation: "Check the application storage, then try again.",
        }
    }
    fn not_found() -> Self {
        Self {
            code: "history_not_found",
            message: "The server, storage or backup was not found.",
            remediation: "Refresh the list and try again.",
        }
    }
    fn report() -> Self {
        Self {
            code: "capture_report_unreadable",
            message: "The backup's capture report could not be read safely.",
            remediation: "The backup itself is unaffected; its contents are verified on restore.",
        }
    }
}
