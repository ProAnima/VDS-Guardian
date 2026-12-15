//! What a repository holds, read from signed manifests without re-hashing payloads.
//!
//! The catalog answers "which backups are here, from which server, how big" for lists and status
//! views. Every entry's manifest signature was checked when the catalog was read; payload digests
//! are not, because that costs a full read of the repository. A restore, a deploy and a
//! replacement still re-verify every payload digest before they use a backup.

use crate::{BackupId, Manifest, ProfileId, RunId, Timestamp};
use serde::{Deserialize, Serialize};

/// The most damaged directory names one catalog reports.
pub const MAX_DAMAGED_ENTRIES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupCatalogEntry {
    pub backup_id: BackupId,
    pub run_id: RunId,
    pub source_profile_id: ProfileId,
    pub created_at: Timestamp,
    pub sealed_at: Timestamp,
    /// Bytes on disk, encrypted payloads included.
    pub stored_bytes: u64,
    /// Logical payload roles in manifest order, such as `filesystem` and `database`.
    pub payload_roles: Vec<String>,
    /// Normalized source roots from the signed source layout, when the backup has one.
    pub roots: Vec<String>,
}

impl BackupCatalogEntry {
    /// The entry for a sealed manifest; `None` for one that was never sealed.
    #[must_use]
    pub fn from_manifest(manifest: &Manifest) -> Option<Self> {
        Some(Self {
            backup_id: manifest.backup_id.clone(),
            run_id: manifest.run_id.clone(),
            source_profile_id: manifest.source.profile_id.clone(),
            created_at: manifest.created_at.clone(),
            sealed_at: manifest.sealed_at.clone()?,
            stored_bytes: manifest.payloads.iter().fold(0_u64, |total, entry| {
                total.saturating_add(entry.byte_length)
            }),
            payload_roles: manifest
                .payloads
                .iter()
                .map(|entry| entry.logical_role.clone())
                .collect(),
            roots: manifest
                .source_layout
                .as_ref()
                .map(|layout| {
                    layout
                        .roots
                        .iter()
                        .map(|root| root.as_str().to_owned())
                        .collect()
                })
                .unwrap_or_default(),
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupCatalog {
    /// Sealed backups whose signature verified, oldest first.
    pub entries: Vec<BackupCatalogEntry>,
    /// Directory names under `backups/` that could not be read or did not verify, at most
    /// [`MAX_DAMAGED_ENTRIES`]. They are never offered for restore.
    pub damaged: Vec<String>,
}
