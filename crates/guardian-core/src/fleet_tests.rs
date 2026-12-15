use super::*;
use crate::{BackupCatalogEntry, RunId};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn entry(
    backup: &str,
    profile: &str,
    sealed_at: &str,
    bytes: u64,
) -> Result<BackupCatalogEntry, Box<dyn std::error::Error>> {
    Ok(BackupCatalogEntry {
        backup_id: BackupId::parse(backup)?,
        run_id: RunId::parse(format!("run-{backup}"))?,
        source_profile_id: ProfileId::parse(profile)?,
        created_at: Timestamp::parse(sealed_at)?,
        sealed_at: Timestamp::parse(sealed_at)?,
        stored_bytes: bytes,
        payload_roles: vec!["filesystem".to_owned()],
        roots: vec!["/srv/app".to_owned()],
    })
}

fn run(
    profile: Option<&str>,
    kind: RunKind,
    state: RunState,
    at: &str,
) -> Result<RunRecord, Box<dyn std::error::Error>> {
    let mut record = RunRecord::new(
        Timestamp::parse(at)?,
        kind,
        state,
        RunId::parse(format!("run-{at}").replace(':', "-"))?,
    );
    record.profile_id = profile.map(ProfileId::parse).transpose()?;
    record.code = (state == RunState::Failed).then_some(RunFailureCode::Transport);
    Ok(record)
}

#[test]
fn a_server_gets_its_newest_backup_and_a_newer_failure() -> TestResult {
    let repository = RepositoryId::parse("repo-usb")?;
    let catalog = BackupCatalog {
        entries: vec![
            entry("backup-1", "web", "2026-12-13T03:00:00Z", 10)?,
            entry("backup-2", "web", "2026-12-14T03:00:00Z", 20)?,
            entry("backup-3", "db", "2026-12-14T04:00:00Z", 99)?,
        ],
        damaged: Vec::new(),
    };
    let runs = [
        run(
            Some("web"),
            RunKind::Capture,
            RunState::Started,
            "2026-12-15T03:00:00Z",
        )?,
        run(
            Some("web"),
            RunKind::Capture,
            RunState::Failed,
            "2026-12-15T03:01:00Z",
        )?,
        run(
            Some("web"),
            RunKind::Capture,
            RunState::Sealed,
            "2026-12-14T03:00:00Z",
        )?,
        run(
            Some("web"),
            RunKind::Deploy,
            RunState::Failed,
            "2026-12-15T05:00:00Z",
        )?,
        run(
            Some("db"),
            RunKind::Capture,
            RunState::Cancelled,
            "2026-12-15T06:00:00Z",
        )?,
    ];
    let history = [RepositoryHistory {
        repository_id: &repository,
        catalog: &catalog,
        runs: &runs,
    }];
    let status = summarize_server_backups(&[ProfileId::parse("web")?], &history);
    let web = status.first().ok_or("no status")?;
    assert_eq!((web.backup_count, web.stored_bytes), (2, 30));
    let last = web.last_backup.as_ref().ok_or("no last backup")?;
    assert_eq!(
        (last.backup_id.as_str(), last.repository_id.as_str()),
        ("backup-2", "repo-usb")
    );
    let outcome = web.last_outcome.as_ref().ok_or("no outcome")?;
    assert_eq!(
        (outcome.state, outcome.code),
        (RunState::Failed, Some(RunFailureCode::Transport))
    );
    let states: Vec<_> = web.recent.iter().map(|outcome| outcome.state).collect();
    assert_eq!(
        states,
        [RunState::Sealed, RunState::Sealed, RunState::Failed]
    );
    Ok(())
}

#[test]
fn backups_in_every_repository_count_and_recent_keeps_the_latest_fourteen() -> TestResult {
    let (usb, nas) = (
        RepositoryId::parse("repo-usb")?,
        RepositoryId::parse("repo-nas")?,
    );
    let mut usb_catalog = BackupCatalog::default();
    for day in 1..=20 {
        usb_catalog.entries.push(entry(
            &format!("backup-{day}"),
            "web",
            &format!("2026-11-{day:02}T03:00:00Z"),
            1,
        )?);
    }
    let nas_catalog = BackupCatalog {
        entries: vec![entry("backup-nas", "web", "2026-12-01T03:00:00Z", 5)?],
        damaged: vec!["backup-broken".to_owned()],
    };
    let history = [
        RepositoryHistory {
            repository_id: &usb,
            catalog: &usb_catalog,
            runs: &[],
        },
        RepositoryHistory {
            repository_id: &nas,
            catalog: &nas_catalog,
            runs: &[],
        },
    ];
    let status = summarize_server_backups(&[ProfileId::parse("web")?], &history);
    let web = status.first().ok_or("no status")?;
    assert_eq!((web.backup_count, web.stored_bytes), (21, 25));
    assert_eq!(web.recent.len(), RECENT_OUTCOMES);
    assert_eq!(
        web.recent
            .last()
            .and_then(|o| o.backup_id.as_ref())
            .map(BackupId::as_str),
        Some("backup-nas")
    );
    assert_eq!(
        web.last_backup.as_ref().map(|l| l.repository_id.as_str()),
        Some("repo-nas")
    );
    Ok(())
}

#[test]
fn a_server_without_history_and_legacy_records_without_a_server_stay_empty() -> TestResult {
    let repository = RepositoryId::parse("repo-usb")?;
    let catalog = BackupCatalog::default();
    let runs = [run(
        None,
        RunKind::Capture,
        RunState::Failed,
        "2026-12-15T03:01:00Z",
    )?];
    let history = [RepositoryHistory {
        repository_id: &repository,
        catalog: &catalog,
        runs: &runs,
    }];
    let status = summarize_server_backups(&[ProfileId::parse("lab")?], &history);
    let lab = status.first().ok_or("no status")?;
    assert_eq!(lab.backup_count, 0);
    assert!(lab.last_backup.is_none() && lab.last_outcome.is_none() && lab.recent.is_empty());
    Ok(())
}
