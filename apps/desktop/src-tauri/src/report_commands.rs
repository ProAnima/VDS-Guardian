//! The on-demand server report (ADR 0020): one read-only SSH call, returned and never stored.

use crate::password_login;
use guardian_core::{
    CollectServerReportError, CollectServerReportUseCase, ProfileId, ServerReport,
    ServerReportPortError, Timestamp,
};
use guardian_os_keyring::OsCredentialStore;
use guardian_profile_store::ProfileStore;
use guardian_ssh::{SshServerReportAdapter, SystemOpenSsh};
use serde::Serialize;
use std::path::PathBuf;
use tauri::Manager;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportFailure {
    pub code: &'static str,
    pub message: &'static str,
    pub remediation: &'static str,
}

pub async fn server_report(
    app: tauri::AppHandle,
    profile_id: String,
) -> Result<ServerReport, ReportFailure> {
    let root = app
        .path()
        .app_config_dir()
        .map_err(|_| ReportFailure::storage())?;
    tauri::async_runtime::spawn_blocking(move || report_blocking(root, profile_id))
        .await
        .map_err(|_| ReportFailure::storage())?
}

fn report_blocking(root: PathBuf, profile_id: String) -> Result<ServerReport, ReportFailure> {
    let id = ProfileId::parse(profile_id).map_err(|_| ReportFailure::not_found())?;
    password_login::require_usable_saved(&root, &id)?;
    let now = Timestamp::now().map_err(|_| ReportFailure::storage())?;
    let ssh = SystemOpenSsh::default();
    CollectServerReportUseCase {
        profiles: &ProfileStore::at(root.join("profiles")),
        reporter: &SshServerReportAdapter {
            ssh: &ssh,
            credentials: &OsCredentialStore,
        },
    }
    .execute(&id, now)
    .map_err(ReportFailure::from)
}

impl From<CollectServerReportError> for ReportFailure {
    fn from(error: CollectServerReportError) -> Self {
        match error {
            CollectServerReportError::ProfileNotFound => Self::not_found(),
            CollectServerReportError::ProfileStore(_) => Self::storage(),
            CollectServerReportError::Reporter(ServerReportPortError::Unavailable) => Self {
                code: "server_unreachable",
                message: "The server did not answer.",
                remediation: "Check that the server is online and its login still works.",
            },
            CollectServerReportError::Reporter(ServerReportPortError::Rejected)
            | CollectServerReportError::InvalidReport => Self {
                code: "server_report_rejected",
                message: "The server's answer could not be read safely.",
                remediation: "Try again; if it persists, export redacted diagnostics.",
            },
        }
    }
}

impl ReportFailure {
    fn not_found() -> Self {
        Self {
            code: "report_profile_not_found",
            message: "The server profile was not found.",
            remediation: "Refresh the server list and select an enrolled server.",
        }
    }
    fn storage() -> Self {
        Self {
            code: "local_storage_unavailable",
            message: "Local application storage is unavailable.",
            remediation: "Check local storage and try again.",
        }
    }
}
