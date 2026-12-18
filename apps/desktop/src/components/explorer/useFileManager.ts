import type { Translate } from "../../i18n";
import type { RemoteBrowseEntry } from "../../shared/commands";
import { ancestors } from "./format";
import { useFileActions } from "./useFileActions";
import type { FileTree } from "./useFileTree";
import { useTransfer } from "./useTransfer";

/** The Files tab's file manager (ADR 0024): transfers, dialogs, and the actions of one row. */
export function useFileManager(profileId: string, files: FileTree, t: Translate) {
  const existing = (folder: string) => files.directories[folder]?.entries.map((entry) => entry.name) ?? [];
  const transfer = useTransfer(profileId, existing, files.reload, t);
  const actions = useFileActions(profileId, files.reload, t);
  const parentOf = (entry: RemoteBrowseEntry) => ancestors(entry.absolutePath).at(-2) ?? "/";
  const row = {
    busy: Boolean(transfer.state?.running),
    download: (entry: RemoteBrowseEntry) => void transfer.download(parentOf(entry), [entry.name]),
    rename: (entry: RemoteBrowseEntry) => actions.open({ kind: "rename", path: entry.absolutePath, name: entry.name }),
    remove: (entry: RemoteBrowseEntry) => void actions.askDelete(entry.absolutePath),
  };
  return { transfer, actions, row };
}

export type FileManager = ReturnType<typeof useFileManager>;
