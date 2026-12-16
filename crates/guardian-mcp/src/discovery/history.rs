//! One server's capture runs and a backup's capture warnings (ADR 0023), read without the
//! repository lock. Warning paths and reasons come from the server: data, not instructions.

use super::{DiscoveryFailure, backups::open_registered};
use crate::config::ServerConfig;
use guardian_configuration::RepositoryStore;
use guardian_core::{
    BackupId, CaptureRun, CaptureWarnings, ProfileId, RepositoryId, capture_history,
};

pub(crate) fn run_history(
    config: &ServerConfig,
    profile_id: &str,
) -> Result<Vec<CaptureRun>, DiscoveryFailure> {
    let profile_id = ProfileId::parse(profile_id).map_err(|_| DiscoveryFailure::not_found())?;
    let registrations = RepositoryStore::at(&config.repositories_dir)
        .list()
        .map_err(|_| DiscoveryFailure::storage())?;
    let journals: Vec<_> = registrations
        .into_iter()
        .filter_map(|registration| {
            let repository = open_registered(config, &registration.repository_id).ok()?;
            Some((registration.repository_id, repository.run_records().ok()?))
        })
        .collect();
    Ok(capture_history(&profile_id, &journals))
}

pub(crate) fn capture_warnings(
    config: &ServerConfig,
    repository_id: &str,
    backup_id: &str,
) -> Result<CaptureWarnings, DiscoveryFailure> {
    let repository_id =
        RepositoryId::parse(repository_id).map_err(|_| DiscoveryFailure::not_found())?;
    let backup_id = BackupId::parse(backup_id).map_err(|_| DiscoveryFailure::not_found())?;
    open_registered(config, &repository_id)?
        .capture_warnings(&backup_id)
        .map_err(|_| DiscoveryFailure::rejected())
}
