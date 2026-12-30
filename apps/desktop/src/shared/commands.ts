import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";

export type AuthKind = "ssh_key" | "ssh_agent" | "password";

export interface SshProfileSummary {
  profileId: string;
  label: string;
  host: string;
  port: number;
  user: string;
  /** Absent for a profile saved before the login method was recorded. */
  authKind?: AuthKind;
}

export interface SshProfileFailure {
  code: string;
  message: string;
  remediation: string;
}

export interface RepositoryRequest {
  label: string;
  path: string;
}

export interface RepositorySummary {
  repositoryId: string;
  label: string;
  path: string;
  recoveryReady: boolean;
}

export interface UpdateRepositoryPathRequest {
  repositoryId: string;
  path: string;
}

export interface RepositoryFailure {
  code: string;
  message: string;
  remediation: string;
}
export interface ExportRecoveryBundleRequest {
  repositoryId: string;
  passphrase: string;
  passphraseConfirmation: string;
  outputPath: string;
  confirmation: string;
}
export interface ImportRecoveryBundleRequest {
  repositoryId: string;
  repositoryPath: string;
  inputPath: string;
  passphrase: string;
  confirmation: string;
}
export type BackupSelectionItem =
  | { kind: "remote_path"; absolutePath: string }
  | { kind: "docker_mount"; containerId: string; mountDestination: string; capturablePath: string }
  | { kind: "docker_group"; groupId: string; capturablePaths: string[] };
export interface BackupSelection { profileId: string; repositoryId: string; items: BackupSelectionItem[]; sqlitePath?: string; }
export type CaptureSelectionWarning =
  | { kind: "covered_path"; path: string; coveredBy: string }
  | { kind: "live_docker_data"; containerId: string; containerName: string }
  | { kind: "sqlite_also_in_filesystem"; sqlitePath: string; coveredBy: string };
export interface CaptureSelectionPreview { profileId: string; repositoryId: string; normalizedRoots: string[]; logicalItems: BackupSelectionItem[]; warnings: CaptureSelectionWarning[]; sqlitePath?: string; confirmation: string; }
export interface CaptureSelectionExecutionRequest { selection: BackupSelection; confirmation: string; runId: string; }
export interface CaptureFailure { code: string; message: string; remediation: string; }

/** Signature-checked; payloads are re-verified when a backup is restored or deployed. */
export interface BackupSummary { backupId: string; sealedAt: string; sourceProfileId: string; storedBytes: number; }
export type RunState = "started" | "attempted" | "sealed" | "completed" | "rolled_back" | "cancelled" | "failed" | "interrupted";
export interface BackupOutcome { at: string; state: RunState; code?: string; backupId?: string; }
export interface ServerBackupStatus {
  profileId: string; backupCount: number; storedBytes: number;
  lastBackup?: { backupId: string; repositoryId: string; sealedAt: string; storedBytes: number };
  lastOutcome?: BackupOutcome; recent: BackupOutcome[];
}
export interface RepositoryCatalogState { repositoryId: string; available: boolean; backupCount: number; damaged?: string[]; }
export interface FleetBackupStatus { checkedAt: string; servers: ServerBackupStatus[]; repositories: RepositoryCatalogState[]; }
export interface BackupArchiveEntry { path: string; kind: "directory" | "regular_file"; size: number; }
export interface BackupDockerMount { sourcePath: string; destination: string; readOnly: boolean; }
export interface BackupDockerWorkload {
  containerId: string; containerName: string; image: string; imageDigest?: string;
  composeProject?: string; state: "created" | "running" | "paused" | "restarting" | "exited" | "dead";
  mounts: BackupDockerMount[];
}
export interface BackupRestoreDescription {
  backupId: string; sourceProfileId: string; roots: string[]; dockerWorkloads: BackupDockerWorkload[];
  entries: BackupArchiveEntry[]; totalEntries: number; nextOffset?: number; replacementAvailable: boolean;
}

export interface DeployRequest { repositoryId: string; backupId: string; targetProfileId: string; targetPath: string; confirmation?: string; runId?: string; }
export interface DeploymentPreview { backupId: string; targetProfileId: string; targetProfileLabel: string; targetPath: string; confirmation: string; filesystemPayload: string; databasePayload?: string; }
export interface DeployFailure { code: string; message: string; remediation: string; }
export interface ReplacementRequest { repositoryId: string; backupId: string; targetProfileId: string; confirmation?: string; runId?: string; }
export interface ReplacementResult {
  backupId: string; targetProfileId: string; root: string; containers: string[]; replaces: string[];
  conflicts: string[]; safetyBackupRequired: boolean; serviceStopRequired: boolean; confirmation: string;
  safetyBackupId?: string; rollbackPath: string;
}

