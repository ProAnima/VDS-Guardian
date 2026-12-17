//! Changing files on a server on request (ADR 0024): new folder, rename and dry-run-first delete.
//! Every command shape is fixed and every value is shell-quoted; exit codes carry the outcome.

use crate::{PinnedHost, SshError, SshIdentity, SshUser, SystemOpenSsh, process, shell_quote};
use guardian_core::{DeletePreview, RemoteName, RemotePath};
use std::{path::Path, process::Stdio};
use tempfile::tempdir;
use thiserror::Error;

/// Exit codes the fixed scripts use for outcomes the operator should hear about.
const EXIT_CONFLICT: i32 = 3;
const EXIT_MISSING: i32 = 4;
const EXIT_CHANGED: i32 = 5;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum RemoteFileError {
    #[error("an item with this name already exists")]
    Conflict,
    #[error("the item does not exist")]
    Missing,
    #[error("the content changed after it was previewed")]
    Changed,
    #[error("the server refused the operation")]
    Refused,
    #[error(transparent)]
    Ssh(#[from] SshError),
}

#[must_use]
pub fn create_folder_command(folder: &RemotePath, name: &RemoteName) -> String {
    format!(
        "cd -- {} || exit {EXIT_MISSING}; [ ! -e {name} ] && [ ! -L {name} ] || exit {EXIT_CONFLICT}; mkdir -- {name}",
        shell_quote(folder.as_str()),
        name = shell_quote(name.as_str())
    )
}

#[must_use]
pub fn rename_command(folder: &RemotePath, from: &RemoteName, to: &RemoteName) -> String {
    format!(
        "cd -- {} || exit {EXIT_MISSING}; [ -e {from} ] || [ -L {from} ] || exit {EXIT_MISSING}; if [ -e {to} ] || [ -L {to} ]; then exit {EXIT_CONFLICT}; fi; mv -n -- {from} {to} || exit 1; if [ -e {from} ] || [ -L {from} ]; then exit 1; fi",
        shell_quote(folder.as_str()),
        from = shell_quote(from.as_str()),
        to = shell_quote(to.as_str())
    )
}

/// Prints "<entries> <KiB>" for the tree at `path`, staying on its filesystem.
#[must_use]
pub fn delete_preview_command(path: &RemotePath) -> String {
    format!("p={}; {}", shell_quote(path.as_str()), COUNT_SCRIPT)
}

/// Deletes only when a fresh count equals the confirmed preview.
#[must_use]
pub fn delete_command(path: &RemotePath, confirmed: DeletePreview) -> String {
    format!(
        "p={}; expected='{} {}'; actual=$({COUNT_SCRIPT}) || exit $?; [ \"$actual\" = \"$expected\" ] || exit {EXIT_CHANGED}; rm -rf --one-file-system -- \"$p\"",
        shell_quote(path.as_str()),
        confirmed.entries,
        confirmed.kib
    )
}

const COUNT_SCRIPT: &str = "{ [ -e \"$p\" ] || [ -L \"$p\" ] || exit 4; n=$(find \"$p\" -xdev 2>/dev/null | wc -l) && k=$(du -skx -- \"$p\" 2>/dev/null | cut -f1) && printf '%s %s\\n' \"$n\" \"$k\"; }";

impl SystemOpenSsh {
    pub fn create_folder(
        &self,
        host: &PinnedHost,
        user: &SshUser,
        identity: &SshIdentity,
        folder: &RemotePath,
        name: &RemoteName,
    ) -> Result<(), RemoteFileError> {
        exit_outcome(self.exit_code(host, user, identity, create_folder_command(folder, name))?)
    }

    pub fn rename(
        &self,
        host: &PinnedHost,
        user: &SshUser,
        identity: &SshIdentity,
        folder: &RemotePath,
        from: &RemoteName,
        to: &RemoteName,
    ) -> Result<(), RemoteFileError> {
        exit_outcome(self.exit_code(host, user, identity, rename_command(folder, from, to))?)
    }

    pub fn delete_preview(
        &self,
        host: &PinnedHost,
        user: &SshUser,
        identity: &SshIdentity,
        path: &RemotePath,
    ) -> Result<DeletePreview, RemoteFileError> {
        let directory = tempdir().map_err(|_| SshError::LocalIo)?;
        let output = directory.path().join("count.txt");
        self.run_to(
            host,
            user,
            identity,
            delete_preview_command(path).into(),
            &output,
            Some(4 * 1024),
        )
        .map_err(|_| RemoteFileError::Missing)?;
        parse_count(&output).ok_or(RemoteFileError::Refused)
    }

    pub fn delete(
        &self,
        host: &PinnedHost,
        user: &SshUser,
        identity: &SshIdentity,
        path: &RemotePath,
        confirmed: DeletePreview,
    ) -> Result<(), RemoteFileError> {
        exit_outcome(self.exit_code(host, user, identity, delete_command(path, confirmed))?)
    }

    /// Runs one fixed command and returns its exit code; output is discarded.
    fn exit_code(
        &self,
        host: &PinnedHost,
        user: &SshUser,
        identity: &SshIdentity,
        command: String,
    ) -> Result<Option<i32>, SshError> {
        let known_hosts = self.known_hosts_file(host)?;
        let mut ssh_command = self.new_command(identity)?;
        let child = ssh_command
            .args(self.arguments_for_command(
                host,
                user,
                identity,
                known_hosts.as_ref(),
                command.into(),
            ))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| SshError::LaunchFailed)?;
        let status = process::wait_for_exit(child, self.total_timeout, &self.cancellation)
            .map_err(crate::map_wait_error)?;
        Ok(status.code())
    }
}

