use guardian_core::{
    BackupId, ProfileId, RepositoryId, RunFailureCode, RunId, RunKind, RunRecord, RunState,
    Timestamp, capture_history,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn line(
    at: &str,
    state: RunState,
    run: &str,
    profile: &str,
) -> Result<RunRecord, Box<dyn std::error::Error>> {
    let mut record = RunRecord::new(
        Timestamp::parse(at)?,
        RunKind::Capture,
        state,
        RunId::parse(run)?,
    );
    record.profile_id = Some(ProfileId::parse(profile)?);
    Ok(record)
}

#[test]
fn runs_pair_their_start_and_end_newest_first_across_storages() -> TestResult {
    let mut sealed = line("2026-12-16T03:10:00Z", RunState::Sealed, "run-a", "web")?;
    sealed.backup_id = Some(BackupId::parse("backup-a")?);
    sealed.warnings = Some(3);
    let mut failed = line("2026-12-15T03:02:00Z", RunState::Failed, "run-b", "web")?;
    failed.code = Some(RunFailureCode::Transport);
    let usb = vec![
        line("2026-12-15T03:00:00Z", RunState::Started, "run-b", "web")?,
        failed,
        line("2026-12-16T03:00:00Z", RunState::Started, "run-a", "web")?,
        sealed,
        line("2026-12-16T04:00:00Z", RunState::Started, "run-other", "db")?,
    ];
    let nas = vec![
        line("2026-12-16T05:00:00Z", RunState::Started, "run-c", "web")?,
        line(
            "2026-12-16T05:01:00Z",
            RunState::Interrupted,
            "run-c",
            "web",
        )?,
        line("2026-12-16T06:00:00Z", RunState::Started, "run-live", "web")?,
    ];
    let runs = capture_history(
        &ProfileId::parse("web")?,
        &[
            (RepositoryId::parse("usb")?, usb),
            (RepositoryId::parse("nas")?, nas),
        ],
    );
    let view: Vec<_> = runs
        .iter()
        .map(|run| (run.run_id.as_str(), run.state, run.repository_id.as_str()))
        .collect();
    assert_eq!(
        view,
        [
            ("run-live", RunState::Started, "nas"),
            ("run-c", RunState::Interrupted, "nas"),
            ("run-a", RunState::Sealed, "usb"),
            ("run-b", RunState::Failed, "usb"),
        ]
    );
    let done = &runs[2];
    assert_eq!(
        done.started_at.as_ref().map(Timestamp::as_str),
        Some("2026-12-16T03:00:00Z")
    );
    assert_eq!(
        (done.warnings, done.backup_id.as_ref().map(BackupId::as_str)),
        (Some(3), Some("backup-a"))
    );
    assert_eq!(runs[3].code, Some(RunFailureCode::Transport));
    assert!(runs[0].ended_at.is_none());
    Ok(())
}
