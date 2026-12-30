//! The file manager's simple operations (ADR 0024): new folder, rename, and dry-run-first delete.
//! Each is recorded in the local file-operation log, whatever its outcome.

use guardian_configuration::FileOperationLog;
use guardian_core::{
    DeletePreview, FileOperationError, FileOperationKind, FileOperationOutcome,
    FileOperationRecord, ProfileId, ProfileStorePort, RemoteName, Timestamp, deletion_allowed,
    operation_path, split_path,
};
use guardian_os_keyring::OsCredentialStore;
use guardian_profile_store::ProfileStore;
use guardian_ssh::{PinnedHost, RemoteFileError, SshIdentity, SshUser, SystemOpenSsh};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::Manager;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileFailure {
    pub code: &'static str,
    pub message: &'static str,
    pub remediation: &'static str,
}

/// Everything needed to reach one server.
pub(crate) struct ServerAccess {
    pub host: PinnedHost,
    pub user: SshUser,
    pub identity: SshIdentity,
}

pub(crate) fn server_access(root: &Path, profile_id: &str) -> Result<ServerAccess, FileFailure> {
    let id = ProfileId::parse(profile_id).map_err(|_| FileFailure::new("file_server_not_found"))?;
    let profile = ProfileStore::at(root.join("profiles"))
        .get(&id)
        .map_err(|_| FileFailure::new("local_storage_unavailable"))?
        .ok_or_else(|| FileFailure::new("file_server_not_found"))?;
    crate::password_login::require_usable(&profile)?;
    let endpoint = &profile.endpoint;
    let host = PinnedHost::parse(
        &endpoint.host,
        endpoint.port,
        &endpoint.host_pin.algorithm,
        &endpoint.host_pin.public_key_base64,
    )
    .map_err(|_| FileFailure::new("file_refused"))?;
    let user = SshUser::parse(&endpoint.user).map_err(|_| FileFailure::new("file_refused"))?;
    let identity = SshIdentity::from_store(&OsCredentialStore, &profile.credential_id)
        .map_err(|_| FileFailure::new("server_unreachable"))?;
    Ok(ServerAccess {
        host,
        user,
        identity,
    })
}

pub(crate) fn config_root(app: &tauri::AppHandle) -> Result<PathBuf, FileFailure> {
    app.path()
        .app_config_dir()
        .map_err(|_| FileFailure::new("local_storage_unavailable"))
}

/// Appends the outcome to the local log; a log that cannot be written never hides the outcome.
pub(crate) fn record<T>(
    root: &Path,
    profile_id: &str,
    kind: FileOperationKind,
    paths: Vec<String>,
    result: &Result<T, FileFailure>,
) {
    let (Ok(at), Ok(profile_id)) = (Timestamp::now(), ProfileId::parse(profile_id)) else {
        return;
    };
    let (outcome, code) = match result {
        Ok(_) => (FileOperationOutcome::Succeeded, None),
        Err(failure) if failure.code == "transfer_cancelled" => (
            FileOperationOutcome::Cancelled,
            Some(failure.code.to_owned()),
        ),
        Err(failure) => (FileOperationOutcome::Failed, Some(failure.code.to_owned())),
    };
    let _ = FileOperationLog::at(root.join("audit")).append(&FileOperationRecord {
        at,
        profile_id,
        kind,
        paths,
        outcome,
        code,
    });
}

pub fn create_folder(
    root: &Path,
    profile_id: &str,
    folder: &str,
    name: &str,
) -> Result<(), FileFailure> {
    let result = (|| {
        let folder = operation_path(folder)?;
        let name = RemoteName::parse(name)?;
        Ok::<_, FileOperationError>((folder, name))
    })()
    .map_err(FileFailure::from)
    .and_then(|(folder, name)| {
        let access = server_access(root, profile_id)?;
        SystemOpenSsh::default()
            .create_folder(&access.host, &access.user, &access.identity, &folder, &name)
            .map_err(FileFailure::from)
    });
    record(
        root,
        profile_id,
        FileOperationKind::CreateFolder,
        vec![format!("{folder}/{name}")],
        &result,
    );
    result
}

