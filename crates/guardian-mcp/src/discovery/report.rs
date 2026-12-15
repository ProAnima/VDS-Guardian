//! The on-demand server report (ADR 0020), the same use case and contract as the desktop.

use super::DiscoveryFailure;
use crate::{config::ServerConfig, secret_store::resolve_store};
use guardian_core::{
    CollectServerReportError, CollectServerReportUseCase, ProfileId, ServerReport,
    ServerReportPortError, Timestamp,
};
use guardian_profile_store::ProfileStore;
use guardian_ssh::{SshServerReportAdapter, SystemOpenSsh};

pub(crate) fn server_report(
    config: &ServerConfig,
    profile_id: &str,
) -> Result<ServerReport, DiscoveryFailure> {
    let profile_id = ProfileId::parse(profile_id).map_err(|_| DiscoveryFailure::not_found())?;
    let secrets = resolve_store(config.vault_dir.as_deref())
        .map_err(|_| DiscoveryFailure::server_unreachable())?;
    let now = Timestamp::now().map_err(|_| DiscoveryFailure::storage())?;
    let ssh = SystemOpenSsh::default();
    CollectServerReportUseCase {
        profiles: &ProfileStore::at(&config.profiles_dir),
        reporter: &SshServerReportAdapter {
            ssh: &ssh,
            credentials: &secrets,
        },
    }
    .execute(&profile_id, now)
    .map_err(|error| match error {
        CollectServerReportError::ProfileNotFound => DiscoveryFailure::not_found(),
        CollectServerReportError::ProfileStore(_) => DiscoveryFailure::storage(),
        CollectServerReportError::Reporter(ServerReportPortError::Unavailable) => {
            DiscoveryFailure::server_unreachable()
        }
        CollectServerReportError::Reporter(ServerReportPortError::Rejected)
        | CollectServerReportError::InvalidReport => DiscoveryFailure::report_rejected(),
    })
}
