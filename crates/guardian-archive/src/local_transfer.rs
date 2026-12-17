//! The local side of the file manager (ADR 0024): packing chosen files and folders for an upload
//! without following symlinks, and placing a download into a folder without overwriting anything.

use crate::{ArchiveLimits, ArchiveWriteError, TarZstdWriter};
use guardian_core::ArchivePath;
use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
};
use thiserror::Error;

/// What was packed: the top-level names, and what was left out (symlinks, special files, names
/// that are not UTF-8 or not safe archive paths).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct PackReport {
    pub names: Vec<String>,
    pub skipped: Vec<String>,
    pub files: u64,
    pub bytes: u64,
}

#[derive(Debug, Error)]
pub enum TransferError {
    #[error("a chosen item could not be read")]
    Unreadable,
    #[error("the selection exceeds the transfer limits")]
    TooLarge,
    #[error("two chosen items have the same name")]
    DuplicateName,
    #[error(transparent)]
    Write(#[from] ArchiveWriteError),
}

/// Packs `paths` (each becomes a top-level item named after its last segment) into `output`.
pub fn pack_local<W: Write>(
    paths: &[PathBuf],
    output: W,
    limits: ArchiveLimits,
) -> Result<(W, PackReport), TransferError> {
    let mut writer = TarZstdWriter::new(output)?;
    let mut report = PackReport::default();
    for path in paths {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or(TransferError::Unreadable)?;
        if report.names.iter().any(|known| known == name) {
            return Err(TransferError::DuplicateName);
        }
        let Ok(archive_path) = ArchivePath::parse(name) else {
            report.skipped.push(path.display().to_string());
            continue;
        };
        pack_entry(&mut writer, path, &archive_path, &mut report, limits)?;
        report.names.push(name.to_owned());
    }
    Ok((writer.finish()?, report))
}

fn pack_entry<W: Write>(
    writer: &mut TarZstdWriter<W>,
    path: &Path,
    archive_path: &ArchivePath,
    report: &mut PackReport,
    limits: ArchiveLimits,
) -> Result<(), TransferError> {
    let metadata = fs::symlink_metadata(path).map_err(|_| TransferError::Unreadable)?;
    report.files += 1;
    if report.files > limits.max_entries {
        return Err(TransferError::TooLarge);
    }
    if metadata.is_dir() {
        writer.append_directory(archive_path)?;
        let mut children: Vec<_> = fs::read_dir(path)
            .map_err(|_| TransferError::Unreadable)?
            .filter_map(Result::ok)
            .collect();
        children.sort_by_key(fs::DirEntry::file_name);
        for child in children {
            let child_path = child.path();
            match child.file_name().to_str().and_then(|name| {
                ArchivePath::parse(format!("{}/{name}", archive_path.as_str())).ok()
            }) {
                Some(child_archive) => {
                    pack_entry(writer, &child_path, &child_archive, report, limits)?
                }
                None => report.skipped.push(child_path.display().to_string()),
            }
        }
        return Ok(());
    }
    if !metadata.is_file() {
        report.skipped.push(path.display().to_string());
        return Ok(());
    }
    report.bytes = report.bytes.saturating_add(metadata.len());
    if metadata.len() > limits.max_file_bytes || report.bytes > limits.max_expanded_bytes {
        return Err(TransferError::TooLarge);
    }
    let mut file = File::open(path).map_err(|_| TransferError::Unreadable)?;
    writer.append_file(archive_path, metadata.len(), &mut file)?;
    Ok(())
}

/// Moves every top-level item of `staging` into `into` under its own name, or `name (2)`,
/// `name (3)`… when that name is taken, then removes `staging`. Returns the placed paths.
pub fn place_download(staging: &Path, into: &Path) -> Result<Vec<PathBuf>, TransferError> {
    let mut placed = Vec::new();
    let mut items: Vec<_> = fs::read_dir(staging)
        .map_err(|_| TransferError::Unreadable)?
        .filter_map(Result::ok)
        .collect();
    items.sort_by_key(fs::DirEntry::file_name);
    for item in items {
        let target = free_name(into, &item.file_name().to_string_lossy());
        fs::rename(item.path(), &target).map_err(|_| TransferError::Unreadable)?;
        placed.push(target);
    }
    fs::remove_dir_all(staging).map_err(|_| TransferError::Unreadable)?;
    Ok(placed)
}

fn free_name(into: &Path, name: &str) -> PathBuf {
    let first = into.join(name);
    if fs::symlink_metadata(&first).is_err() {
        return first;
    }
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, format!(".{extension}")),
        _ => (name, String::new()),
    };
    (2..)
        .map(|number| into.join(format!("{stem} ({number}){extension}")))
        .find(|candidate| fs::symlink_metadata(candidate).is_err())
        .unwrap_or(first)
}
