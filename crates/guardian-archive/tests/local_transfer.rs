use guardian_archive::{ArchiveLimits, extract_download, pack_local, place_download};
use guardian_core::CancellationHandle;
use std::{fs, io::Cursor};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn chosen_items_round_trip_and_never_overwrite_on_arrival() -> TestResult {
    let source = tempfile::tempdir()?;
    fs::create_dir_all(source.path().join("site/assets"))?;
    fs::write(source.path().join("site/index.html"), b"<h1>hi</h1>")?;
    fs::write(source.path().join("site/assets/app.js"), b"console.log(1)")?;
    fs::write(source.path().join("notes.txt"), b"notes")?;
    #[cfg(unix)]
    std::os::unix::fs::symlink("/etc/passwd", source.path().join("site/passwd"))?;
    let chosen = [source.path().join("site"), source.path().join("notes.txt")];
    let (archive, report) = pack_local(&chosen, Vec::new(), ArchiveLimits::conservative())?;
    assert_eq!(report.names, ["site", "notes.txt"]);
    assert_eq!(report.bytes, 30);
    #[cfg(unix)]
    assert_eq!(report.skipped.len(), 1);

    let local = tempfile::tempdir()?;
    fs::write(local.path().join("notes.txt"), b"mine")?;
    let staging = local.path().join(".vds-guardian-download");
    let (_, skipped) = extract_download(
        Cursor::new(archive),
        &staging,
        ArchiveLimits::conservative(),
        &CancellationHandle::new(),
    )?;
    assert!(skipped.is_empty());
    let placed = place_download(&staging, local.path())?;
    assert_eq!(
        placed
            .iter()
            .filter_map(|path| path.file_name()?.to_str())
            .collect::<Vec<_>>(),
        ["notes (2).txt", "site"]
    );
    assert_eq!(fs::read(local.path().join("notes.txt"))?, b"mine");
    assert_eq!(fs::read(local.path().join("notes (2).txt"))?, b"notes");
    assert_eq!(
        fs::read(local.path().join("site/assets/app.js"))?,
        b"console.log(1)"
    );
    assert!(!staging.exists());
    Ok(())
}

#[test]
fn a_download_skips_links_but_still_refuses_escaping_paths() -> TestResult {
    let mut builder = tar::Builder::new(zstd::stream::write::Encoder::new(Vec::new(), 0)?);
    let mut link = tar::Header::new_gnu();
    link.set_entry_type(tar::EntryType::Symlink);
    link.set_size(0);
    builder.append_link(&mut link, "app/current", "/etc")?;
    let mut file = tar::Header::new_gnu();
    file.set_size(2);
    file.set_mode(0o644);
    builder.append_data(&mut file, "app/ok.txt", &b"ok"[..])?;
    let bytes = builder.into_inner()?.finish()?;
    let local = tempfile::tempdir()?;
    let (inspection, skipped) = extract_download(
        Cursor::new(bytes),
        &local.path().join("in"),
        ArchiveLimits::conservative(),
        &CancellationHandle::new(),
    )?;
    assert_eq!(
        (inspection.regular_files, skipped),
        (1, vec!["app/current".to_owned()])
    );
    assert!(!local.path().join("in/app/current").exists());

    let mut evil = tar::Builder::new(zstd::stream::write::Encoder::new(Vec::new(), 0)?);
    let mut header = tar::Header::new_gnu();
    header.set_size(1);
    header.as_old_mut().name[..9].copy_from_slice(b"../escape");
    header.set_cksum();
    evil.append(&header, &b"x"[..])?;
    let bytes = evil.into_inner()?.finish()?;
    assert!(
        extract_download(
            Cursor::new(bytes),
            &local.path().join("evil"),
            ArchiveLimits::conservative(),
            &CancellationHandle::new()
        )
        .is_err()
    );
    assert!(!local.path().join("escape").exists());
    Ok(())
}
