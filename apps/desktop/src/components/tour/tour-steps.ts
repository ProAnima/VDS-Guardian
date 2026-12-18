import type { MessageKey, TranslationKey } from "../../i18n";

/** One step per main part of the window (studio standard `set-first-run`), found by `data-tour`. */
export interface TourStep { anchor: string; title: TranslationKey; body: MessageKey }

export const tourSteps: readonly TourStep[] = [
  { anchor: "servers", title: "navServers", body: "tourServers" },
  { anchor: "readiness", title: "backupChecklistTitle", body: "tourReadiness" },
  { anchor: "add-server", title: "serversAdd", body: "tourAdd" },
  { anchor: "nav-restore", title: "navRestore", body: "tourRestore" },
  { anchor: "settings", title: "settings.title", body: "tourSettings" },
  { anchor: "appearance", title: "tourAppearanceTitle", body: "tourAppearance" },
];
