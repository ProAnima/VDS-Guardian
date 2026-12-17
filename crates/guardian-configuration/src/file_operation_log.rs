//! The local record of file-manager operations (ADR 0024): one JSON line per operation in
//! `<app config>/audit/file-operations.jsonl`, appended and made durable before returning.

use guardian_core::FileOperationRecord;
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
};

pub struct FileOperationLog {
    path: PathBuf,
}

impl FileOperationLog {
    #[must_use]
    pub fn at(audit_dir: impl Into<PathBuf>) -> Self {
        Self {
            path: audit_dir.into().join("file-operations.jsonl"),
        }
    }

    pub fn append(&self, record: &FileOperationRecord) -> std::io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut line = serde_json::to_vec(record).map_err(std::io::Error::other)?;
        line.push(b'\n');
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        file.write_all(&line)?;
        file.sync_all()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use guardian_core::{FileOperationKind, FileOperationOutcome, ProfileId, Timestamp};

    #[test]
    fn each_operation_is_one_appended_line() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let log = FileOperationLog::at(dir.path().join("audit"));
        let mut record = FileOperationRecord {
            at: Timestamp::parse("2026-12-16T12:00:00Z")?,
            profile_id: ProfileId::parse("web")?,
            kind: FileOperationKind::Delete,
            paths: vec!["/srv/old".to_owned()],
            outcome: FileOperationOutcome::Succeeded,
            code: None,
        };
        log.append(&record)?;
        record.outcome = FileOperationOutcome::Failed;
        record.code = Some("file_changed".to_owned());
        log.append(&record)?;
        let text = fs::read_to_string(dir.path().join("audit/file-operations.jsonl"))?;
        let lines: Vec<FileOperationRecord> = text
            .lines()
            .map(serde_json::from_str)
            .collect::<Result<_, _>>()?;
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[1].code.as_deref(), Some("file_changed"));
        Ok(())
    }
}
