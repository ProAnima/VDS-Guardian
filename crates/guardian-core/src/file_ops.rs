//! The file manager's rules (ADR 0024): what a remote name may be, which folders may never be
//! deleted, the dry-run that a deletion must match, and the local record of every operation.

use crate::{ProfileId, RemotePath, Timestamp};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Top-level folders a deletion may never remove, besides `/` itself.
const PROTECTED_TOP_LEVEL: [&str; 17] = [
    "bin", "boot", "dev", "etc", "home", "lib", "lib64", "opt", "proc", "root", "run", "sbin",
    "srv", "sys", "tmp", "usr", "var",
];
/// Virtual filesystems nothing below may be deleted from.
const PROTECTED_TREES: [&str; 3] = ["/proc", "/sys", "/dev"];

/// One path segment on the server: not empty, not `.` or `..`, no `/`, no control characters, at
/// most 255 bytes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct RemoteName(String);

impl RemoteName {
    pub fn parse(value: impl Into<String>) -> Result<Self, FileOperationError> {
        let value = value.into();
        let valid = !value.is_empty()
            && value.len() <= 255
            && value != "."
            && value != ".."
            && !value.contains('/')
            && !value.chars().any(char::is_control);
        valid
            .then_some(Self(value))
            .ok_or(FileOperationError::InvalidName)
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A path an operation may act on: a `RemotePath` with no control characters at all.
pub fn operation_path(value: &str) -> Result<RemotePath, FileOperationError> {
    if value.chars().any(char::is_control) {
        return Err(FileOperationError::InvalidPath);
    }
    RemotePath::parse(value).map_err(|_| FileOperationError::InvalidPath)
}

/// The folder an item sits in and its name; `/` has neither.
pub fn split_path(path: &RemotePath) -> Result<(RemotePath, RemoteName), FileOperationError> {
    let (parent, name) = path
        .as_str()
        .rsplit_once('/')
        .ok_or(FileOperationError::InvalidPath)?;
    let parent = if parent.is_empty() { "/" } else { parent };
    Ok((operation_path(parent)?, RemoteName::parse(name)?))
}

/// Refuses `/`, the top-level system folders and anything inside `/proc`, `/sys` and `/dev`.
pub fn deletion_allowed(path: &RemotePath) -> Result<(), FileOperationError> {
    let text = path.as_str();
    let top_level = text
        .strip_prefix('/')
        .is_some_and(|rest| !rest.contains('/') && PROTECTED_TOP_LEVEL.contains(&rest));
    let inside = PROTECTED_TREES
        .iter()
        .any(|tree| text.starts_with(&format!("{tree}/")));
    if text == "/" || top_level || inside {
        return Err(FileOperationError::Protected);
    }
    Ok(())
}

/// What a deletion would remove, counted on the server; the deletion runs only when a fresh count
/// is the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeletePreview {
    pub entries: u64,
    pub kib: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileOperationKind {
    Download,
    Upload,
    CreateFolder,
    Rename,
    Delete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileOperationOutcome {
    Succeeded,
    Failed,
    Cancelled,
}

/// One line of the local file-operation log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FileOperationRecord {
    pub at: Timestamp,
    pub profile_id: ProfileId,
    pub kind: FileOperationKind,
    pub paths: Vec<String>,
    pub outcome: FileOperationOutcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum FileOperationError {
    #[error("the name is not a single valid path segment")]
    InvalidName,
    #[error("the path is not a valid absolute path")]
    InvalidPath,
    #[error("this folder may not be deleted")]
    Protected,
    #[error("an item with this name already exists")]
    Conflict,
    #[error("the content changed after it was previewed")]
    Changed,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_single_safe_segments() {
        for good in ["app", ".env", "file name.txt", "отчёт.pdf"] {
            assert!(RemoteName::parse(good).is_ok(), "{good}");
        }
        for bad in ["", ".", "..", "a/b", "a\nb", "a\u{1b}b", &"x".repeat(256)] {
            assert_eq!(
                RemoteName::parse(bad),
                Err(FileOperationError::InvalidName),
                "{bad}"
            );
        }
    }

    #[test]
    fn system_folders_and_virtual_trees_are_never_deleted() -> Result<(), Box<dyn std::error::Error>>
    {
        for refused in [
            "/",
            "/etc",
            "/home",
            "/var",
            "/proc/1",
            "/sys/kernel",
            "/dev/sda",
        ] {
            assert_eq!(
                deletion_allowed(&RemotePath::parse(refused)?),
                Err(FileOperationError::Protected),
                "{refused}"
            );
        }
        for allowed in [
            "/srv/app",
            "/home/backup/old",
            "/var/log/app.log",
            "/etcetera",
            "/devops",
        ] {
            assert!(
                deletion_allowed(&RemotePath::parse(allowed)?).is_ok(),
                "{allowed}"
            );
        }
        Ok(())
    }

    #[test]
    fn a_path_splits_into_its_folder_and_name() -> Result<(), Box<dyn std::error::Error>> {
        let (parent, name) = split_path(&RemotePath::parse("/srv/app")?)?;
        assert_eq!((parent.as_str(), name.as_str()), ("/srv", "app"));
        let (parent, name) = split_path(&RemotePath::parse("/srv")?)?;
        assert_eq!((parent.as_str(), name.as_str()), ("/", "srv"));
        assert!(split_path(&RemotePath::parse("/")?).is_err());
        assert_eq!(
            operation_path("/srv/a\tb"),
            Err(FileOperationError::InvalidPath)
        );
        Ok(())
    }
}