export interface DockerMountSummary { kind: "bind" | "volume" | "tmpfs"; destination: string; capturablePath?: string; }
export interface DockerContainerSummary { id: string; name: string; composeProject?: string; state: "created" | "running" | "paused" | "restarting" | "exited" | "dead"; mounts: DockerMountSummary[]; }
export type * from "./command-types";
import type { AboutLink, FoundationStatus, SigningIdentityEnrollment, SigningIdentityStatus, AppSettingsView, AssistantsView, CaptureJobSummary, CaptureProgress, CaptureRun, CaptureWarnings, DeletePreview, FeedbackRequest, LocalSshKey, ScannedHostKey, ServerReport, SshConfigHost, SshEnrollment, TransferRequest, TransferSummary, UpdateChannel, UpdateInfo } from "./command-types";
export interface DockerCommandFailure { code: string; message: string; remediation: string; }
export type RemoteEntryKind = "directory" | "regular_file" | "symlink" | "other";
export interface RemoteBrowseEntry { name: string; absolutePath: string; kind: RemoteEntryKind; size?: number; modifiedAt?: string; selectable: boolean; unavailableReason?: "symlink" | "special_file"; }
export interface RemoteBrowsePage { directory: string; entries: RemoteBrowseEntry[]; nextCursor?: string; truncated: boolean; }

export const previewStatus: FoundationStatus = {
  product: "VDS Guardian",
  version: "0.1.0",
  iteration: "Release 0.1 validation — operator path in progress",
  liveOperationsEnabled: true,
};

export async function getFoundationStatus(): Promise<FoundationStatus> {
  if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) {
    return previewStatus;
  }

  return invoke<FoundationStatus>("get_foundation_status");
}

export async function getSigningIdentityStatus(): Promise<SigningIdentityStatus> {
  if (!hasTauriRuntime()) {
    return { state: "not_enrolled", identity: null };
  }

  return invoke<SigningIdentityStatus>("get_signing_identity_status");
}

export async function enrollSigningIdentity(): Promise<SigningIdentityEnrollment> {
  if (!hasTauriRuntime()) {
    throw new Error("Signing enrollment requires the VDS Guardian desktop runtime.");
  }

  return invoke<SigningIdentityEnrollment>("enroll_signing_identity");
}

export async function scanHostKey(host: string, port: number): Promise<ScannedHostKey> {
  requireTauriRuntime();
  return invoke<ScannedHostKey>("scan_host_key", { request: { host, port } });
}

export async function enrollSshProfile(request: SshEnrollment): Promise<SshProfileSummary> {
  requireTauriRuntime();
  return invoke<SshProfileSummary>("enroll_ssh_profile", { request });
}

export async function listSshProfiles(): Promise<SshProfileSummary[]> {
  if (!hasTauriRuntime()) return [];
  return invoke<SshProfileSummary[]>("list_ssh_profiles");
}

export async function deleteSshProfile(profileId: string): Promise<void> {
  requireTauriRuntime();
  return invoke<void>("delete_ssh_profile", { request: { profileId, confirmed: true } });
}

export async function registerRepository(request: RepositoryRequest): Promise<RepositorySummary> {
  requireTauriRuntime();
  return invoke<RepositorySummary>("register_repository", { request });
}

