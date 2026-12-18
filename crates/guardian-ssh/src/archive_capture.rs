//! The archive stream of a capture (ADR 0023): no total time limit (the idle timeout and the
//! operator's Cancel still apply), received bytes counted for progress, remote `tar` diagnostics
//! kept and parsed, and exit 1 ("files changed while read") accepted as a complete archive.

use crate::capture::{CaptureResult, create_hardened_destination, fail_capture, stream_wait_error};
use crate::tar_diagnostics::parse_tar_diagnostics;
use crate::{PinnedHost, RemoteCapturePlan, SshError, SshIdentity, SshUser, SystemOpenSsh, stream};
use guardian_core::CaptureWarnings;
use std::{fs, io::Read, path::Path, process::Stdio, thread, time::Duration};

/// Far longer than any capture; only a guard against a clock that never moves on.
pub(crate) const ARCHIVE_TOTAL_TIMEOUT: Duration = Duration::from_secs(30 * 24 * 60 * 60);
const MAX_DIAGNOSTIC_BYTES: usize = 64 * 1024;

impl SystemOpenSsh {
    pub fn capture_archive_to(
        &self,
        host: &PinnedHost,
        user: &SshUser,
        identity: &SshIdentity,
        plan: &RemoteCapturePlan,
        destination: &Path,
        maximum_output_bytes: u64,
    ) -> Result<(CaptureResult, CaptureWarnings), SshError> {
        self.receive_archive_to(
            host,
            user,
            identity,
            plan.remote_command(),
            destination,
            maximum_output_bytes,
        )
    }

    /// Streams the tar.zst a fixed remote command prints into `destination`, with its `tar`
    /// diagnostics as warnings. Used by captures and by file downloads (ADR 0024).
    pub(crate) fn receive_archive_to(
        &self,
        host: &PinnedHost,
        user: &SshUser,
        identity: &SshIdentity,
        command: String,
        destination: &Path,
        maximum_output_bytes: u64,
    ) -> Result<(CaptureResult, CaptureWarnings), SshError> {
        let known_hosts = self.known_hosts_file(host)?;
        let arguments =
            self.arguments_for_command(host, user, identity, known_hosts.as_ref(), command.into());
        let stderr =
            match self.stream_archive(identity, arguments, destination, maximum_output_bytes) {
                Ok(stderr) => stderr,
                Err(error) => {
                    return fail_capture(destination, error)
                        .map(|result| (result, CaptureWarnings::default()));
                }
            };
        let bytes_written = fs::metadata(destination)
            .map_err(|_| SshError::LocalIo)?
            .len();
        Ok((
            CaptureResult { bytes_written },
            parse_tar_diagnostics(&stderr),
        ))
    }

    fn stream_archive(
        &self,
        identity: &SshIdentity,
        arguments: Vec<std::ffi::OsString>,
        destination: &Path,
        maximum_output_bytes: u64,
    ) -> Result<String, SshError> {
        let output = create_hardened_destination(destination)?;
        // Holds the password broker (if any) until the child has finished.
        let mut ssh_command = self.new_command(identity)?;
        let mut child = ssh_command
            .args(arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|_| SshError::LaunchFailed)?;
        let stdout = child.stdout.take().ok_or(SshError::LocalIo)?;
        let stderr = child.stderr.take().ok_or(SshError::LocalIo)?;
        let diagnostics = thread::spawn(move || read_bounded(stderr));
        let pump = stream::CapturePump::start_counted(
            stdout,
            output,
            maximum_output_bytes,
            self.progress.clone(),
        );
        let waited = stream::wait_for_stream(
            child,
            ARCHIVE_TOTAL_TIMEOUT,
            self.idle_timeout,
            pump.activity(),
            pump.failed(),
            &self.cancellation,
        );
        let finished = pump.finish();
        let text = diagnostics.join().unwrap_or_default();
        let status = waited.map_err(stream_wait_error)?;
        finished.map_err(|_| SshError::LocalIo)?;
        // 0: clean; 1: some files changed while read. Anything else (2 = fatal, 255 = ssh) fails.
        matches!(status.code(), Some(0 | 1))
            .then_some(text)
            .ok_or(SshError::CaptureFailed)
    }
}

/// Keeps the first [`MAX_DIAGNOSTIC_BYTES`] and drains the rest, so a chatty `tar` never blocks.
fn read_bounded(mut stderr: impl Read) -> String {
    let mut kept = Vec::new();
    let mut buffer = [0_u8; 8 * 1024];
    while let Ok(read) = stderr.read(&mut buffer) {
        if read == 0 {
            break;
        }
        let room = MAX_DIAGNOSTIC_BYTES.saturating_sub(kept.len());
        kept.extend_from_slice(&buffer[..read.min(room)]);
    }
    String::from_utf8_lossy(&kept).into_owned()
}
