//! A repository's backups and the backup status of every server, read from repository catalogs
//! and run journals. Reading takes no repository lock and re-hashes no payload, so a running
//! capture never blocks it; restore and deploy still verify a backup in full before using it.

use super::DiscoveryFailure;
use crate::config::ServerConfig;
use guardian_configuration::RepositoryStore;
use guardian_core::{
    BackupCatalog, BackupCatalogEntry, FleetBackupStatus, ProfileId, RepositoryCatalogState,
    RepositoryHistory, RepositoryId, RunRecord, Timestamp, summarize_server_backups,
};
use guardian_local_repository::LocalRepository;
use guardian_os_keyring::OsCredentialStore;
use guardian_profile_store::ProfileStore;
use guardian_signing::{PortableVerificationKey, SigningIdentityManager};
use serde::Serialize;

#[derive(Debug, Serialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BackupSummary {
    pub backup_id: String,
    pub sealed_at: String,
    pub source_profile_id: String,
    pub stored_bytes: u64,
}

impl From<&BackupCatalogEntry> for BackupSummary {
    fn from(entry: &BackupCatalogEntry) -> Self {
        Self {
            backup_id: entry.backup_id.as_str().to_owned(),
            sealed_at: entry.sealed_at.as_str().to_owned(),
            source_profile_id: entry.source_profile_id.as_str().to_owned(),
            stored_bytes: entry.stored_bytes,
        }
    }
}

pub(crate) fn list_backups(
    config: &ServerConfig,
    repository_id: &str,
) -> Result<Vec<BackupSummary>, DiscoveryFailure> {
    let repository_id =
        RepositoryId::parse(repository_id).map_err(|_| DiscoveryFailure::not_found())?;
    let (catalog, _) = read_repository(config, &repository_id)?;
    Ok(catalog.entries.iter().map(BackupSummary::from).collect())
}

/// Every enrolled server's last backup, latest failure and recent outcomes.
pub(crate) fn backup_status(config: &ServerConfig) -> Result<FleetBackupStatus, DiscoveryFailure> {
    let profiles: Vec<ProfileId> = ProfileStore::at(&config.profiles_dir)
        .list()
        .map_err(|_| DiscoveryFailure::storage())?
        .into_iter()
        .map(|profile| profile.profile_id)
        .collect();
    let registrations = RepositoryStore::at(&config.repositories_dir)
        .list()
        .map_err(|_| DiscoveryFailure::storage())?;
    let mut read = Vec::new();
    let mut repositories = Vec::new();
    for registration in registrations {
        let id = registration.repository_id;
        match read_repository(config, &id) {
            Ok((catalog, runs)) => {
                repositories.push(RepositoryCatalogState::read(id.clone(), &catalog));
                read.push((id, catalog, runs));
            }
            Err(_) => repositories.push(RepositoryCatalogState::unavailable(id)),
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
        checked_at: Timestamp::now().map_err(|_| DiscoveryFailure::storage())?,
        servers: summarize_server_backups(&profiles, &histories),
        repositories,
    })
}

/** The registered storage, opened for reading only (no lock), or `not_found`. */
pub(super) fn open_registered(
    config: &ServerConfig,
    repository_id: &RepositoryId,
) -> Result<LocalRepository, DiscoveryFailure> {
    let registration = RepositoryStore::at(&config.repositories_dir)
        .get(repository_id)
        .map_err(|_| DiscoveryFailure::storage())?
        .ok_or_else(DiscoveryFailure::not_found)?;
    LocalRepository::open_for_reading(&registration.path, repository_id.clone())
        .map_err(|_| DiscoveryFailure::storage())
}

fn read_repository(
    config: &ServerConfig,
    repository_id: &RepositoryId,
) -> Result<(BackupCatalog, Vec<RunRecord>), DiscoveryFailure> {
    let registration = RepositoryStore::at(&config.repositories_dir)
        .get(repository_id)
        .map_err(|_| DiscoveryFailure::storage())?
        .ok_or_else(DiscoveryFailure::not_found)?;
    let repository = LocalRepository::open_for_reading(&registration.path, repository_id.clone())
        .map_err(|_| DiscoveryFailure::storage())?;
    let portable = repository
        .trusted_verification_key()
        .map_err(|_| DiscoveryFailure::storage())?
        .map(|key| PortableVerificationKey {
            algorithm: key.algorithm,
            key_id: key.key_id,
            public_key_base64: key.public_key_base64,
        });
    let identity = SigningIdentityManager::open(&config.config_dir)
        .map_err(|_| DiscoveryFailure::storage())?
        .load_verifier(&OsCredentialStore, portable.as_ref())
        .map_err(|_| DiscoveryFailure::signing())?;
    let catalog = repository
        .backup_catalog(&identity)
        .map_err(|_| DiscoveryFailure::rejected())?;
    let runs = repository
        .run_records()
        .map_err(|_| DiscoveryFailure::storage())?;
    Ok((catalog, runs))
}
