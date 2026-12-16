//! Runs cut short by a closed app, a crash or a power cut (ADR 0023). Their staging directory is
//! the only trace: its partial ciphertext is removed, the payload keys it recorded are deleted,
//! it is quarantined as `abandoned`, and the journal learns that the run was interrupted.

use super::{LocalRepository, RESTORE_SCRATCH_DIR_NAME};
use crate::RepositoryError;
use crate::staging::PENDING_CREDENTIALS;
use guardian_core::{CredentialId, RunId, RunKind, RunRecord, RunState, SecretStore, Timestamp};
use std::{fs, io::Read, path::Path};

const MAX_PENDING_LIST_BYTES: u64 = 64 * 1024;

impl LocalRepository {
    /// Cleans up every capture left in staging. It holds the repository lock, which a running
    /// capture keeps for its whole run, so a live run is never touched; when another process
    /// holds the lock, nothing is done. Returns the runs it closed.
    pub fn recover_interrupted_runs(
        &self,
        secrets: &dyn SecretStore,
    ) -> Result<Vec<RunId>, RepositoryError> {
        let _lock = match self.acquire_lock() {
            Ok(lock) => lock,
            Err(RepositoryError::Busy) => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let mut closed = Vec::new();
        for run_id in self.left_in_staging()? {
            let staging = self.staging_root().join(run_id.as_str());
            for credential in pending_credentials(&staging) {
                let _ = secrets.delete(&credential);
            }
            let payload = staging.join("payload");
            if payload.exists() {
                fs::remove_dir_all(&payload)
                    .map_err(|source| RepositoryError::io("remove interrupted payload", source))?;
            }
            self.quarantine(&run_id, "abandoned")?;
            self.journal_interrupted(&run_id)?;
            closed.push(run_id);
        }
        Ok(closed)
    }

    fn left_in_staging(&self) -> Result<Vec<RunId>, RepositoryError> {
        let root = self.staging_root();
        let entries = match fs::read_dir(&root) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(source) => return Err(RepositoryError::io("list staging runs", source)),
        };
        let mut runs = Vec::new();
        for entry in entries {
            let entry =
                entry.map_err(|source| RepositoryError::io("read staging entry", source))?;
            let is_directory = entry.file_type().is_ok_and(|kind| kind.is_dir());
            let name = entry
                .file_name()
                .into_string()
                .map_err(|_| RepositoryError::UnsafeFilesystemEntry)?;
            if is_directory && name != RESTORE_SCRATCH_DIR_NAME {
                runs.push(RunId::parse(name).map_err(|_| RepositoryError::UnsafeFilesystemEntry)?);
            }
        }
        Ok(runs)
    }

    /// An `interrupted` line naming the server of the run's `started` line, when there is one.
    fn journal_interrupted(&self, run_id: &RunId) -> Result<(), RepositoryError> {
        let started = self
            .run_records()?
            .into_iter()
            .find(|record| record.run_id == *run_id && record.state == RunState::Started);
        let kind = started
            .as_ref()
            .map_or(RunKind::Capture, |record| record.kind);
        let at = Timestamp::now().map_err(|_| RepositoryError::Serialization)?;
        let mut record = RunRecord::new(at, kind, RunState::Interrupted, run_id.clone());
        record.profile_id = started.and_then(|record| record.profile_id);
        self.append_run_record(&record)
    }
}

/// The key ids a run recorded; a missing, oversized or malformed list gives none.
fn pending_credentials(staging: &Path) -> Vec<CredentialId> {
    let mut bytes = Vec::new();
    let read = fs::File::open(staging.join(PENDING_CREDENTIALS))
        .and_then(|file| file.take(MAX_PENDING_LIST_BYTES).read_to_end(&mut bytes));
    if read.is_err() {
        return Vec::new();
    }
    serde_json::from_slice::<Vec<String>>(&bytes)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|id| CredentialId::parse(id).ok())
        .collect()
}
