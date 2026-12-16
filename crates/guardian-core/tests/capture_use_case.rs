use guardian_core::{
    ArchiveInspectionPort, ArchiveInspectionPortError, AuditPort, BackupId, BackupStoragePort,
    CaptureAuditCode, CapturePortError, CaptureUseCaseError, CaptureWarning, CaptureWarningKind,
    CaptureWarnings, FilesystemCapturePort, FilesystemCaptureRequest, FilesystemCaptureUseCase,
    Manifest, ManifestSigner, PayloadEntry, PayloadPath, ProfileId, RunId, SealedBackup,
    StoragePortError, Timestamp,
};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

#[test]
fn transport_failure_is_audited_and_discarded() -> Result<(), Box<dyn std::error::Error>> {
    let storage = FakeStorage::default();
    let audit = FakeAudit::default();
    let use_case = FilesystemCaptureUseCase {
        capture: &FailingCapture,
        storage: &storage,
        inspector: &AcceptingInspector,
        audit: &audit,
    };
    assert!(use_case.execute(&request()?).is_err());
    assert_eq!(
        *storage.events.lock().map_err(|_| "lock")?,
        vec!["begin", "reserve", "discard"]
    );
    assert_eq!(
        *audit.codes.lock().map_err(|_| "lock")?,
        vec![CaptureAuditCode::Transport]
    );
    Ok(())
}

#[test]
fn successful_capture_registers_the_payload() -> Result<(), Box<dyn std::error::Error>> {
    let storage = FakeStorage::default();
    let audit = FakeAudit::default();
    let use_case = FilesystemCaptureUseCase {
        capture: &SuccessfulCapture,
        storage: &storage,
        inspector: &AcceptingInspector,
        audit: &audit,
    };
    assert_eq!(
        use_case.execute(&request()?)?.entry.logical_role,
        "filesystem"
    );
    assert_eq!(
        *storage.events.lock().map_err(|_| "lock")?,
        vec!["begin", "reserve", "register"]
    );
    assert!(audit.codes.lock().map_err(|_| "lock")?.is_empty());
    Ok(())
}

#[test]
fn rejected_archive_is_audited_and_discarded_before_registration()
-> Result<(), Box<dyn std::error::Error>> {
    let storage = FakeStorage::default();
    let audit = FakeAudit::default();
    let use_case = FilesystemCaptureUseCase {
        capture: &SuccessfulCapture,
        storage: &storage,
        inspector: &RejectingInspector,
        audit: &audit,
    };
    assert!(use_case.execute(&request()?).is_err());
    assert_eq!(
        *storage.events.lock().map_err(|_| "lock")?,
        vec!["begin", "reserve", "discard"]
    );
    assert_eq!(
        *audit.codes.lock().map_err(|_| "lock")?,
        vec![CaptureAuditCode::ArchivePolicy]
    );
    Ok(())
}

#[test]
fn files_that_changed_or_could_not_be_read_are_returned_as_warnings()
-> Result<(), Box<dyn std::error::Error>> {
    let storage = FakeStorage::default();
    let audit = FakeAudit::default();
    let capture = WarningCapture(vec![
        CaptureWarning::new(CaptureWarningKind::Changed, Some("srv/app/log.txt"), None),
        CaptureWarning::new(
            CaptureWarningKind::Unreadable,
            Some("srv/app/secret"),
            Some("Permission denied"),
        ),
    ]);
    let use_case = FilesystemCaptureUseCase {
        capture: &capture,
        storage: &storage,
        inspector: &AcceptingInspector,
        audit: &audit,
    };
    let captured = use_case.execute(&request()?)?;
    assert_eq!(captured.warnings.total, 2);
    assert_eq!(
        captured.warnings.warnings[1].reason.as_deref(),
        Some("Permission denied")
    );
    assert!(audit.codes.lock().map_err(|_| "lock")?.is_empty());
    Ok(())
}

#[test]
fn a_capture_that_could_read_none_of_its_roots_fails_and_is_discarded()
-> Result<(), Box<dyn std::error::Error>> {
    let storage = FakeStorage::default();
    let audit = FakeAudit::default();
    let capture = WarningCapture(vec![CaptureWarning::new(
        CaptureWarningKind::Unreadable,
        Some("srv/app"),
        Some("Permission denied"),
    )]);
    let use_case = FilesystemCaptureUseCase {
        capture: &capture,
        storage: &storage,
        inspector: &AcceptingInspector,
        audit: &audit,
    };
    assert_eq!(
        use_case.execute(&request()?).err(),
        Some(CaptureUseCaseError::NothingReadable)
    );
    assert_eq!(
        *storage.events.lock().map_err(|_| "lock")?,
        vec!["begin", "reserve", "discard"]
    );
    Ok(())
}

