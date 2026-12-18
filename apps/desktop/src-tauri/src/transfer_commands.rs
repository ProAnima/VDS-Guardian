//! Downloading and uploading (ADR 0024): cancellable jobs with `transfer-progress`, recorded in the
//! local file-operation log. Nothing local or remote is overwritten.

use crate::capture_progress::ProgressReporter;
use crate::file_commands::{FileFailure, config_root, record, server_access};
use guardian_archive::{ArchiveLimits, extract_download, pack_local, place_download};
use guardian_core::{
    CancellationHandle, CaptureWarnings, FileOperationKind, JobRegistry, RemoteName, RunId,
    operation_path,
};
use guardian_ssh::{SshError, SystemOpenSsh, TransferItems, TransferProgress};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, sync::Arc};
use tauri::Manager;

/// The most a single download may stream before it is stopped.
const MAX_DOWNLOAD_BYTES: u64 = 64 * 1024 * 1024 * 1024;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferRequest {
    profile_id: String,
    folder: String,
    names: Vec<String>,
    /// The local folder to download into, or the local files and folders to upload.
    local_paths: Vec<String>,
    run_id: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferSummary {
    /// Where downloaded items were placed, or the names uploaded.
    pub items: Vec<String>,
    /// Links, special files and unusable names left out.
    pub skipped: Vec<String>,
    pub warnings: CaptureWarnings,
}

pub async fn download(
    app: tauri::AppHandle,
    request: TransferRequest,
) -> Result<TransferSummary, FileFailure> {
    run_job(app, request, FileOperationKind::Download).await
}

pub async fn upload(
    app: tauri::AppHandle,
    request: TransferRequest,
) -> Result<TransferSummary, FileFailure> {
    run_job(app, request, FileOperationKind::Upload).await
}

async fn run_job(
    app: tauri::AppHandle,
    request: TransferRequest,
    kind: FileOperationKind,
) -> Result<TransferSummary, FileFailure> {
    let root = config_root(&app)?;
    let run_id = RunId::parse(&request.run_id).map_err(|_| FileFailure::new("file_refused"))?;
    let handle = CancellationHandle::new();
    let registry = app.state::<JobRegistry>();
    let _registration = registry.register(run_id.clone(), handle.clone());
    let progress = Arc::new(TransferProgress::default());
    let _reporter = ProgressReporter::start_as(
        app.clone(),
        "transfer-progress",
        run_id,
        Arc::clone(&progress),
    );
    tauri::async_runtime::spawn_blocking(move || {
        let ssh = SystemOpenSsh::default()
            .with_cancellation(handle)
            .with_progress(progress);
        let paths = request
            .names
            .iter()
            .map(|name| format!("{}/{name}", request.folder.trim_end_matches('/')))
            .collect();
        let result = match kind {
            FileOperationKind::Download => download_blocking(&root, &ssh, &request),
            _ => upload_blocking(&root, &ssh, &request),
        };
        record(&root, &request.profile_id, kind, paths, &result);
        result
    })
    .await
    .map_err(|_| FileFailure::new("file_refused"))?
}

fn items(
    request: &TransferRequest,
) -> Result<(guardian_core::RemotePath, Vec<RemoteName>), FileFailure> {
    let folder = operation_path(&request.folder).map_err(FileFailure::from)?;
    let names = request
        .names
        .iter()
        .map(|name| RemoteName::parse(name.as_str()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(FileFailure::from)?;
    if names.is_empty() || names.len() > 1_000 {
        return Err(FileFailure::new("file_refused"));
    }
    Ok((folder, names))
}

fn download_blocking(
    root: &std::path::Path,
    ssh: &SystemOpenSsh,
    request: &TransferRequest,
) -> Result<TransferSummary, FileFailure> {
    let (folder, names) = items(request)?;
    let into = PathBuf::from(
        request
            .local_paths
            .first()
            .ok_or_else(|| FileFailure::new("local_unavailable"))?,
    );
    if !fs::metadata(&into).is_ok_and(|metadata| metadata.is_dir()) {
        return Err(FileFailure::new("local_unavailable"));
    }
    let access = server_access(root, &request.profile_id)?;
    // Both the stream and its extraction live in hidden names inside the chosen folder and are
    // always removed, so nothing half-done is left behind.
    let archive = into.join(format!(".vds-guardian-download-{}.tar.zst", request.run_id));
    let staging = into.join(format!(".vds-guardian-download-{}", request.run_id));
    let result = (|| {
        let (_, warnings) = ssh
            .download_to(
                &access.host,
                &access.user,
                &access.identity,
                TransferItems {
                    folder: &folder,
                    names: &names,
                },
                &archive,
                MAX_DOWNLOAD_BYTES,
            )
            .map_err(ssh_failure)?;
        let source = fs::File::open(&archive).map_err(|_| FileFailure::new("local_unavailable"))?;
        let (_, skipped) = extract_download(
            source,
            &staging,
            ArchiveLimits::conservative(),
            &CancellationHandle::new(),
        )
        .map_err(|_| FileFailure::new("transfer_too_large"))?;
        let placed =
            place_download(&staging, &into).map_err(|_| FileFailure::new("local_unavailable"))?;
        Ok(TransferSummary {
            items: placed
                .iter()
                .map(|path| path.display().to_string())
                .collect(),
            skipped,
            warnings,
        })
    })();
    let _ = fs::remove_file(&archive);
    let _ = fs::remove_dir_all(&staging);
    result
}

fn upload_blocking(
    root: &std::path::Path,
    ssh: &SystemOpenSsh,
    request: &TransferRequest,
) -> Result<TransferSummary, FileFailure> {
    let folder = operation_path(&request.folder).map_err(FileFailure::from)?;
    let chosen: Vec<PathBuf> = request.local_paths.iter().map(PathBuf::from).collect();
    if chosen.is_empty() || chosen.len() > 1_000 {
        return Err(FileFailure::new("local_unavailable"));
    }
    // A temporary archive of its own, created new and always removed.
    let archive =
        std::env::temp_dir().join(format!("vds-guardian-upload-{}.tar.zst", request.run_id));
    let result = send(root, ssh, request, &folder, &chosen, &archive);
    let _ = fs::remove_file(&archive);
    let report = result?;
    Ok(TransferSummary {
        items: report.names,
        skipped: report.skipped,
        warnings: CaptureWarnings::default(),
    })
}

fn send(
    root: &std::path::Path,
    ssh: &SystemOpenSsh,
    request: &TransferRequest,
    folder: &guardian_core::RemotePath,
    chosen: &[PathBuf],
    archive: &std::path::Path,
) -> Result<guardian_archive::PackReport, FileFailure> {
    let local = || FileFailure::new("local_unavailable");
    let output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(archive)
        .map_err(|_| local())?;
    let (file, report) =
        pack_local(chosen, output, ArchiveLimits::conservative()).map_err(pack_failure)?;
    file.sync_all().map_err(|_| local())?;
    let size = file.metadata().map_err(|_| local())?.len();
    let names = report
        .names
        .iter()
        .map(|name| RemoteName::parse(name.as_str()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(FileFailure::from)?;
    if names.is_empty() {
        return Err(local());
    }
    let access = server_access(root, &request.profile_id)?;
    let source = fs::File::open(archive).map_err(|_| local())?;
    ssh.upload_from(
        &access.host,
        &access.user,
        &access.identity,
        TransferItems {
            folder,
            names: &names,
        },
        source,
        size,
    )
    .map_err(FileFailure::from)?;
    Ok(report)
}

fn pack_failure(error: guardian_archive::TransferError) -> FileFailure {
    match error {
        guardian_archive::TransferError::TooLarge => FileFailure::new("transfer_too_large"),
        guardian_archive::TransferError::DuplicateName => FileFailure::new("file_conflict"),
        _ => FileFailure::new("local_unavailable"),
    }
}

fn ssh_failure(error: SshError) -> FileFailure {
    match error {
        SshError::Cancelled => FileFailure::new("transfer_cancelled"),
        SshError::DestinationUnavailable | SshError::LocalIo => {
            FileFailure::new("local_unavailable")
        }
        _ => FileFailure::new("server_unreachable"),
    }
}
