mod support;

use guardian_core::{
    BackupId, CaptureWarning, CaptureWarningKind, CaptureWarnings, CredentialId, PayloadPath,
    ProfileId, RunId, RunState, SecretStore, SecretStoreError, SecretValue,
};
use std::{collections::HashMap, fs, sync::Mutex};
use support::{TestResult, TestRoot, TestSigner, manifest, repository, timestamp};

/// A run that created its payload key and then stopped (the app closed): its staging directory,
/// the key and a `started` line are all that is left.
#[test]
fn an_interrupted_run_loses_its_partial_payload_and_keys_and_is_journaled() -> TestResult {
    let root = TestRoot::new()?;
    let repository = repository(&root)?;
    let secrets = MemorySecrets::default();
    repository.configure_recovery_key(&secrets)?;
    let keys_before = secrets.count()?;
    let run_id = RunId::parse("run-cut-short")?;
    repository.write_capture_audit(
        &run_id,
        RunState::Started,
        &ProfileId::parse("profile-web")?,
        None,
        None,
        None,
    )?;
    let staging = repository.begin_staging(run_id.clone())?;
    let path = PayloadPath::parse("payload/filesystem.tar.zst.enc")?;
    staging.write_payload(
        "filesystem",
        path.clone(),
        "application/zstd",
        b"half a capture",
    )?;
    staging.encrypt_and_register_payload_file(
        "filesystem",
        path,
        "application/zstd",
        &BackupId::parse("backup-never")?,
        &secrets,
    )?;
    assert_eq!(secrets.count()?, keys_before + 1);
    drop(staging);

    assert_eq!(
        repository.recover_interrupted_runs(&secrets)?,
        vec![run_id.clone()]
    );
    assert_eq!(secrets.count()?, keys_before);
    let quarantined = repository.root().join("quarantine/run-cut-short");
    assert!(quarantined.join("quarantine.json").is_file());
    assert!(!quarantined.join("payload").exists());
    assert!(!repository.root().join("staging/run-cut-short").exists());
    let last = repository.run_records()?.pop().ok_or("no journal line")?;
    assert_eq!((last.run_id, last.state), (run_id, RunState::Interrupted));
    assert_eq!(last.profile_id, Some(ProfileId::parse("profile-web")?));
    assert!(repository.recover_interrupted_runs(&secrets)?.is_empty());
    Ok(())
}

#[test]
fn a_live_run_is_never_touched() -> TestResult {
    let root = TestRoot::new()?;
    let repository = repository(&root)?;
    let secrets = MemorySecrets::default();
    let staging = repository.begin_staging(RunId::parse("run-live")?)?;
    assert!(repository.recover_interrupted_runs(&secrets)?.is_empty());
    // Lists and the journal stay readable while the run holds the lock.
    let reader = guardian_local_repository::LocalRepository::open_for_reading(
        repository.root(),
        repository.id().clone(),
    )?;
    assert!(reader.run_records()?.is_empty());
    assert!(repository.root().join("staging/run-live").is_dir());
    drop(staging);
    Ok(())
}

#[test]
fn a_sealed_backup_keeps_its_warnings_and_not_the_pending_key_list() -> TestResult {
    let root = TestRoot::new()?;
    let repository = repository(&root)?;
    let secrets = MemorySecrets::default();
    repository.configure_recovery_key(&secrets)?;
    let run_id = RunId::parse("run-warned")?;
    let staging = repository.begin_staging(run_id.clone())?;
    let path = PayloadPath::parse("payload/filesystem.tar.zst.enc")?;
    staging.write_payload(
        "filesystem",
        path.clone(),
        "application/zstd",
        b"live server data",
    )?;
    let payload = staging.encrypt_and_register_payload_file(
        "filesystem",
        path,
        "application/zstd",
        &BackupId::parse("backup-warned")?,
        &secrets,
    )?;
    let mut warnings = CaptureWarnings::default();
    warnings.push(CaptureWarning::new(
        CaptureWarningKind::Changed,
        Some("srv/app/app.log"),
        None,
    ));
    staging.write_capture_report(&warnings)?;
    let mut sealed_manifest = manifest("backup-warned", run_id)?;
    sealed_manifest.add_payload(payload)?;
    let sealed = staging.seal(
        sealed_manifest,
        timestamp("2026-12-16T10:00:00Z")?,
        &TestSigner::new(),
    )?;
    assert!(!sealed.path.join("credentials.json").exists());
    let report: serde_json::Value =
        serde_json::from_slice(&fs::read(sealed.path.join("reports/capture.json"))?)?;
    assert_eq!(report["formatVersion"], 1);
    assert_eq!(report["total"], 1);
    assert_eq!(report["warnings"][0]["kind"], "changed");
    assert_eq!(
        repository.capture_warnings(&BackupId::parse("backup-warned")?)?,
        warnings
    );
    fs::write(
        sealed.path.join("reports/capture.json"),
        br#"{"formatVersion":1,"total":1,"warnings":[],"shell":1}"#,
    )?;
    assert!(
        repository
            .capture_warnings(&BackupId::parse("backup-warned")?)
            .is_err()
    );
    Ok(())
}

#[derive(Default)]
struct MemorySecrets(Mutex<HashMap<String, Vec<u8>>>);

impl MemorySecrets {
    fn count(&self) -> Result<usize, SecretStoreError> {
        Ok(self
            .0
            .lock()
            .map_err(|_| SecretStoreError::OperationFailed)?
            .len())
    }
}

impl SecretStore for MemorySecrets {
    fn load(&self, id: &CredentialId) -> Result<Option<SecretValue>, SecretStoreError> {
        let values = self
            .0
            .lock()
            .map_err(|_| SecretStoreError::OperationFailed)?;
        Ok(values.get(id.as_str()).cloned().map(SecretValue::new))
    }
    fn store(&self, id: &CredentialId, secret: &SecretValue) -> Result<(), SecretStoreError> {
        let mut values = self
            .0
            .lock()
            .map_err(|_| SecretStoreError::OperationFailed)?;
        values.insert(id.as_str().to_owned(), secret.expose().to_vec());
        Ok(())
    }
    fn delete(&self, id: &CredentialId) -> Result<(), SecretStoreError> {
        let mut values = self
            .0
            .lock()
            .map_err(|_| SecretStoreError::OperationFailed)?;
        values.remove(id.as_str());
        Ok(())
    }
}
