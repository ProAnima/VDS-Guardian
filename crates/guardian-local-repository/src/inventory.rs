use crate::RepositoryError;
use crate::filesystem::ensure_directory;
use crate::signature_file::DiskSignature;
use crate::verification::{check_sealed_payload_sizes, verify_sealed_payloads};
use guardian_core::{
    BackupCatalog, BackupCatalogEntry, BackupId, MAX_DAMAGED_ENTRIES, Manifest, ManifestVerifier,
    Timestamp,
};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustedBackup {
    pub backup_id: BackupId,
    pub sealed_at: Timestamp,
}

pub(crate) fn trusted_inventory(
    backups_root: &Path,
    verifier: &dyn ManifestVerifier,
) -> Result<Vec<TrustedBackup>, RepositoryError> {
    ensure_directory(backups_root)?;
    let mut inventory = Vec::new();
    for entry in fs::read_dir(backups_root)
        .map_err(|source| RepositoryError::io("list sealed backups", source))?
    {
        let entry = entry.map_err(|source| RepositoryError::io("read backup entry", source))?;
        inventory.push(inspect_backup(entry.path(), verifier)?);
    }
    inventory.sort_by(|left, right| {
        left.sealed_at
            .as_str()
            .cmp(right.sealed_at.as_str())
            .then_with(|| left.backup_id.as_str().cmp(right.backup_id.as_str()))
    });
    Ok(inventory)
}

fn inspect_backup(
    path: PathBuf,
    verifier: &dyn ManifestVerifier,
) -> Result<TrustedBackup, RepositoryError> {
    let manifest = load_verified_manifest(&path, verifier)?;
    Ok(TrustedBackup {
        backup_id: manifest.backup_id,
        sealed_at: manifest
            .sealed_at
            .ok_or(RepositoryError::IntegrityFailure)?,
    })
}

/// Every sealed backup whose manifest signature verifies and whose payload files have their
/// recorded sizes, without re-hashing payloads. An entry that fails is listed as damaged instead
/// of failing the whole catalog. Takes no repository lock: sealed directories are immutable and
/// published by an atomic rename, and one that disappears mid-read is simply skipped.
pub(crate) fn catalog_inventory(
    backups_root: &Path,
    verifier: &dyn ManifestVerifier,
) -> Result<BackupCatalog, RepositoryError> {
    ensure_directory(backups_root)?;
    let mut catalog = BackupCatalog::default();
    for entry in fs::read_dir(backups_root)
        .map_err(|source| RepositoryError::io("list sealed backups", source))?
    {
        let Ok(entry) = entry else { continue };
        let path = entry.path();
        if !path.exists() {
            continue;
        }
        let listed = load_signed_manifest(&path, verifier)
            .and_then(|manifest| check_sealed_payload_sizes(&path, &manifest).map(|()| manifest))
            .ok()
            .and_then(|manifest| BackupCatalogEntry::from_manifest(&manifest));
        match listed {
            Some(listed) => catalog.entries.push(listed),
            None if catalog.damaged.len() < MAX_DAMAGED_ENTRIES => catalog
                .damaged
                .push(entry.file_name().to_string_lossy().into_owned()),
            None => {}
        }
    }
    catalog.entries.sort_by(|left, right| {
        left.sealed_at
            .as_str()
            .cmp(right.sealed_at.as_str())
            .then_with(|| left.backup_id.as_str().cmp(right.backup_id.as_str()))
    });
    Ok(catalog)
}

pub(crate) fn load_verified_manifest(
    path: &Path,
    verifier: &dyn ManifestVerifier,
) -> Result<Manifest, RepositoryError> {
    let manifest = load_signed_manifest(path, verifier)?;
    verify_sealed_payloads(path, &manifest)?;
    Ok(manifest)
}

/// A sealed manifest that matches its directory, is canonical and carries a valid signature.
fn load_signed_manifest(
    path: &Path,
    verifier: &dyn ManifestVerifier,
) -> Result<Manifest, RepositoryError> {
    ensure_directory(path)?;
    let directory_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or(RepositoryError::UnsafeFilesystemEntry)?;
    let directory_id =
        BackupId::parse(directory_name).map_err(|_| RepositoryError::UnsafeFilesystemEntry)?;
    let canonical = read_regular_file(&path.join("manifest.json"), "read sealed manifest")?;
    let manifest: Manifest =
        serde_json::from_slice(&canonical).map_err(|_| RepositoryError::IntegrityFailure)?;
    manifest.validate_sealed()?;
    if manifest.backup_id != directory_id || manifest.canonical_bytes()? != canonical {
        return Err(RepositoryError::IntegrityFailure);
    }
    verify_signature(path, &manifest, &canonical, verifier)?;
    Ok(manifest)
}

fn verify_signature(
    path: &Path,
    manifest: &Manifest,
    canonical: &[u8],
    verifier: &dyn ManifestVerifier,
) -> Result<(), RepositoryError> {
    let bytes = read_regular_file(&path.join("manifest.sig"), "read manifest signature")?;
    let disk: DiskSignature =
        serde_json::from_slice(&bytes).map_err(|_| RepositoryError::IntegrityFailure)?;
    let metadata = manifest
        .signature
        .as_ref()
        .ok_or(RepositoryError::IntegrityFailure)?;
    if disk.algorithm != metadata.algorithm || disk.key_id != metadata.key_id {
        return Err(RepositoryError::IntegrityFailure);
    }
    verifier.verify_manifest(&disk.algorithm, &disk.key_id, canonical, &disk.decode()?)?;
    Ok(())
}

fn read_regular_file(path: &Path, operation: &'static str) -> Result<Vec<u8>, RepositoryError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|source| RepositoryError::io("inspect sealed metadata file", source))?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(RepositoryError::UnsafeFilesystemEntry);
    }
    fs::read(path).map_err(|source| RepositoryError::io(operation, source))
}
