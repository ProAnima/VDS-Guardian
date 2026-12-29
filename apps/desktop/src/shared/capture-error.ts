import type { Translate } from "../i18n";
import type { MessageKey } from "../i18n/messages-primary";
import { loginProblems } from "./login-problem";

/**
 * Capture failures in the interface language (ADR 0023): the desktop job's codes and the run
 * journal's failure codes map to one message each, saying what happened and what to do.
 */
const byCode: Record<string, MessageKey> = {
  ...loginProblems,
  capture_transport: "failCaptureTransport", transport: "failCaptureTransport",
  capture_preflight: "failCapturePreflight", request: "failCapturePreflight",
  capture_archive_rejected: "failCaptureArchive", archive_policy: "failCaptureArchive",
  capture_nothing_readable: "failCaptureNothingReadable", nothing_readable: "failCaptureNothingReadable",
  capture_cancelled: "failCaptureCancelled",
  recovery_key_not_configured: "failRecoveryKey", recovery_key_required: "failRecoveryKey",
  repository_disk_space_low: "failDiskSpace",
  capture_selection_changed: "failSelectionChanged",
  signing_identity_not_ready: "failSigning",
  repository_unavailable: "failRepository",
};

export function captureFailureKey(code: string | undefined): MessageKey {
  return (code && byCode[code]) || "failGeneric";
}

export function captureErrorText(error: unknown, t: Translate): string {
  const code = typeof error === "object" && error !== null && "code" in error && typeof error.code === "string" ? error.code : undefined;
  return t(captureFailureKey(code));
}
