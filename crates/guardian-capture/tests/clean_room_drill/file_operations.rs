//! ADR 0024 against a real `sshd`: new folder, rename, dry-run-first delete, upload and download,
//! with their conflicts, and that nothing is overwritten on either side.

use super::{HOST_KEY_DEADLINE, READY_DEADLINE, support};
use guardian_archive::{ArchiveLimits, extract_download, pack_local, place_download};
use guardian_core::{CancellationHandle, DeletePreview, RemoteName, RemotePath};
use guardian_ssh::{PinnedHost, RemoteFileError, SshUser, SystemOpenSsh, TransferItems};
use std::{error::Error, fs};

#[test]
#[ignore = "requires Docker and a real SSH round trip; run via `npm run test:integration:drill`"]
fn the_file_manager_changes_only_what_was_asked() -> Result<(), Box<dyn Error>> {
    let source = support::Container::start(support::fixture_image()?)?;
    source.exec_root(&["sh", "-c", "mkdir -p /srv/files && printf old > /srv/files/report.txt && chown -R backup:backup /srv/files"])?;
    let workdir = tempfile::tempdir()?;
    let (private_key, public_key) = support::generate_keypair(workdir.path())?;
    source.install_public_key(&public_key)?;
    let host = PinnedHost::parse(
        "127.0.0.1",
        source.port(),
        "ssh-ed25519",
        source.host_key_base64(HOST_KEY_DEADLINE)?,
    )?;
    let user = SshUser::parse("backup")?;
    let ssh = SystemOpenSsh::default();
    support::wait_until_ssh_ready(&ssh, &host, &user, &private_key, READY_DEADLINE)?;
    let identity = support::identity_from_key_file(&private_key)?;
    let files = RemotePath::parse("/srv/files")?;
    let name = |value: &str| RemoteName::parse(value);

    ssh.create_folder(&host, &user, &identity, &files, &name("new dir")?)?;
    assert_eq!(
        ssh.create_folder(&host, &user, &identity, &files, &name("new dir")?),
        Err(RemoteFileError::Conflict)
    );
    assert_eq!(
        ssh.rename(
            &host,
            &user,
            &identity,
            &files,
            &name("report.txt")?,
            &name("new dir")?
        ),
        Err(RemoteFileError::Conflict)
    );
    ssh.rename(
        &host,
        &user,
        &identity,
        &files,
        &name("report.txt")?,
        &name("report-2025.txt")?,
    )?;

    // Upload: a new name lands; an existing one refuses the whole upload and moves nothing.
    let local = workdir.path().join("local");
    fs::create_dir_all(local.join("site"))?;
    fs::write(local.join("site/index.html"), b"<h1>new</h1>")?;
    fs::write(local.join("report-2025.txt"), b"mine")?;
    let upload = |chosen: &[std::path::PathBuf]| -> Result<(), Box<dyn Error>> {
        let (archive, report) = pack_local(chosen, Vec::new(), ArchiveLimits::conservative())?;
        let names: Vec<RemoteName> = report
            .names
            .iter()
            .map(|value| RemoteName::parse(value.as_str()))
            .collect::<Result<_, _>>()?;
        let size = archive.len() as u64;
        Ok(ssh.upload_from(
            &host,
            &user,
            &identity,
            TransferItems {
                folder: &files,
                names: &names,
            },
            std::io::Cursor::new(archive),
            size,
        )?)
    };
    upload(&[local.join("site")])?;
    let conflict = upload(&[local.join("report-2025.txt")])
        .err()
        .map(|error| error.to_string());
    assert_eq!(
        conflict.as_deref(),
        Some("an item with this name already exists")
    );

    // Download both back: the server copy of the report is unchanged, and a local name is kept.
    let into = workdir.path().join("downloads");
    fs::create_dir(&into)?;
    fs::write(into.join("report-2025.txt"), b"local")?;
    let archive = workdir.path().join("download.tar.zst");
    let names = [name("site")?, name("report-2025.txt")?];
    ssh.download_to(
        &host,
        &user,
        &identity,
        TransferItems {
            folder: &files,
            names: &names,
        },
        &archive,
        1 << 30,
    )?;
    let staging = into.join(".staging");
    extract_download(
        fs::File::open(&archive)?,
        &staging,
        ArchiveLimits::conservative(),
        &CancellationHandle::new(),
    )?;
    place_download(&staging, &into)?;
    assert_eq!(fs::read(into.join("report-2025.txt"))?, b"local");
    assert_eq!(fs::read(into.join("report-2025 (2).txt"))?, b"old");
    assert_eq!(fs::read(into.join("site/index.html"))?, b"<h1>new</h1>");

    // Delete: the preview counts, a stale preview is refused, a fresh one deletes.
    let site = RemotePath::parse("/srv/files/site")?;
    let preview = ssh.delete_preview(&host, &user, &identity, &site)?;
    assert_eq!(preview.entries, 2);
    let stale = DeletePreview {
        entries: preview.entries + 1,
        kib: preview.kib,
    };
    assert_eq!(
        ssh.delete(&host, &user, &identity, &site, stale),
        Err(RemoteFileError::Changed)
    );
    ssh.delete(&host, &user, &identity, &site, preview)?;
    assert_eq!(
        ssh.delete_preview(&host, &user, &identity, &site),
        Err(RemoteFileError::Missing)
    );
    Ok(())
}
