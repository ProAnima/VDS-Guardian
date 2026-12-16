mod support;

use guardian_core::{BackupId, PayloadPath, ProfileId, RunFailureCode, RunId, RunKind, RunState};
use std::fs;
use support::{TestResult, TestRoot, TestSigner, manifest, repository, timestamp};

#[test]
fn capture_records_name_the_server_and_the_failure() -> TestResult {
    let root = TestRoot::new()?;
    let repository = repository(&root)?;
    let (run_id, profile_id) = (
        RunId::parse("run-capture")?,
        ProfileId::parse("profile-web")?,
    );
    repository.write_capture_audit(&run_id, RunState::Started, &profile_id, None, None, None)?;
    repository.write_capture_audit(
        &run_id,
        RunState::Failed,
        &profile_id,
        None,
        Some(RunFailureCode::Transport),
        None,
    )?;
    let records = repository.run_records()?;
    assert_eq!(records.len(), 2);
    let failed = records.last().ok_or("no record")?;
    assert_eq!(
        (failed.kind, failed.state),
        (RunKind::Capture, RunState::Failed)
    );
    assert_eq!(failed.profile_id.as_ref(), Some(&profile_id));
    assert_eq!(failed.code, Some(RunFailureCode::Transport));
    assert!(!failed.legacy);
    Ok(())
}

#[test]
fn old_per_state_files_fold_into_the_journal_and_are_removed() -> TestResult {
    let root = TestRoot::new()?;
    let repository = repository(&root)?;
    let audit = root.path().join("audit");
    fs::write(
        audit.join("capture-run-old-sealed.json"),
        br#"{"state":"sealed","runId":"run-old","backupId":"backup-old"}"#,
    )?;
    fs::write(
        audit.join("deploy-run-dep-completed.json"),
        br#"{"state":"completed","runId":"run-dep","backupId":"backup-old","targetProfileId":"profile-new"}"#,
    )?;
    fs::write(audit.join("capture-run-bad-failed.json"), b"not json")?;
    fs::write(audit.join("retention-plan-1-approved.json"), b"{}")?;
    let profile_id = ProfileId::parse("profile-web")?;
    repository.write_capture_audit(
        &RunId::parse("run-new")?,
        RunState::Started,
        &profile_id,
        None,
        None,
        None,
    )?;

    let records = repository.run_records()?;
    assert_eq!(records.len(), 3);
    let legacy: Vec<_> = records.iter().filter(|record| record.legacy).collect();
    assert_eq!(legacy.len(), 2);
    let deploy = legacy
        .iter()
        .find(|record| record.kind == RunKind::Deploy)
        .ok_or("no deploy")?;
    assert_eq!(
        deploy.profile_id.as_ref().map(ProfileId::as_str),
        Some("profile-new")
    );
    let capture = legacy
        .iter()
        .find(|record| record.kind == RunKind::Capture)
        .ok_or("no capture")?;
    assert_eq!(
        capture.backup_id.as_ref().map(BackupId::as_str),
        Some("backup-old")
    );
    assert!(capture.profile_id.is_none());
    assert!(!audit.join("capture-run-old-sealed.json").exists());
    assert!(!audit.join("deploy-run-dep-completed.json").exists());
    // Unreadable records and retention's own protocol files stay untouched.
    assert!(audit.join("capture-run-bad-failed.json").exists());
    assert!(audit.join("retention-plan-1-approved.json").exists());
    Ok(())
}

#[test]
fn a_damaged_line_is_skipped_and_a_missing_journal_is_empty() -> TestResult {
    let root = TestRoot::new()?;
    let repository = repository(&root)?;
    assert!(repository.run_records()?.is_empty());
    let profile_id = ProfileId::parse("profile-web")?;
    repository.write_capture_audit(
        &RunId::parse("run-a")?,
        RunState::Started,
        &profile_id,
        None,
        None,
        None,
    )?;
    let journal = root.path().join("audit/journal.jsonl");
    let mut bytes = fs::read(&journal)?;
    bytes.extend_from_slice(b"{\"truncated\n");
    fs::write(&journal, bytes)?;
    repository.write_capture_audit(
        &RunId::parse("run-b")?,
        RunState::Cancelled,
        &profile_id,
        None,
        None,
        None,
    )?;
    let states: Vec<_> = repository
        .run_records()?
        .iter()
        .map(|record| record.state)
        .collect();
    assert_eq!(states, [RunState::Started, RunState::Cancelled]);
    Ok(())
}

#[test]
fn the_catalog_lists_sealed_backups_and_reports_damaged_ones() -> TestResult {
    let root = TestRoot::new()?;
    let repository = repository(&root)?;
    let signer = TestSigner::new();
    for (backup, run, bytes) in [
        ("backup-a", "run-a", &b"first"[..]),
        ("backup-b", "run-b", &b"second bytes"[..]),
    ] {
        let run_id = RunId::parse(run)?;
        let staging = repository.begin_staging(run_id.clone())?;
        let payload = staging.write_payload(
            "filesystem",
            PayloadPath::parse("payload/filesystem-000.tar.zst")?,
            "application/zstd",
            bytes,
        )?;
        let mut sealed = manifest(backup, run_id)?;
        sealed.add_payload(payload)?;
        staging.seal(sealed, timestamp("2026-07-13T12:05:00Z")?, &signer)?;
    }
    fs::write(
        root.path()
            .join("backups/backup-b/payload/filesystem-000.tar.zst"),
        b"short",
    )?;
    fs::create_dir(root.path().join("backups/not-a-backup"))?;

    let catalog = repository.backup_catalog(&signer)?;
    assert_eq!(catalog.entries.len(), 1);
    let entry = catalog.entries.first().ok_or("no entry")?;
    assert_eq!(
        (entry.backup_id.as_str(), entry.stored_bytes),
        ("backup-a", 5)
    );
    assert_eq!(entry.payload_roles, ["filesystem"]);
    let mut damaged = catalog.damaged.clone();
    damaged.sort();
    assert_eq!(damaged, ["backup-b", "not-a-backup"]);
    Ok(())
}

#[test]
fn the_catalog_reads_while_another_writer_holds_the_repository() -> TestResult {
    let root = TestRoot::new()?;
    let repository = repository(&root)?;
    let signer = TestSigner::new();
    let _staging = repository.begin_staging(RunId::parse("run-busy")?)?;
    assert!(repository.backup_catalog(&signer)?.entries.is_empty());
    Ok(())
}
