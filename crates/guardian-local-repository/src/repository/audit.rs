//! The repository's run journal: `audit/journal.jsonl`, one JSON line per run state.
//!
//! Earlier versions wrote one small file per run and state (`capture-<run>-<state>.json` and the
//! deploy and replacement equivalents). The first write to the journal folds any such files into
//! it, marked `legacy`, and removes them, so a repository keeps one audit file for its runs.
//! Retention keeps its own approved/completed records: they are part of its crash-recovery protocol.

use super::LocalRepository;
use crate::RepositoryError;
use crate::filesystem::{ensure_directory, restrict_to_owner, sync_parent};
use guardian_core::{
    BackupId, ProfileId, RunFailureCode, RunId, RunKind, RunRecord, RunState, Timestamp,
};
use serde::Deserialize;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;

const JOURNAL_FILE: &str = "journal.jsonl";
/// The most journal bytes a read takes in, from the end: tens of thousands of runs.
pub const MAX_JOURNAL_READ_BYTES: u64 = 8 * 1024 * 1024;
const MAX_LEGACY_RECORD_BYTES: u64 = 4 * 1024;
const LEGACY_PREFIXES: [(&str, RunKind); 3] = [
    ("capture-", RunKind::Capture),
    ("deploy-", RunKind::Deploy),
    ("replacement-", RunKind::Replacement),
];

impl LocalRepository {
    pub fn write_capture_audit(
        &self,
        run_id: &RunId,
        state: RunState,
        profile_id: &ProfileId,
        backup_id: Option<&BackupId>,
        code: Option<RunFailureCode>,
        warnings: Option<u32>,
    ) -> Result<(), RepositoryError> {
        let mut record = RunRecord::new(now()?, RunKind::Capture, state, run_id.clone());
        record.profile_id = Some(profile_id.clone());
        record.backup_id = backup_id.cloned();
        record.code = code;
        record.warnings = warnings.filter(|count| *count > 0);
        self.append_run_record(&record)
    }

    pub fn write_deploy_audit(
        &self,
        run_id: &RunId,
        state: RunState,
        backup_id: &BackupId,
        target_profile_id: &ProfileId,
    ) -> Result<(), RepositoryError> {
        let mut record = RunRecord::new(now()?, RunKind::Deploy, state, run_id.clone());
        record.profile_id = Some(target_profile_id.clone());
        record.backup_id = Some(backup_id.clone());
        self.append_run_record(&record)
    }

    pub fn write_replacement_audit(
        &self,
        run_id: &RunId,
        state: RunState,
        backup_id: &BackupId,
        safety_backup_id: &BackupId,
        target_profile_id: &ProfileId,
    ) -> Result<(), RepositoryError> {
        let mut record = RunRecord::new(now()?, RunKind::Replacement, state, run_id.clone());
        record.profile_id = Some(target_profile_id.clone());
        record.backup_id = Some(backup_id.clone());
        record.safety_backup_id = Some(safety_backup_id.clone());
        self.append_run_record(&record)
    }

    /// Appends one record and makes it durable before returning.
    pub fn append_run_record(&self, record: &RunRecord) -> Result<(), RepositoryError> {
        let root = self.audit_root();
        ensure_directory(&root)?;
        absorb_legacy_records(&root)?;
        append_lines(&root.join(JOURNAL_FILE), std::slice::from_ref(record))
    }

    /// Every readable record, oldest first. A journal larger than [`MAX_JOURNAL_READ_BYTES`] is
    /// read from its end; a line that does not parse is skipped rather than hiding the rest.
    pub fn run_records(&self) -> Result<Vec<RunRecord>, RepositoryError> {
        let path = self.audit_root().join(JOURNAL_FILE);
        let Some(bytes) = read_tail(&path)? else {
            return Ok(Vec::new());
        };
        Ok(bytes
            .split(|byte| *byte == b'\n')
            .filter_map(|line| serde_json::from_slice::<RunRecord>(line).ok())
            .collect())
    }
}

fn now() -> Result<Timestamp, RepositoryError> {
    Timestamp::now().map_err(|_| RepositoryError::Serialization)
}

