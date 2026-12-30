import type { DockerContainerSummary, RunState } from "./commands";

// DTOs of the server report (ADR 0020) and of the enrollment suggestions from ~/.ssh (ADR 0022).
export type ContainerHealth = "starting" | "healthy" | "unhealthy" | "none";
export interface ContainerReport { name: string; state: DockerContainerSummary["state"]; health: ContainerHealth; status: string; }
export type DockerReport = { state: "absent" | "unavailable" } | { state: "listed"; containers: ContainerReport[] };
export interface DiskUsage { mountPoint: string; totalKib: number; usedKib: number; availableKib: number; }
export interface MemoryUsage { totalKib: number; availableKib: number; swapTotalKib: number; swapFreeKib: number; }
export interface ServerReport { profileId: string; checkedAt: string; os: string | null; kernel: string | null; uptimeSeconds: number | null; cpus: number | null; load: { one: number; five: number; fifteen: number } | null; memory: MemoryUsage | null; disks: DiskUsage[]; docker: DockerReport; failedUnits: string[]; }

/** A public key in ~/.ssh: its private file, or its .pub when the key lives in the SSH agent. */
export interface LocalSshKey { path: string; agent: boolean; algorithm: string; comment?: string; fingerprint: string; }
/** A Host entry of ~/.ssh/config; proxied entries need a jump host and cannot be enrolled. */
export interface SshConfigHost { alias: string; host: string; user?: string; port: number; identityFile?: string; proxied: boolean; }

// Capture runs (ADR 0023).
export type CaptureWarningKind = "changed" | "unreadable" | "vanished" | "other";
export interface CaptureWarning { kind: CaptureWarningKind; path?: string; reason?: string; }
/** At most 200 warnings are listed; `total` counts all of them. */
export interface CaptureWarnings { total: number; warnings: CaptureWarning[]; }
export interface CaptureJobSummary { backupId: string; warnings: CaptureWarnings; }
export interface CaptureRun {
  runId: string; repositoryId: string; startedAt?: string; endedAt?: string; state: RunState;
  code?: string; backupId?: string; warnings?: number;
}
export type CapturePhase = "preparing" | "receiving" | "securing";
export interface CaptureProgress { runId: string; phase: CapturePhase; bytes: number; elapsedMs: number; }

// Enrolling a server (ADR 0017, 0018, 0022).
export interface SshProfileRequest {
  label: string;
  host: string;
  port: number;
  user: string;
  hostKey: string;
  authKind: "key" | "password";
  keyPath: string;
  /** Kept in memory only for the single enrollment call, then cleared by the form. */
  password: string;
}

/** What is sent to enroll a server: the form plus the operator's host-key decision. */
export interface SshEnrollment extends SshProfileRequest {
  hostKeyConfirmed: boolean;
  /** Present when the key was fetched: the fingerprint the operator compared. */
  confirmedFingerprint?: string;
}

export interface ScannedHostKey {
  algorithm: string;
  /** Base64 public key, as the Servers form stores it after the algorithm. */
  publicKey: string;
  /** Standard OpenSSH SHA-256 fingerprint, comparable with a provider panel or `ssh-keygen -l`. */
  fingerprint: string;
}

// The file manager (ADR 0024).
/** What a deletion would remove, counted on the server; the deletion runs only if a fresh count matches. */
export interface DeletePreview { entries: number; kib: number; }
export interface TransferRequest { profileId: string; folder: string; names: string[]; localPaths: string[]; runId: string; }
export interface TransferSummary { items: string[]; skipped: string[]; warnings: CaptureWarnings; }

export interface FoundationStatus {
  product: string;
  version: string;
  iteration: string;
  liveOperationsEnabled: boolean;
}

export type SigningIdentityState =
  | "not_enrolled"
  | "enrollment_pending"
  | "recovery_pending"
  | "ready";

export type EnrollmentDisposition = "enrolled" | "recovered" | "loaded";

export interface SigningIdentityDescriptor {
  credentialId: string;
  algorithm: string;
  keyId: string;
}

export interface SigningIdentityStatus {
  state: SigningIdentityState;
  identity: SigningIdentityDescriptor | null;
}

export interface SigningIdentityEnrollment {
  disposition: EnrollmentDisposition;
  identity: SigningIdentityDescriptor;
}

export interface SigningIdentityFailure {
  code: string;
  message: string;
  remediation: string;
}

// Settings, updates and feedback (ADR 0025) and assistants (ADR 0026).
export type UpdateChannel = "stable" | "beta";
export interface AppSettingsView { statisticsEnabled: boolean; statisticsAsked: string | null; updatesAuto: boolean; updatesChannel: UpdateChannel; firstRunDone: boolean; tours: boolean; version: string; build: string; os: string; arch: string; updatesAvailable: boolean; setupLanguage?: string | null; installId?: string | null; previousInstallId?: string | null; }
export interface UpdateInfo { version: string; notes: string | null; date: string | null; }
export interface FeedbackRequest { message: string; email: string | null; lang: string; screen: string; }
export type AboutLink = "site" | "source" | "notes" | "licences" | "privacy" | "license" | "legal";
export interface AssistantView { id: string; name: string; found: boolean; connected: boolean; files: string[]; }
export interface AssistantsView { server: string | null; assistants: AssistantView[]; }