pub fn rename(
    root: &Path,
    profile_id: &str,
    path: &str,
    new_name: &str,
) -> Result<(), FileFailure> {
    let result = (|| {
        let (folder, from) = split_path(&operation_path(path)?)?;
        Ok::<_, FileOperationError>((folder, from, RemoteName::parse(new_name)?))
    })()
    .map_err(FileFailure::from)
    .and_then(|(folder, from, to)| {
        let access = server_access(root, profile_id)?;
        SystemOpenSsh::default()
            .rename(
                &access.host,
                &access.user,
                &access.identity,
                &folder,
                &from,
                &to,
            )
            .map_err(FileFailure::from)
    });
    record(
        root,
        profile_id,
        FileOperationKind::Rename,
        vec![path.to_owned(), new_name.to_owned()],
        &result,
    );
    result
}

pub fn delete_preview(
    root: &Path,
    profile_id: &str,
    path: &str,
) -> Result<DeletePreview, FileFailure> {
    let path = operation_path(path).map_err(FileFailure::from)?;
    deletion_allowed(&path).map_err(FileFailure::from)?;
    let access = server_access(root, profile_id)?;
    SystemOpenSsh::default()
        .delete_preview(&access.host, &access.user, &access.identity, &path)
        .map_err(FileFailure::from)
}

pub fn delete(
    root: &Path,
    profile_id: &str,
    path: &str,
    confirmed: DeletePreview,
) -> Result<(), FileFailure> {
    let result = operation_path(path)
        .and_then(|path| deletion_allowed(&path).map(|()| path))
        .map_err(FileFailure::from)
        .and_then(|path| {
            let access = server_access(root, profile_id)?;
            SystemOpenSsh::default()
                .delete(
                    &access.host,
                    &access.user,
                    &access.identity,
                    &path,
                    confirmed,
                )
                .map_err(FileFailure::from)
        });
    record(
        root,
        profile_id,
        FileOperationKind::Delete,
        vec![path.to_owned()],
        &result,
    );
    result
}

impl From<FileOperationError> for FileFailure {
    fn from(error: FileOperationError) -> Self {
        Self::new(match error {
            FileOperationError::InvalidName => "file_invalid_name",
            FileOperationError::InvalidPath => "file_refused",
            FileOperationError::Protected => "file_protected",
            FileOperationError::Conflict => "file_conflict",
            FileOperationError::Changed => "file_changed",
        })
    }
}

impl From<RemoteFileError> for FileFailure {
    fn from(error: RemoteFileError) -> Self {
        Self::new(match error {
            RemoteFileError::Conflict => "file_conflict",
            RemoteFileError::Missing => "file_missing",
            RemoteFileError::Changed => "file_changed",
            RemoteFileError::Refused => "file_refused",
            RemoteFileError::Ssh(guardian_ssh::SshError::Cancelled) => "transfer_cancelled",
            RemoteFileError::Ssh(_) => "server_unreachable",
        })
    }
}

impl FileFailure {
    /// The interface shows its own words for each code; the English text is for logs and MCP.
    pub(crate) fn new(code: &'static str) -> Self {
        let (message, remediation) = match code {
            "file_conflict" => (
                "An item with this name already exists.",
                "Choose another name or remove the existing item first.",
            ),
            "file_missing" => (
                "The item no longer exists on the server.",
                "Refresh the folder.",
            ),
            "file_changed" => (
                "The content changed after it was previewed.",
                "Preview the deletion again.",
            ),
            "file_protected" => (
                "This folder may not be deleted.",
                "Choose a folder inside it.",
            ),
            "file_invalid_name" => (
                "The name is not valid.",
                "Use a name without slashes or control characters.",
            ),
            "server_unreachable" => (
                "The server did not answer.",
                "Check that it is online and try again.",
            ),
            "transfer_cancelled" => (
                "The transfer was cancelled.",
                "Start it again if it is still needed.",
            ),
            "transfer_too_large" => (
                "The selection exceeds the transfer limits.",
                "Choose fewer or smaller items.",
            ),
            "local_unavailable" => (
                "The local folder or files could not be used.",
                "Check the folder and try again.",
            ),
            _ => (
                "The server refused the operation.",
                "Check the account's permissions on the server.",
            ),
        };
        Self {
            code,
            message,
            remediation,
        }
    }
}
