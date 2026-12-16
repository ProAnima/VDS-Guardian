//! ADR 0023 against a real `sshd` and GNU `tar`: a file the backup account cannot read is a
//! warning on a sealed backup, and a capture that can read none of its roots fails cleanly.

use super::{HOST_KEY_DEADLINE, READY_DEADLINE, support};
use guardian_archive::ArchiveLimits;
use guardian_capture::{FilesystemCaptureComposition, SYSTEM_DISK_SPACE};
use guardian_core::{
    CaptureUseCaseError, CaptureWarningKind, CredentialId, FilesystemBackupRequest,
    FilesystemCaptureRequest, PayloadPath, ProfileId, RepositoryId, RunFailureCode, RunId,
    RunState, SecretStore, SecretValue, Timestamp, VdsProfile,
};
use guardian_local_repository::LocalRepository;
use guardian_ssh::{PinnedHost, SshUser, SystemOpenSsh};
use std::error::Error;

struct Drill {
    _source: support::Container,
    _workdir: tempfile::TempDir,
    repository: LocalRepository,
    vault: guardian_vault::EncryptedFileVault,
    profile: VdsProfile,
    ssh: SystemOpenSsh,
}

fn drill(name: &str, prepare: &[&[&str]]) -> Result<Drill, Box<dyn Error>> {
    let source = support::Container::start(support::fixture_image()?)?;
    for command in prepare {
        source.exec_root(command)?;
    }
    let workdir = tempfile::tempdir()?;
    let (private_key, public_key) = support::generate_keypair(workdir.path())?;
    source.install_public_key(&public_key)?;
    let host_key = source.host_key_base64(HOST_KEY_DEADLINE)?;
    let ssh = SystemOpenSsh::default();
    let host = PinnedHost::parse("127.0.0.1", source.port(), "ssh-ed25519", host_key.clone())?;
    support::wait_until_ssh_ready(
        &ssh,
        &host,
        &SshUser::parse("backup")?,
        &private_key,
        READY_DEADLINE,
    )?;
    let vault_dir = workdir.path().join("vault");
    std::fs::create_dir(&vault_dir)?;
    let vault = support::open_vault(&vault_dir)?;
    let credential = CredentialId::parse(format!("{name}-credential"))?;
    vault.store(&credential, &SecretValue::new(std::fs::read(&private_key)?))?;
    let profile = support::drill_profile(
        ProfileId::parse(format!("{name}-source"))?,
        credential,
        source.port(),
        &host_key,
    )?;
    let repository = LocalRepository::open(
        workdir.path().join("repository"),
        RepositoryId::parse(format!("{name}-repo"))?,
    )?;
    repository.configure_recovery_key(&vault)?;
    Ok(Drill {
        _source: source,
        _workdir: workdir,
        repository,
        vault,
        profile,
        ssh,
    })
}

fn capture(
    drill: &Drill,
    roots: &[&str],
    run: &str,
) -> Result<guardian_core::SealedBackup, CaptureUseCaseError> {
    let audit = support::NoopAudit;
    let composition = FilesystemCaptureComposition {
        repository: &drill.repository,
        ssh: &drill.ssh,
        profile: &drill.profile,
        credentials: &drill.vault,
        audit: &audit,
        disk_space: &SYSTEM_DISK_SPACE,
        archive_limits: ArchiveLimits::conservative(),
    };
    let run_id = RunId::parse(run).map_err(|_| CaptureUseCaseError::NothingReadable)?;
    let manifest =
        support::drill_manifest(&format!("{run}-backup"), run_id.clone(), &drill.profile)
            .map_err(|_| CaptureUseCaseError::NothingReadable)?;
    let request = FilesystemBackupRequest {
        capture: FilesystemCaptureRequest {
            run_id,
            profile_id: drill.profile.profile_id.clone(),
            roots: roots.iter().map(|root| (*root).to_owned()).collect(),
            payload_path: PayloadPath::parse("payload/filesystem-000.tar.zst.enc")
                .map_err(|_| CaptureUseCaseError::NothingReadable)?,
        },
        manifest,
        sealed_at: Timestamp::parse("2026-12-16T12:00:01Z")
            .map_err(|_| CaptureUseCaseError::NothingReadable)?,
    };
    composition.execute(request, None, &support::TestSigner::new())
}

#[test]
#[ignore = "requires Docker and a real SSH round trip; run via `npm run test:integration:drill`"]
fn an_unreadable_file_is_a_warning_on_a_sealed_backup() -> Result<(), Box<dyn Error>> {
    let drill = drill(
        "warned",
        &[&[
            "sh",
            "-c",
            "printf secret > /srv/app/secret.key && chown root:root /srv/app/secret.key && chmod 600 /srv/app/secret.key",
        ]],
    )?;
    let sealed = capture(&drill, &["/srv/app"], "warned-run")?;
    let unreadable: Vec<_> = sealed
        .warnings
        .warnings
        .iter()
        .filter(|warning| warning.kind == CaptureWarningKind::Unreadable)
        .filter_map(|warning| warning.path.as_deref())
        .collect();
    assert_eq!(unreadable, ["/srv/app/secret.key"], "{:?}", sealed.warnings);
    assert_eq!(
        drill.repository.capture_warnings(&sealed.backup_id)?,
        sealed.warnings
    );
    let sealed_line = drill
        .repository
        .run_records()?
        .into_iter()
        .find(|record| record.state == RunState::Sealed)
        .ok_or("no sealed line")?;
    assert_eq!(sealed_line.warnings, Some(sealed.warnings.total));
    Ok(())
}

#[test]
#[ignore = "requires Docker and a real SSH round trip; run via `npm run test:integration:drill`"]
fn a_capture_that_reads_none_of_its_roots_fails_and_leaves_nothing_behind()
-> Result<(), Box<dyn Error>> {
    let drill = drill(
        "unreadable",
        &[&[
            "sh",
            "-c",
            "mkdir -p /srv/locked && chmod 700 /srv/locked && chown root:root /srv/locked",
        ]],
    )?;
    let failure = capture(&drill, &["/srv/locked"], "unreadable-run").err();
    assert_eq!(failure, Some(CaptureUseCaseError::NothingReadable));
    let last = drill
        .repository
        .run_records()?
        .pop()
        .ok_or("no journal line")?;
    assert_eq!(
        (last.state, last.code),
        (RunState::Failed, Some(RunFailureCode::NothingReadable))
    );
    assert!(
        std::fs::read_dir(drill.repository.root().join("staging"))?
            .filter_map(Result::ok)
            .all(|entry| entry.file_name() == "restore")
    );
    Ok(())
}
