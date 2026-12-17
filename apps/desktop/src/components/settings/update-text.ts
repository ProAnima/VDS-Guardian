import type { MessageKey } from "../../i18n/messages-primary";

/** The message for an update failure code from the desktop (ADR 0025). */
export function updateFailureKey(code: string): MessageKey {
  switch (code) {
    case "updates_unavailable": return "updatesUnavailable";
    case "update_busy": return "updateBusy";
    case "update_install_failed": return "updateInstallFailed";
    default: return "updateCheckFailed";
  }
}

/** The message for an assistant failure code (ADR 0026). */
export function assistantFailureKey(code: string): MessageKey {
  switch (code) {
    case "assistant_server_missing": return "assistantServerMissing";
    case "assistant_config_unreadable": return "assistantConfigUnreadable";
    case "assistant_config_changed": return "assistantConfigChanged";
    case "assistant_write_failed": return "assistantWriteFailed";
    default: return "assistantUnavailable";
  }
}
