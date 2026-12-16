import { useState } from "react";
import type { Translate } from "../../i18n";
import type { BackupItems } from "../backup/useBackupItems";
import { useCaptureRun } from "../backup/useCaptureRun";
import { useStorages } from "./useStorages";

/** A backup of this server: the storage to write to, an optional SQLite file and the run itself. */
export function useServerCapture(profileId: string, selection: BackupItems, revision: number, onSealed: () => void, t: Translate) {
  const storages = useStorages(revision);
  const [sqlitePath, setSqlitePath] = useState("");
  const run = useCaptureRun({ profileId, repositoryId: storages.storageId, items: selection.items, sqlitePath: sqlitePath.trim() || undefined }, onSealed, t);
  const visible = selection.items.length > 0 || Boolean(run.preview || run.running || run.result || run.failure);
  return { storages, sqlitePath, setSqlitePath, run, visible, selection };
}

export type ServerCapture = ReturnType<typeof useServerCapture>;
