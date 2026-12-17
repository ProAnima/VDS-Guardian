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