export async function listRepositories(): Promise<RepositorySummary[]> {
  if (!hasTauriRuntime()) return [];
  return invoke<RepositorySummary[]>("list_repositories");
}
export async function updateRepositoryPath(request: UpdateRepositoryPathRequest): Promise<RepositorySummary> {
  requireTauriRuntime();
  return invoke<RepositorySummary>("update_repository_path", { request });
}
export async function deleteRepository(repositoryId: string): Promise<void> {
  requireTauriRuntime();
  return invoke<void>("delete_repository", { request: { repositoryId, confirmed: true } });
}
export async function initializeRepositoryRecovery(repositoryId: string): Promise<void> {
  requireTauriRuntime();
  return invoke<void>("initialize_repository_recovery", { repositoryId });
}
export async function exportRecoveryBundle(request: ExportRecoveryBundleRequest): Promise<void> {
  requireTauriRuntime();
  return invoke<void>("export_recovery_bundle", { request });
}
export async function importRecoveryBundle(request: ImportRecoveryBundleRequest): Promise<RepositorySummary> {
  requireTauriRuntime();
  return invoke<RepositorySummary>("import_recovery_bundle", { request });
}
export async function previewCaptureSelection(request: BackupSelection): Promise<CaptureSelectionPreview> { requireTauriRuntime(); return invoke<CaptureSelectionPreview>("preview_capture_selection", { request }); }
export async function runCaptureSelection(request: CaptureSelectionExecutionRequest): Promise<CaptureJobSummary> { requireTauriRuntime(); return invoke<CaptureJobSummary>("run_capture_selection", { request }); }
export async function runHistory(profileId: string): Promise<CaptureRun[]> { if (!hasTauriRuntime()) return []; return invoke<CaptureRun[]>("run_history", { profileId }); }
export async function captureWarnings(repositoryId: string, backupId: string): Promise<CaptureWarnings> { requireTauriRuntime(); return invoke<CaptureWarnings>("capture_warnings", { repositoryId, backupId }); }
/** Progress of running captures (ADR 0023); returns the unsubscribe. */
export function onCaptureProgress(handler: (progress: CaptureProgress) => void): () => void { return subscribe<CaptureProgress>("capture-progress", handler); }
/** The window was asked to close while a backup runs; the app stays open until the page decides. */
export function onCloseWhileRunning(handler: () => void): () => void { return subscribe<null>("close-while-running", () => handler()); }
export async function cancelAllAndExit(): Promise<void> { requireTauriRuntime(); await invoke("cancel_all_and_exit"); }
export async function createRemoteFolder(profileId: string, folder: string, name: string): Promise<void> { requireTauriRuntime(); await invoke("create_remote_folder", { profileId, folder, name }); }
export async function renameRemoteItem(profileId: string, path: string, newName: string): Promise<void> { requireTauriRuntime(); await invoke("rename_remote_item", { profileId, path, newName }); }
export async function previewRemoteDelete(profileId: string, path: string): Promise<DeletePreview> { requireTauriRuntime(); return invoke<DeletePreview>("preview_remote_delete", { profileId, path }); }
export async function deleteRemoteItem(profileId: string, path: string, confirmed: DeletePreview): Promise<void> { requireTauriRuntime(); await invoke("delete_remote_item", { profileId, path, confirmed }); }
export async function downloadRemoteItems(request: TransferRequest): Promise<TransferSummary> { requireTauriRuntime(); return invoke<TransferSummary>("download_remote_items", { request }); }
export async function uploadLocalItems(request: TransferRequest): Promise<TransferSummary> { requireTauriRuntime(); return invoke<TransferSummary>("upload_local_items", { request }); }
export function onTransferProgress(handler: (progress: CaptureProgress) => void): () => void { return subscribe<CaptureProgress>("transfer-progress", handler); }
export async function cancelJob(runId: string): Promise<boolean> { if (!hasTauriRuntime()) return false; return invoke<boolean>("cancel_job", { runId }); }
export async function getBackupStatus(): Promise<FleetBackupStatus> { if (!hasTauriRuntime()) return { checkedAt: "", servers: [], repositories: [] }; return invoke<FleetBackupStatus>("backup_status"); }
export async function localSshKeys(): Promise<LocalSshKey[]> { if (!hasTauriRuntime()) return []; return invoke<LocalSshKey[]>("local_ssh_keys"); }
export async function sshConfigHosts(): Promise<SshConfigHost[]> { if (!hasTauriRuntime()) return []; return invoke<SshConfigHost[]>("ssh_config_hosts"); }
export async function getServerReport(profileId: string): Promise<ServerReport> { requireTauriRuntime(); return invoke<ServerReport>("server_report", { profileId }); }
export async function listBackups(repositoryId: string): Promise<BackupSummary[]> { if (!hasTauriRuntime()) return []; return invoke<BackupSummary[]>("list_backups", { repositoryId }); }
export async function inspectRestoreBackup(repositoryId: string, backupId: string, offset = 0): Promise<BackupRestoreDescription> {
  requireTauriRuntime();
  return invoke<BackupRestoreDescription>("inspect_restore_backup", { request: { repositoryId, backupId, offset } });
}
export async function previewDeploy(request: DeployRequest): Promise<DeploymentPreview> { requireTauriRuntime(); return invoke<DeploymentPreview>("preview_deploy", { request }); }
export async function executeDeploy(request: DeployRequest): Promise<DeploymentPreview> { requireTauriRuntime(); return invoke<DeploymentPreview>("execute_deploy", { request }); }
export async function previewSourceReplacement(request: ReplacementRequest): Promise<ReplacementResult> { requireTauriRuntime(); return invoke<ReplacementResult>("preview_source_replacement", { request }); }
export async function executeSourceReplacement(request: ReplacementRequest): Promise<ReplacementResult> { requireTauriRuntime(); return invoke<ReplacementResult>("execute_source_replacement", { request }); }
export async function listDockerContainers(profileId: string): Promise<DockerContainerSummary[]> { requireTauriRuntime(); return invoke<DockerContainerSummary[]>("list_docker_containers", { profileId }); }
export async function browseRemoteDirectory(profileId: string, directory: string, cursor?: string): Promise<RemoteBrowsePage> { requireTauriRuntime(); return invoke<RemoteBrowsePage>("browse_remote_directory", { request: { profileId, directory, cursor, limit: 100 } }); }
// OpenSSH commonly stores private identities without a conventional extension
// (for example `id_rsa` or an operator-provided `id_rsa.priv`). File type is
// validated by the desktop command after selection, never by this UI filter.
export async function pickSshKeyPath(): Promise<string | undefined> { return pickPath({ directory: false }); }
export async function pickRepositoryPath(): Promise<string | undefined> { return pickPath({ directory: true }); }
export async function pickRecoveryBundlePath(): Promise<string | undefined> {
  if (!hasTauriRuntime()) return undefined;
  const selected = await save({ defaultPath: "guardian-recovery-bundle.json" });
  return typeof selected === "string" ? selected : undefined;
}
export async function pickRecoveryBundleInput(): Promise<string | undefined> { return pickPath({ directory: false }); }
export async function pickLocalFolder(): Promise<string | undefined> { return pickPath({ directory: true }); }
export async function pickLocalFiles(): Promise<string[]> { if (!hasTauriRuntime()) return []; const selected = await open({ multiple: true, directory: false }); return Array.isArray(selected) ? selected : typeof selected === "string" ? [selected] : []; }