#[test]
fn warning_text_from_the_server_loses_control_characters_and_is_bounded() {
    let mut warnings = CaptureWarnings::default();
    for _ in 0..250 {
        warnings.push(CaptureWarning::new(
            CaptureWarningKind::Other,
            Some("a\u{1b}[2Jb\nc"),
            Some(&"x".repeat(5_000)),
        ));
    }
    assert_eq!(warnings.total, 250);
    assert_eq!(warnings.warnings.len(), guardian_core::MAX_CAPTURE_WARNINGS);
    assert_eq!(warnings.warnings[0].path.as_deref(), Some("a[2Jbc"));
    assert_eq!(
        warnings.warnings[0].reason.as_ref().map(String::len),
        Some(1_024)
    );
}

fn request() -> Result<FilesystemCaptureRequest, Box<dyn std::error::Error>> {
    Ok(FilesystemCaptureRequest {
        run_id: RunId::parse("run-001")?,
        profile_id: ProfileId::parse("profile-001")?,
        roots: vec!["/srv/app".to_owned()],
        payload_path: PayloadPath::parse("payload/filesystem.tar.zst")?,
    })
}

struct FailingCapture;
impl FilesystemCapturePort for FailingCapture {
    fn capture_to(
        &self,
        _: &FilesystemCaptureRequest,
        _: &Path,
    ) -> Result<CaptureWarnings, CapturePortError> {
        Err(CapturePortError::Transport)
    }
}
struct SuccessfulCapture;
impl FilesystemCapturePort for SuccessfulCapture {
    fn capture_to(
        &self,
        _: &FilesystemCaptureRequest,
        _: &Path,
    ) -> Result<CaptureWarnings, CapturePortError> {
        Ok(CaptureWarnings::default())
    }
}
struct WarningCapture(Vec<CaptureWarning>);
impl FilesystemCapturePort for WarningCapture {
    fn capture_to(
        &self,
        _: &FilesystemCaptureRequest,
        _: &Path,
    ) -> Result<CaptureWarnings, CapturePortError> {
        let mut warnings = CaptureWarnings::default();
        self.0
            .iter()
            .cloned()
            .for_each(|warning| warnings.push(warning));
        Ok(warnings)
    }
}
struct AcceptingInspector;
impl ArchiveInspectionPort for AcceptingInspector {
    fn inspect(&self, _: &Path) -> Result<(), ArchiveInspectionPortError> {
        Ok(())
    }
}
struct RejectingInspector;
impl ArchiveInspectionPort for RejectingInspector {
    fn inspect(&self, _: &Path) -> Result<(), ArchiveInspectionPortError> {
        Err(ArchiveInspectionPortError::Rejected)
    }
}

#[derive(Default)]
struct FakeStorage {
    events: Mutex<Vec<&'static str>>,
}
impl BackupStoragePort for FakeStorage {
    fn begin(&self, _: &RunId) -> Result<(), StoragePortError> {
        self.events
            .lock()
            .map_err(|_| StoragePortError::Unavailable)?
            .push("begin");
        Ok(())
    }
    fn reserve(&self, _: &PayloadPath) -> Result<PathBuf, StoragePortError> {
        self.events
            .lock()
            .map_err(|_| StoragePortError::Unavailable)?
            .push("reserve");
        Ok(std::env::temp_dir().join("guardian-core-test.tar.zst"))
    }
    fn register_payload_path(
        &self,
        _: &str,
        path: PayloadPath,
        _: &str,
    ) -> Result<PayloadEntry, StoragePortError> {
        self.events
            .lock()
            .map_err(|_| StoragePortError::Unavailable)?
            .push("register");
        PayloadEntry::new(
            "filesystem",
            path,
            1,
            "0000000000000000000000000000000000000000000000000000000000000000",
            "application/zstd",
        )
        .map_err(|_| StoragePortError::Rejected)
    }
    fn seal(
        &self,
        _: Manifest,
        _: Timestamp,
        _: &dyn ManifestSigner,
    ) -> Result<SealedBackup, StoragePortError> {
        self.events
            .lock()
            .map_err(|_| StoragePortError::Unavailable)?
            .push("seal");
        Ok(SealedBackup {
            backup_id: BackupId::parse("backup-001").map_err(|_| StoragePortError::Rejected)?,
            warnings: CaptureWarnings::default(),
        })
    }
    fn discard(&self, _: &RunId) -> Result<(), StoragePortError> {
        self.events
            .lock()
            .map_err(|_| StoragePortError::Unavailable)?
            .push("discard");
        Ok(())
    }
}
#[derive(Default)]
struct FakeAudit {
    codes: Mutex<Vec<CaptureAuditCode>>,
}
impl AuditPort for FakeAudit {
    fn capture_failed(&self, _: &RunId, code: CaptureAuditCode) {
        if let Ok(mut codes) = self.codes.lock() {
            codes.push(code);
        }
    }
}
