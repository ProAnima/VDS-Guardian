import type { Translate } from "../i18n";
import type { MessageKey } from "../i18n/messages-primary";

/** File-manager failures in the interface language (ADR 0024), by the desktop command's code. */
const byCode: Record<string, MessageKey> = {
  file_conflict: "fileConflict",
  file_missing: "fileMissing",
  file_server_not_found: "fileMissing",
  file_changed: "fileChanged",
  file_protected: "fileProtected",
  file_invalid_name: "fileInvalidName",
  server_unreachable: "serverFailureTransport",
  transfer_cancelled: "transferCancelled",
  transfer_too_large: "transferTooLarge",
  local_unavailable: "localUnavailable",
};

export function fileErrorText(error: unknown, t: Translate): string {
  const code = typeof error === "object" && error !== null && "code" in error && typeof error.code === "string" ? error.code : "";
  return t(byCode[code] ?? "fileRefused");
}
