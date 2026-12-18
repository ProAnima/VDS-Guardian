//! Downloading and uploading files and folders (ADR 0024). Downloads reuse the archive stream of a
//! capture; uploads land in a temporary folder on the server and are moved in only when none of
//! their names exists yet. Both report bytes for progress and have no total time limit.

use crate::archive_capture::ARCHIVE_TOTAL_TIMEOUT;
use crate::capture::CaptureResult;
use crate::remote_files::{RemoteFileError, exit_outcome};
use crate::{
    PinnedHost, SshError, SshIdentity, SshUser, SystemOpenSsh, TransferProgress, shell_quote,
    stream,
};
use guardian_core::{CaptureWarnings, RemoteName, RemotePath};
use std::{io::Read, path::Path, process::Stdio, sync::Arc, sync::atomic::Ordering};

#[must_use]
pub fn download_command(folder: &RemotePath, names: &[RemoteName]) -> String {
    format!(
        "LC_ALL=C tar --create --file=- --zstd --numeric-owner --one-file-system --ignore-failed-read -C {} -- {}",
        shell_quote(folder.as_str()),
        quoted(names)
    )
}

/// Exit 3 when a name already exists (checked before and after receiving), 4 when the folder is
/// missing; the temporary folder is always removed.
#[must_use]
pub fn upload_command(folder: &RemotePath, names: &[RemoteName]) -> String {
    let names = quoted(names);
    format!(
        "cd -- {} || exit 4; for n in {names}; do if [ -e \"$n\" ] || [ -L \"$n\" ]; then exit 3; fi; done; \
         tmp=$(mktemp -d ./.guardian-upload.XXXXXX) || exit 1; \
         if ! tar --extract --file=- --zstd --no-same-owner --no-same-permissions -C \"$tmp\"; then rm -rf -- \"$tmp\"; exit 1; fi; \
         for n in {names}; do if [ -e \"$n\" ] || [ -L \"$n\" ]; then rm -rf -- \"$tmp\"; exit 3; fi; done; \
         for n in {names}; do mv -n -- \"$tmp/$n\" \"$n\" || {{ rm -rf -- \"$tmp\"; exit 1; }}; done; rm -rf -- \"$tmp\"",
        shell_quote(folder.as_str())
    )
}

fn quoted(names: &[RemoteName]) -> String {
    names
        .iter()
        .map(|name| shell_quote(name.as_str()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The items of one server folder a transfer moves.
#[derive(Debug, Clone, Copy)]
pub struct TransferItems<'a> {
    pub folder: &'a RemotePath,
    pub names: &'a [RemoteName],
}

impl SystemOpenSsh {
    pub fn download_to(
        &self,
        host: &PinnedHost,
        user: &SshUser,
        identity: &SshIdentity,
        items: TransferItems<'_>,
        destination: &Path,
        maximum_bytes: u64,
    ) -> Result<(CaptureResult, CaptureWarnings), SshError> {
        self.receive_archive_to(
            host,
            user,
            identity,
            download_command(items.folder, items.names),
            destination,
            maximum_bytes,
        )
    }

    /// Sends a tar.zst `source` of `expected_bytes` into `folder`.
    pub fn upload_from(
        &self,
        host: &PinnedHost,
        user: &SshUser,
        identity: &SshIdentity,
        items: TransferItems<'_>,
        source: impl Read + Send + 'static,
        expected_bytes: u64,
    ) -> Result<(), RemoteFileError> {
        let known_hosts = self.known_hosts_file(host)?;
        let mut ssh_command = self.new_command(identity)?;
        let mut child = ssh_command
            .args(self.arguments_for_command(
                host,
                user,
                identity,
                known_hosts.as_ref(),
                upload_command(items.folder, items.names).into(),
            ))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| SshError::LaunchFailed)?;
        let stdin = child.stdin.take().ok_or(SshError::LocalIo)?;
        let counted = Counted {
            inner: source,
            progress: self.progress.clone(),
        };
        let pump = stream::PushPump::start(Box::new(counted), stdin, expected_bytes);
        let waited = stream::wait_for_stream(
            child,
            ARCHIVE_TOTAL_TIMEOUT,
            self.idle_timeout,
            pump.activity(),
            pump.failed(),
            &self.cancellation,
        );
        let pumped = pump.finish();
        let status = waited.map_err(crate::capture::stream_wait_error)?;
        if let Some(progress) = &self.progress {
            progress.stream_done.store(true, Ordering::Relaxed);
        }
        // A conflict found before the stream was read ends the pipe early; the exit code says why.
        match exit_outcome(status.code()) {
            Ok(()) if pumped.is_err() => Err(RemoteFileError::Ssh(SshError::LocalIo)),
            outcome => outcome,
        }
    }
}

/// Adds every byte read to the transfer progress.
struct Counted<R> {
    inner: R,
    progress: Option<Arc<TransferProgress>>,
}

impl<R: Read> Read for Counted<R> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let read = self.inner.read(buffer)?;
        if let Some(progress) = &self.progress {
            progress.received.fetch_add(read as u64, Ordering::Relaxed);
        }
        Ok(read)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transfers_name_one_folder_and_quote_every_name() -> Result<(), Box<dyn std::error::Error>> {
        let folder = RemotePath::parse("/srv/app")?;
        let names = [RemoteName::parse("a b")?, RemoteName::parse("x';reboot;'")?];
        let download = download_command(&folder, &names);
        assert!(
            download.ends_with(r#"-C '/srv/app' -- 'a b' 'x'"'"';reboot;'"'"''"#),
            "{download}"
        );
        let upload = upload_command(&folder, &names);
        assert!(
            upload.starts_with("cd -- '/srv/app' || exit 4;"),
            "{upload}"
        );
        assert!(upload.contains("mv -n --"), "{upload}");
        assert!(!upload.contains("sudo") && !upload.contains("--overwrite"));
        Ok(())
    }
}
