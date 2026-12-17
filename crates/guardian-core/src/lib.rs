//! Platform-independent domain contracts and use cases for VDS Guardian.

mod archive;
mod audit;
mod cancellation;
mod capture;
mod capture_selection;
mod capture_warning;
mod catalog;
mod clock;
mod database;
mod database_connection;
mod deploy;
mod docker;
mod embedded_database;
mod enroll_profile;
mod file_ops;
mod fleet;
mod history;
mod host_trust;
mod identifiers;
mod job_registry;
mod manifest;
mod plan;
mod preflight;
mod profile;
mod profile_port;
mod remote_browser;
mod replace;
mod restore;
mod retention;
mod run_history;
mod secret;
mod server_report;
mod signature;
mod source_layout;
mod state;
mod status;
mod storage;

pub use archive::{ArchiveInspectionPort, ArchiveInspectionPortError};
pub use audit::{AuditPort, CaptureAuditCode};
pub use cancellation::CancellationHandle;
pub use capture::{
    CapturePortError, CaptureRequestError, CaptureUseCaseError, CapturedPayload,
    FilesystemBackupRequest, FilesystemBackupUseCase, FilesystemCapturePort,
    FilesystemCaptureRequest, FilesystemCaptureUseCase,
};
pub use capture_selection::{
    BackupSelection, BackupSelectionItem, CaptureSelectionError, CaptureSelectionPreview,
    CaptureSelectionWarning, preview_capture_selection,
};
pub use capture_warning::{
    CaptureWarning, CaptureWarningKind, CaptureWarnings, MAX_CAPTURE_WARNINGS,
};
pub use catalog::{BackupCatalog, BackupCatalogEntry, MAX_DAMAGED_ENTRIES};
pub use database::{
    DatabaseCapability, DatabaseCapabilityProbeError, DatabaseCapabilityProbePort, DatabaseEngine,
    DatabasePreflightError, DatabasePreflightUseCase, DatabaseVersion,
};
pub use database_connection::{
    DatabaseAuthentication, DatabaseConnection, DatabaseConnectionError,
    DatabaseServerVersionProbeError, DatabaseServerVersionProbePort, VerifyDatabaseConnectionError,
    VerifyDatabaseConnectionUseCase,
};
pub use deploy::{DeploymentPlan, DeploymentPlanError};
pub use docker::{
    DiscoverDockerInventoryError, DiscoverDockerInventoryUseCase, DockerContainer,
    DockerContainerState, DockerHealth, DockerInventory, DockerInventoryError, DockerInventoryPort,
    DockerInventoryPortError, DockerMount, DockerMountKind, DockerNetwork,
};
pub use embedded_database::{
    EmbeddedDatabaseBackupRequest, EmbeddedDatabaseBackupUseCase, EmbeddedDatabaseCapturePort,
    EmbeddedDatabaseCaptureRequest, EmbeddedDatabaseCaptureUseCase,
};
pub use enroll_profile::{
    EnrollProfileError, EnrollProfileUseCase, EnrollVerifiedProfileError,
    EnrollVerifiedProfileUseCase,
};
pub use file_ops::{
    DeletePreview, FileOperationError, FileOperationKind, FileOperationOutcome,
    FileOperationRecord, RemoteName, deletion_allowed, operation_path, split_path,
};
pub use fleet::{
    BackupOutcome, FleetBackupStatus, LastBackup, RECENT_OUTCOMES, RepositoryCatalogState,
    RepositoryHistory, ServerBackupStatus, summarize_server_backups,
};
pub use history::{RunFailureCode, RunKind, RunRecord, RunState};
pub use host_trust::{
    HostKeyDiscoveryError, HostKeyDiscoveryPort, HostTrustError, TrustHostKeyUseCase,
};
pub use identifiers::{
    ArchivePath, BackupId, CredentialId, DatabaseId, IdentifierError, PayloadPath, PlanId,
    ProfileId, RemotePath, RemoteTargetPath, RepositoryId, RunId, Timestamp,
};
pub use job_registry::{JobRegistration, JobRegistry};
pub use manifest::{
    ConsistencyLevel, Manifest, ManifestError, PayloadEncryption, PayloadEntry, PlanReference,
    Producer, SignatureMetadata, SourceIdentity, VerificationState,
};
pub use plan::{CapturePlanError, FilesystemCapturePlan, selection_plan_id};
pub use preflight::{
    PreflightSshCaptureError, PreflightSshCaptureUseCase, SshCapabilityProbeError,
    SshCapabilityProbePort, SshCaptureCapabilities,
};
pub use profile::{AuthKind, HostPin, ProfileError, SshEndpoint, VdsProfile, host_key_fingerprint};
pub use profile_port::{ProfileStorePort, ProfileStorePortError};
pub use remote_browser::{
    BrowseRemoteDirectoryError, BrowseRemoteDirectoryUseCase, MAX_REMOTE_PAGE_ENTRIES,
    RemoteBrowseEntry, RemoteBrowseError, RemoteBrowsePage, RemoteBrowseRequest, RemoteBrowserPort,
    RemoteBrowserPortError, RemoteEntryKind, RemoteEntryUnavailableReason,
};
pub use replace::{SourceReplacementImpact, SourceReplacementPlan, SourceReplacementPlanError};
pub use restore::{RestoreImpactPreview, RestoreMode, RestorePlan, RestorePlanError};
pub use retention::{
    RetentionOutcome, RetentionPlan, RetentionPlanError, RetentionPolicy, RetentionPolicyError,
    RetentionSnapshotEntry, build_retention_plan,
};
pub use run_history::{CaptureRun, MAX_HISTORY_RUNS, capture_history};
pub use secret::{SecretStore, SecretStoreError, SecretValue};
pub use server_report::{
    CollectServerReportError, CollectServerReportUseCase, ContainerReport, DiskUsage, DockerReport,
    LoadAverage, MAX_REPORT_CONTAINERS, MAX_REPORT_DISKS, MAX_REPORT_FAILED_UNITS, MAX_REPORT_TEXT,
    MemoryUsage, ServerFacts, ServerReport, ServerReportError, ServerReportPort,
    ServerReportPortError, is_report_text,
};
pub use signature::{ManifestSigner, ManifestVerifier, SignatureEnvelope, SigningError};
pub use source_layout::{
    DockerMountSnapshot, DockerWorkloadSnapshot, SourceLayout, SourceLayoutError,
};
pub use state::BackupState;
pub use status::FoundationStatus;
pub use storage::{BackupStoragePort, SealedBackup, StoragePortError};
