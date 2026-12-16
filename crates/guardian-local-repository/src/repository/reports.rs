//! A sealed backup's capture report (ADR 0023): what the server could not read cleanly. It sits
//! outside the signed manifest and is read only to be shown.

use super::LocalRepository;
use crate::RepositoryError;
use guardian_core::{BackupId, CaptureWarning, CaptureWarnings, MAX_CAPTURE_WARNINGS};
use serde::Deserialize;
use std::{fs, io::Read};

const MAX_REPORT_BYTES: u64 = 1024 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CaptureReportFile {
    format_version: u8,
    total: u32,
    warnings: Vec<CaptureWarning>,
}

impl LocalRepository {
    /// The warnings of a sealed backup; none when it was captured cleanly. A report that is
    /// oversized or does not parse is refused rather than shown in part.
    pub fn capture_warnings(
        &self,
        backup_id: &BackupId,
    ) -> Result<CaptureWarnings, RepositoryError> {
        let path = self
            .backups_root()
            .join(backup_id.as_str())
            .join("reports/capture.json");
        let file = match fs::File::open(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(CaptureWarnings::default());
            }
            Err(source) => return Err(RepositoryError::io("open capture report", source)),
        };
        let mut bytes = Vec::new();
        file.take(MAX_REPORT_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|source| RepositoryError::io("read capture report", source))?;
        if u64::try_from(bytes.len()).map_or(true, |length| length > MAX_REPORT_BYTES) {
            return Err(RepositoryError::IntegrityFailure);
        }
        let report: CaptureReportFile =
            serde_json::from_slice(&bytes).map_err(|_| RepositoryError::IntegrityFailure)?;
        if report.format_version != 1 || report.warnings.len() > MAX_CAPTURE_WARNINGS {
            return Err(RepositoryError::IntegrityFailure);
        }
        let mut warnings = CaptureWarnings::default();
        for warning in report.warnings {
            warnings.push(CaptureWarning::new(
                warning.kind,
                warning.path.as_deref(),
                warning.reason.as_deref(),
            ));
        }
        warnings.total = warnings.total.max(report.total);
        Ok(warnings)
    }
}
