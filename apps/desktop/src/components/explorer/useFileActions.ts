import { useState } from "react";
import type { Translate } from "../../i18n";
import { createRemoteFolder, deleteRemoteItem, previewRemoteDelete, renameRemoteItem, type DeletePreview } from "../../shared/commands";
import { fileErrorText } from "../../shared/file-error";
import { ancestors } from "./format";

export type FileDialog =
  | { kind: "create"; folder: string }
  | { kind: "rename"; path: string; name: string }
  | { kind: "delete"; path: string; preview?: DeletePreview };

const parentOf = (path: string) => ancestors(path).at(-2) ?? "/";

/**
 * New folder, rename and delete (ADR 0024). A deletion first shows what the server counted and
 * runs only with that count; the server refuses it if the tree changed meanwhile.
 */
export function useFileActions(profileId: string, onChanged: (folder: string) => void, t: Translate) {
  const [dialog, setDialog] = useState<FileDialog>();
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string>();
  const attempt = async (work: () => Promise<void>, folder: string) => {
    setBusy(true); setFailure(undefined);
    try { await work(); setDialog(undefined); onChanged(folder); }
    catch (error) { setFailure(fileErrorText(error, t)); }
    finally { setBusy(false); }
  };
  const open = (next: FileDialog) => { setFailure(undefined); setDialog(next); };
  const askDelete = async (path: string) => {
    open({ kind: "delete", path });
    try { const preview = await previewRemoteDelete(profileId, path); setDialog({ kind: "delete", path, preview }); }
    catch (error) { setFailure(fileErrorText(error, t)); }
  };
  const confirm = async (name: string) => {
    if (!dialog) return;
    if (dialog.kind === "create") await attempt(() => createRemoteFolder(profileId, dialog.folder, name), dialog.folder);
    else if (dialog.kind === "rename") await attempt(() => renameRemoteItem(profileId, dialog.path, name), parentOf(dialog.path));
    else if (dialog.preview) { const { preview, path } = dialog; await attempt(() => deleteRemoteItem(profileId, path, preview), parentOf(path)); }
  };
  return { dialog, busy, failure, open, askDelete, confirm, close: () => { setDialog(undefined); setFailure(undefined); } };
}

export type FileActions = ReturnType<typeof useFileActions>;
