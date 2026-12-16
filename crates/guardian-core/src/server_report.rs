//! A server's health on request (ADR 0020): system, load, memory, disks, Docker containers and
//! failed services, as one bounded report that is returned and never stored.

use crate::{
    DockerContainerState, DockerHealth, ProfileId, ProfileStorePort, ProfileStorePortError,
    Timestamp, VdsProfile,
};
use serde::Serialize;
use thiserror::Error;

pub const MAX_REPORT_DISKS: usize = 64;
pub const MAX_REPORT_CONTAINERS: usize = 500;
pub const MAX_REPORT_FAILED_UNITS: usize = 200;
/// The longest text a report keeps: an OS name, a mount point, a container or unit name.
pub const MAX_REPORT_TEXT: usize = 255;

pub trait ServerReportPort: Send + Sync {
    fn collect(&self, profile: &VdsProfile) -> Result<ServerFacts, ServerReportPortError>;
}

pub struct CollectServerReportUseCase<'a> {
    pub profiles: &'a dyn ProfileStorePort,
    pub reporter: &'a dyn ServerReportPort,
}

impl CollectServerReportUseCase<'_> {
    pub fn execute(
        &self,
        profile_id: &ProfileId,
        checked_at: Timestamp,
    ) -> Result<ServerReport, CollectServerReportError> {
        let profile = self
            .profiles
            .get(profile_id)
            .map_err(CollectServerReportError::ProfileStore)?
            .ok_or(CollectServerReportError::ProfileNotFound)?;
        let facts = self
            .reporter
            .collect(&profile)
            .map_err(CollectServerReportError::Reporter)?;
        facts
            .validate()
            .map_err(|_| CollectServerReportError::InvalidReport)?;
        Ok(ServerReport {
            profile_id: profile.profile_id,
            checked_at,
            facts,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerReport {
    pub profile_id: ProfileId,
    pub checked_at: Timestamp,
    #[serde(flatten)]
    pub facts: ServerFacts,
}

/// What the server said about itself. Every field is optional because distributions differ.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerFacts {
    pub os: Option<String>,
    pub kernel: Option<String>,
    pub uptime_seconds: Option<u64>,
    pub cpus: Option<u32>,
    pub load: Option<LoadAverage>,
    pub memory: Option<MemoryUsage>,
    pub disks: Vec<DiskUsage>,
    pub docker: DockerReport,
    pub failed_units: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadAverage {
    pub one: f64,
    pub five: f64,
    pub fifteen: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryUsage {
    pub total_kib: u64,
    pub available_kib: u64,
    pub swap_total_kib: u64,
    pub swap_free_kib: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskUsage {
    pub mount_point: String,
    pub total_kib: u64,
    pub used_kib: u64,
    pub available_kib: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum DockerReport {
    /// No `docker` command on the server.
    #[default]
    Absent,
    /// `docker` exists but the account could not list containers.
    Unavailable,
    Listed {
        containers: Vec<ContainerReport>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContainerReport {
    pub name: String,
    pub state: DockerContainerState,
    pub health: DockerHealth,
    /// Docker's own status text, such as `Up 3 days (healthy)`.
    pub status: String,
}

impl ServerFacts {
    pub fn validate(&self) -> Result<(), ServerReportError> {
        let containers = match &self.docker {
            DockerReport::Listed { containers } => containers.as_slice(),
            DockerReport::Absent | DockerReport::Unavailable => &[],
        };
        if self.disks.len() > MAX_REPORT_DISKS
            || containers.len() > MAX_REPORT_CONTAINERS
            || self.failed_units.len() > MAX_REPORT_FAILED_UNITS
        {
            return Err(ServerReportError::TooLarge);
        }
        let texts = self
            .os
            .iter()
            .chain(self.kernel.iter())
            .chain(self.disks.iter().map(|disk| &disk.mount_point))
            .chain(
                containers
                    .iter()
                    .flat_map(|item| [&item.name, &item.status]),
            )
            .chain(self.failed_units.iter());
        texts
            .into_iter()
            .all(|text| is_report_text(text))
            .then_some(())
            .ok_or(ServerReportError::InvalidText)
    }
}

/// Non-empty, at most [`MAX_REPORT_TEXT`] characters, no control characters.
#[must_use]
pub fn is_report_text(value: &str) -> bool {
    !value.is_empty()
        && value.chars().count() <= MAX_REPORT_TEXT
        && !value.chars().any(char::is_control)
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum ServerReportError {
    #[error("server report exceeds its bounds")]
    TooLarge,
    #[error("server report contains invalid text")]
    InvalidText,
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum ServerReportPortError {
    #[error("server report output was rejected")]
    Rejected,
    #[error("server could not be reached")]
    Unavailable,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CollectServerReportError {
    #[error("server profile was not found")]
    ProfileNotFound,
    #[error(transparent)]
    ProfileStore(ProfileStorePortError),
    #[error(transparent)]
    Reporter(ServerReportPortError),
    #[error("server report is invalid")]
    InvalidReport,
}