/** Settings, statistics, feedback, updates and About (ADR 0025); assistants (ADR 0026). */
export async function getAppSettings(): Promise<AppSettingsView | null> { if (!hasTauriRuntime()) return null; return invoke<AppSettingsView>("app_settings"); }
export async function setStatistics(enabled: boolean): Promise<AppSettingsView> { requireTauriRuntime(); return invoke<AppSettingsView>("set_statistics", { enabled }); }
export async function closePreviousInstallId(id: string): Promise<AppSettingsView> { requireTauriRuntime(); return invoke<AppSettingsView>("close_previous_install_id", { id }); }
export async function setUpdates(auto: boolean, channel: UpdateChannel): Promise<AppSettingsView> { requireTauriRuntime(); return invoke<AppSettingsView>("set_updates", { auto, channel }); }
export async function setTours(enabled: boolean): Promise<AppSettingsView> { requireTauriRuntime(); return invoke<AppSettingsView>("set_tours", { enabled }); }
export async function finishFirstRun(): Promise<AppSettingsView> { requireTauriRuntime(); return invoke<AppSettingsView>("finish_first_run"); }
export async function sendFeedback(request: FeedbackRequest): Promise<string> { requireTauriRuntime(); return invoke<string>("send_feedback", { ...request }); }
export async function checkForUpdate(): Promise<UpdateInfo | null> { requireTauriRuntime(); return invoke<UpdateInfo | null>("check_for_update"); }
export async function installUpdate(): Promise<void> { requireTauriRuntime(); await invoke("install_update"); }
export function onUpdateAvailable(handler: (update: UpdateInfo) => void): () => void { return subscribe<UpdateInfo>("update-available", handler); }
/** The install number was made, by the first update check. */
export function onInstallId(handler: (id: string) => void): () => void { return subscribe<string>("install-id", handler); }
export async function openLink(link: AboutLink, lang: string, version: string): Promise<boolean> { if (!hasTauriRuntime()) return false; return invoke<boolean>("open_link", { link, lang, version }); }
export async function listAssistants(): Promise<AssistantsView> { if (!hasTauriRuntime()) return { server: null, assistants: [] }; return invoke<AssistantsView>("list_assistants"); }
export async function connectAssistant(id: string): Promise<AssistantsView> { requireTauriRuntime(); return invoke<AssistantsView>("connect_assistant", { id }); }
export async function disconnectAssistant(id: string): Promise<AssistantsView> { requireTauriRuntime(); return invoke<AssistantsView>("disconnect_assistant", { id }); }

function subscribe<T>(event: string, handler: (payload: T) => void): () => void {
  if (!hasTauriRuntime()) return () => undefined;
  const pending = listen<T>(event, (message) => handler(message.payload));
  return () => void pending.then((stop) => stop()).catch(() => undefined);
}

export function hasTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function requireTauriRuntime(): void {
  if (!hasTauriRuntime()) throw new Error("SSH profile enrollment requires the VDS Guardian desktop runtime.");
}
async function pickPath(options: Parameters<typeof open>[0]): Promise<string | undefined> { if (!hasTauriRuntime()) return undefined; const selected = await open(options); return typeof selected === "string" ? selected : undefined; }
