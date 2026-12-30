//! Narrow system-OpenSSH adapter for pinned, read-only archive capture.

mod adapters;
mod archive_capture;
mod askpass_program;
mod capture;
mod error;
mod host_key_scan;
mod local_ssh;
mod openssh;
mod probes;
mod process;
mod push;
mod remote_browser;
mod remote_commands;
mod remote_files;
mod secret_identity;
mod server_report;
mod stream;
mod tar_diagnostics;
mod target;
mod transfer;

pub use adapters::{
    PinnedEmbeddedDatabaseCaptureAdapter, PinnedSshCapabilityProbe, PinnedSshCaptureAdapter,
};
pub use capture::CaptureResult;
pub use error::SshError;
pub use guardian_core::CancellationHandle;
pub use host_key_scan::{ScannedHostKey, openssh_fingerprint, scan_host_key};
pub use local_ssh::{
    ConfigHost, LocalKey, MAX_CONFIG_BYTES, MAX_CONFIG_HOSTS, MAX_LOCAL_KEYS, MAX_PUBLIC_KEY_BYTES,
    discover_local_keys, parse_ssh_config, read_ssh_config,
};
pub use openssh::{SystemOpenSsh, TransferProgress};
pub use probes::RemoteCapabilities;
pub use push::{PushResult, ReplacementTarget, StagingTarget};
pub use remote_browser::SshRemoteBrowserAdapter;
pub use remote_files::{
    RemoteFileError, create_folder_command, delete_command, delete_preview_command, rename_command,
};
pub use secret_identity::{
    SshIdentity, init_password_helper, password_login_support,
    register_current_executable_as_password_helper, register_password_helper,
};
pub use server_report::{
    MAX_REPORT_OUTPUT_BYTES, REPORT_TIMEOUT, SshServerReportAdapter, parse_server_report,
    server_report_command,
};
pub use tar_diagnostics::parse_tar_diagnostics;
pub use target::{PinnedHost, RemoteCapturePlan, SshUser};
pub use transfer::{TransferItems, download_command, upload_command};

pub(crate) use error::map_wait_error;
pub(crate) use openssh::{known_hosts_option, usable_known_hosts_path};
pub(crate) use target::{shell_quote, valid_host};

#[cfg(test)]
mod tests;
