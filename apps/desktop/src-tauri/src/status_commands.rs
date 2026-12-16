//! The backup status of every enrolled server, for the fleet view. Read-only: it reads the
//! registered repositories' catalogs and run journals and contacts no server.

use crate::restore_commands::resolve_repository_for_reading;
use guardian_configuration::RepositoryStore;
use guardian_core::{
    BackupCatalog, FleetBackupStatus, ProfileId, RepositoryCatalogState, RepositoryHistory,
    RepositoryId, RunRecord, Timestamp, summarize_server_backups,
};
use guardian_profile_store::ProfileStore;
use serde::Serialize;
use std::path::Path;
use tauri::Manager;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusFailure {
    pub code: &'static str,
    pub message: &'static str,
    pub remediation: &'static str,
}

pub async fn backup_status(app: tauri::AppHandle) -> Result<FleetBackupStatus, StatusFailure> {
    let root = app
        .path()
        .app_config_dir()
        .map_err(|_| StatusFailure::storage())?;
    tauri::async_runtime::spawn_blocking(move || status_blocking(&root))
        .await
        .map_err(|_| StatusFailure::storage())?
}

fn status_blocking(root: &Path) -> Result<FleetBackupStatus, StatusFailure> {
    let profiles: Vec<ProfileId> = ProfileStore::at(root.join("profiles"))
        .list()
        .map_err(|_| StatusFailure::storage())?
        .into_iter()
        .map(|profile| profile.profile_id)
        .collect();
    let registrations = RepositoryStore::at(root.join("repositories"))
        .list()
        .map_err(|_| StatusFailure::storage())?;
    let mut read = Vec::new();
    let mut repositories = Vec::new();
    for registration in registrations {
        let id = registration.repository_id;
        match read_repository(root, &id) {
            Some((catalog, runs)) => {
                repositories.push(RepositoryCatalogState::read(id.clone(), &catalog));
                read.push((id, catalog, runs));
            }
            None => repositories.push(RepositoryCatalogState::unavailable(id)),
        }
    }
    let histories: Vec<_> = read
        .iter()
        .map(|(repository_id, catalog, runs)| RepositoryHistory {
            repository_id,
            catalog,
            runs,
        })
        .collect();
    Ok(FleetBackupStatus {
        checked_at: Timestamp::now().map_err(|_| StatusFailure::storage())?,
        servers: summarize_server_backups(&profiles, &histories),
        repositories,
    })
}

/// `None` when the repository cannot be read now: an unplugged disk, a missing key.
fn read_repository(
    root: &Path,
    repository_id: &RepositoryId,
) -> Option<(BackupCatalog, Vec<RunRecord>)> {
    let (repository, identity) =
        resolve_repository_for_reading(root, repository_id.as_str()).ok()?;
    let catalog = repository.backup_catalog(&identity).ok()?;
    let runs = repository.run_records().ok()?;
    Some((catalog, runs))
}

impl StatusFailure {
    fn storage() -> Self {
        Self {
            code: "local_storage_unavailable",
            message: "Local application storage is unavailable.",
            remediation: "Check the application storage, then try again.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::status_blocking;

    #[test]
    fn a_fresh_installation_reports_an_empty_status() -> Result<(), Box<dyn std::error::Error>> {
        let root = tempfile::tempdir()?;
        let status = status_blocking(root.path()).map_err(|failure| failure.code)?;
        assert!(status.servers.is_empty() && status.repositories.is_empty());
        Ok(())
    }
}
