import type { MessageKey } from "../../i18n/messages-primary";
import type { IconName } from "../Icon";

export type ServerTab = "overview" | "files" | "docker" | "backups" | "history";

export const serverTabs: { id: ServerTab; label: MessageKey; icon: IconName }[] = [
  { id: "overview", label: "serverTabOverview", icon: "gauge" },
  { id: "files", label: "explorerFiles", icon: "folder" },
  { id: "docker", label: "explorerDocker", icon: "container" },
  { id: "backups", label: "navBackups", icon: "archive" },
  { id: "history", label: "tabHistory", icon: "scroll-text" },
];

export const tabId = (profileId: string, tab: ServerTab) => `server-${profileId}-${tab}`;