fn append_lines(path: &Path, records: &[RunRecord]) -> Result<(), RepositoryError> {
    let mut buffer = Vec::new();
    for record in records {
        serde_json::to_writer(&mut buffer, record).map_err(|_| RepositoryError::Serialization)?;
        buffer.push(b'\n');
    }
    let created = !path.exists();
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|source| RepositoryError::io("open run journal", source))?;
    file.write_all(&buffer)
        .map_err(|source| RepositoryError::io("append run journal", source))?;
    file.sync_data()
        .map_err(|source| RepositoryError::io("sync run journal", source))?;
    if created {
        restrict_to_owner(path)?;
        sync_parent(path)?;
    }
    Ok(())
}

fn read_tail(path: &Path) -> Result<Option<Vec<u8>>, RepositoryError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => return Err(RepositoryError::io("inspect run journal", source)),
    };
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(RepositoryError::UnsafeFilesystemEntry);
    }
    let mut file =
        fs::File::open(path).map_err(|source| RepositoryError::io("open run journal", source))?;
    let skip = metadata.len().saturating_sub(MAX_JOURNAL_READ_BYTES);
    std::io::Seek::seek(&mut file, std::io::SeekFrom::Start(skip))
        .map_err(|source| RepositoryError::io("seek run journal", source))?;
    let mut bytes = Vec::new();
    file.take(MAX_JOURNAL_READ_BYTES)
        .read_to_end(&mut bytes)
        .map_err(|source| RepositoryError::io("read run journal", source))?;
    if skip > 0 {
        // The first line was cut by the seek; drop it.
        let start = bytes
            .iter()
            .position(|byte| *byte == b'\n')
            .map_or(bytes.len(), |at| at + 1);
        bytes.drain(..start);
    }
    Ok(Some(bytes))
}

/// Moves old one-file-per-state audit records into the journal, then removes them.
fn absorb_legacy_records(root: &Path) -> Result<(), RepositoryError> {
    let mut found = Vec::new();
    for entry in fs::read_dir(root).map_err(|source| RepositoryError::io("list audit", source))? {
        let entry = entry.map_err(|source| RepositoryError::io("read audit entry", source))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(kind) = legacy_kind(&name) else {
            continue;
        };
        if let Some(record) = read_legacy_record(&entry.path(), kind) {
            found.push((entry.path(), record));
        }
    }
    if found.is_empty() {
        return Ok(());
    }
    found.sort_by(|left, right| left.1.at.as_str().cmp(right.1.at.as_str()));
    let records: Vec<_> = found.iter().map(|(_, record)| record.clone()).collect();
    append_lines(&root.join(JOURNAL_FILE), &records)?;
    for (path, _) in found {
        // Another process folding the same files at the same time may have removed it already;
        // its records then appear twice, which readers tolerate, and the run goes on.
        match fs::remove_file(&path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                return Err(RepositoryError::io("remove legacy audit record", error));
            }
            _ => {}
        }
    }
    sync_parent(&root.join(JOURNAL_FILE))
}

fn legacy_kind(name: &str) -> Option<RunKind> {
    let kind = LEGACY_PREFIXES
        .iter()
        .find(|(prefix, _)| name.starts_with(prefix))
        .map(|(_, kind)| *kind)?;
    name.ends_with(".json").then_some(kind)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LegacyRecord {
    state: String,
    run_id: RunId,
    backup_id: Option<BackupId>,
    target_profile_id: Option<ProfileId>,
    safety_backup_id: Option<BackupId>,
}

/// A legacy file that cannot be read stays where it is, untouched.
fn read_legacy_record(path: &Path, kind: RunKind) -> Option<RunRecord> {
    let metadata = fs::symlink_metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_LEGACY_RECORD_BYTES {
        return None;
    }
    let legacy: LegacyRecord = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    let state = serde_json::from_value(serde_json::Value::String(legacy.state)).ok()?;
    let written = metadata
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    let mut record = RunRecord::new(
        Timestamp::from_unix_seconds(written.as_secs()).ok()?,
        kind,
        state,
        legacy.run_id,
    );
    record.profile_id = legacy.target_profile_id;
    record.backup_id = legacy.backup_id;
    record.safety_backup_id = legacy.safety_backup_id;
    record.legacy = true;
    Some(record)
}