pub(crate) fn exit_outcome(code: Option<i32>) -> Result<(), RemoteFileError> {
    match code {
        Some(0) => Ok(()),
        Some(EXIT_CONFLICT) => Err(RemoteFileError::Conflict),
        Some(EXIT_MISSING) => Err(RemoteFileError::Missing),
        Some(EXIT_CHANGED) => Err(RemoteFileError::Changed),
        Some(255) => Err(RemoteFileError::Ssh(SshError::CaptureFailed)),
        _ => Err(RemoteFileError::Refused),
    }
}

fn parse_count(path: &Path) -> Option<DeletePreview> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut fields = text.split_whitespace();
    let entries = fields.next()?.parse().ok()?;
    let kib = fields.next()?.parse().ok()?;
    Some(DeletePreview { entries, kib })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hostile_names_stay_single_quoted_arguments() -> Result<(), Box<dyn std::error::Error>> {
        let folder = RemotePath::parse("/srv/it's here")?;
        let name = RemoteName::parse("$(rm -rf ~); `id`")?;
        let command = create_folder_command(&folder, &name);
        assert!(
            command.contains(r#"cd -- '/srv/it'"'"'s here'"#),
            "{command}"
        );
        assert!(
            command.contains("mkdir -- '$(rm -rf ~); `id`'"),
            "{command}"
        );
        Ok(())
    }

    #[test]
    fn delete_runs_only_when_the_fresh_count_matches_the_preview()
    -> Result<(), Box<dyn std::error::Error>> {
        let command = delete_command(
            &RemotePath::parse("/srv/old")?,
            DeletePreview {
                entries: 12,
                kib: 340,
            },
        );
        assert!(
            command.starts_with("p='/srv/old'; expected='12 340';"),
            "{command}"
        );
        assert!(
            command.contains("|| exit 5; rm -rf --one-file-system -- \"$p\""),
            "{command}"
        );
        assert!(!command.contains("sudo"));
        Ok(())
    }

    #[test]
    fn exit_codes_become_typed_outcomes() {
        assert_eq!(exit_outcome(Some(0)), Ok(()));
        assert_eq!(exit_outcome(Some(3)), Err(RemoteFileError::Conflict));
        assert_eq!(exit_outcome(Some(5)), Err(RemoteFileError::Changed));
        assert_eq!(exit_outcome(Some(1)), Err(RemoteFileError::Refused));
        assert_eq!(exit_outcome(None), Err(RemoteFileError::Refused));
    }
}
