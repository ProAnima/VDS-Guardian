use guardian_configuration::RepositoryStore;
use guardian_core::BackupCatalogEntry;
use guardian_core::RepositoryId;
use guardian_local_repository::LocalRepository;
use guardian_os_keyring::OsCredentialStore;
use guardian_signing::{PortableVerificationKey, SigningIdentityManager, VerificationIdentity};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::Manager;

mod inspection;

pub use inspection::{BackupRestoreDescription, InspectBackupRequest, inspect_backup};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreFailure {
    pub code: &'static str,
    pub message: &'static str,
    pub remediation: &'static str,
}

/// A sealed backup as lists show it: its manifest signature was checked, its payloads were
/// not re-hashed. Restore and deploy verify the backup in full before using it.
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

pub async fn list(
    app: tauri::AppHandle,
    repository_id: String,
) -> Result<Vec<BackupSummary>, RestoreFailure> {
    let root = app
        .path()
        .app_config_dir()
        .map_err(|_| RestoreFailure::storage())?;
    tauri::async_runtime::spawn_blocking(move || list_blocking(root, repository_id))
        .await
        .map_err(|_| RestoreFailure::storage())?
}

fn list_blocking(
    root: PathBuf,
    repository_id: String,
) -> Result<Vec<BackupSummary>, RestoreFailure> {
    let (repository, identity) = resolve_repository_for_reading(&root, &repository_id)?;
    repository
        .backup_catalog(&identity)
        .map(|catalog| catalog.entries.iter().map(BackupSummary::from).collect())
        .map_err(|_| RestoreFailure::rejected())
}

pub(crate) fn resolve_repository(
    root: &Path,
    repository_id: &str,
) -> Result<(LocalRepository, VerificationIdentity), RestoreFailure> {
    let repository_id =
        RepositoryId::parse(repository_id).map_err(|_| RestoreFailure::rejected())?;
    let registration = RepositoryStore::at(root.join("repositories"))
        .get(&repository_id)
        .map_err(|_| RestoreFailure::storage())?
        .ok_or_else(RestoreFailure::rejected)?;
    let repository = LocalRepository::open(&registration.path, repository_id)
        .map_err(|_| RestoreFailure::storage())?;
    let identity = verification_identity(root, &repository)?;
    Ok((repository, identity))
}

/// Like [`resolve_repository`], for reading lists and journals only: no lock is taken, so it
/// works while a backup runs (ADR 0023). Nothing that writes may use it.
pub(crate) fn resolve_repository_for_reading(
    root: &Path,
    repository_id: &str,
) -> Result<(LocalRepository, VerificationIdentity), RestoreFailure> {
    let repository_id =
        RepositoryId::parse(repository_id).map_err(|_| RestoreFailure::rejected())?;
    let registration = RepositoryStore::at(root.join("repositories"))
        .get(&repository_id)
        .map_err(|_| RestoreFailure::storage())?
        .ok_or_else(RestoreFailure::rejected)?;
    let repository = LocalRepository::open_for_reading(&registration.path, repository_id)
        .map_err(|_| RestoreFailure::storage())?;
    let identity = verification_identity(root, &repository)?;
    Ok((repository, identity))
}

fn verification_identity(
    root: &Path,
    repository: &LocalRepository,
) -> Result<VerificationIdentity, RestoreFailure> {
    let portable = repository
        .trusted_verification_key()
        .map_err(|_| RestoreFailure::storage())?
        .map(|key| PortableVerificationKey {
            algorithm: key.algorithm,
            key_id: key.key_id,
            public_key_base64: key.public_key_base64,
        });
    SigningIdentityManager::open(root.join("node"))
        .map_err(|_| RestoreFailure::storage())?
        .load_verifier(&OsCredentialStore, portable.as_ref())
        .map_err(|_| RestoreFailure::rejected())
}

impl RestoreFailure {
    fn rejected() -> Self {
        Self {
            code: "restore_rejected",
            message: "The restore preview could not be verified safely.",
            remediation: "Use a sealed backup, a new absolute target folder, and the exact confirmation phrase.",
        }
    }
    fn storage() -> Self {
        Self {
            code: "local_storage_unavailable",
            message: "Local application storage is unavailable.",
            remediation: "Check the repository and application storage, then try again.",
        }
    }
}
