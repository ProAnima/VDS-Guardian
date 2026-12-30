//! A saved password login that this installation cannot perform (ADR 0017) is refused before the
//! server is contacted, with its own code, so it never looks like an unreachable server.

use crate::{
    deploy_commands::DeployFailure, docker_commands::DockerCommandFailure,
    file_commands::FileFailure, job_commands::CaptureJobFailure, plan_commands::PlanFailure,
    profile_commands::ProfileCommandFailure, remote_browser_commands::BrowseDirectoryFailure,
    replacement_commands::ReplacementFailure, report_commands::ReportFailure,
};
use guardian_core::{AuthKind, ProfileId, ProfileStorePort, SecretStore, VdsProfile};
use guardian_os_keyring::OsCredentialStore;
use guardian_profile_store::ProfileStore;
use guardian_ssh::{SshError, SshIdentity, password_login_support};
use std::path::Path;

/// The interface shows its own words for each code; the English text is for logs.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct LoginProblem {
    code: &'static str,
    message: &'static str,
    remediation: &'static str,
}

impl From<SshError> for LoginProblem {
    fn from(error: SshError) -> Self {
        match error {
            SshError::AskpassNameUnsupported => Self {
                code: "password_helper_name_unsupported",
                message: "OpenSSH cannot start this program by its file name, so password logins do not work.",
                remediation: "Rename the program file using Latin letters only, for example vds-guardian.exe, and start it again; or use an SSH key.",
            },
            _ => Self {
                code: "password_login_unavailable",
                message: "Password logins are not available in this installation.",
                remediation: "Reinstall the application, or use an SSH key instead.",
            },
        }
    }
}

/// Refuses `profile` when it logs in with a password and this process cannot.
pub(crate) fn require_usable(profile: &VdsProfile) -> Result<(), LoginProblem> {
    require(profile, &OsCredentialStore, password_login_support())
}

/// The same for a saved profile; one that cannot be loaded is left for the caller to report.
pub(crate) fn require_usable_saved(root: &Path, id: &ProfileId) -> Result<(), LoginProblem> {
    match ProfileStore::at(root.join("profiles")).get(id) {
        Ok(Some(profile)) => require_usable(&profile),
        _ => Ok(()),
    }
}

fn require(
    profile: &VdsProfile,
    credentials: &dyn SecretStore,
    support: Result<(), SshError>,
) -> Result<(), LoginProblem> {
    match support {
        Err(error) if uses_password(profile, credentials) => Err(error.into()),
        _ => Ok(()),
    }
}

/// Profiles saved before the login kind was recorded are told apart by the credential itself.
fn uses_password(profile: &VdsProfile, credentials: &dyn SecretStore) -> bool {
    let kind = profile.auth_kind.or_else(|| {
        let secret = credentials.load(&profile.credential_id).ok()??;
        SshIdentity::auth_kind_of(secret.expose()).ok()
    });
    kind == Some(AuthKind::Password)
}

macro_rules! reports_login_problems {
    ($($failure:ty),+ $(,)?) => {
        $(impl From<LoginProblem> for $failure {
            fn from(problem: LoginProblem) -> Self {
                Self {
                    code: problem.code,
                    message: problem.message.into(),
                    remediation: problem.remediation.into(),
                }
            }
        })+
    };
}

reports_login_problems!(
    BrowseDirectoryFailure,
    CaptureJobFailure,
    DeployFailure,
    DockerCommandFailure,
    FileFailure,
    PlanFailure,
    ProfileCommandFailure,
    ReplacementFailure,
    ReportFailure,
);

#[cfg(test)]
mod tests;
