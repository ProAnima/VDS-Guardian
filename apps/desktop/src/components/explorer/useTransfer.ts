import { useEffect, useState } from "react";
import type { Translate } from "../../i18n";
import {
  cancelJob, downloadRemoteItems, onTransferProgress, pickLocalFiles, pickLocalFolder, uploadLocalItems,
  type CaptureProgress, type TransferSummary,
} from "../../shared/commands";
import { fileErrorText } from "../../shared/file-error";
import { newRunId } from "../../shared/run-id";
import { leafName } from "./format";

export interface TransferState {
  kind: "download" | "upload";
  runId: string;
  running: boolean;
  progress?: CaptureProgress;
  result?: TransferSummary;
  failure?: string;
  /** Downloads: the local folder chosen. */
  into?: string;
}

/**
 * One download or upload at a time (ADR 0024): pick, run as a cancellable job with progress, keep
 * the outcome on screen until dismissed. `existing` names a folder's current entries, so an upload
 * that would meet an existing name is refused before anything is sent.
 */
export function useTransfer(profileId: string, existing: (folder: string) => string[], onDone: (folder: string) => void, t: Translate) {
  const [state, setState] = useState<TransferState>();
  useEffect(() => {
    const runId = state?.running ? state.runId : undefined;
    if (!runId) return undefined;
    return onTransferProgress((progress) => { if (progress.runId === runId) setState((current) => current && { ...current, progress }); });
  }, [state?.running, state?.runId]);
  const run = async (next: TransferState, job: () => Promise<TransferSummary>, folder: string) => {
    setState(next);
    try { const result = await job(); setState({ ...next, running: false, result }); onDone(folder); }
    catch (error) { setState({ ...next, running: false, failure: fileErrorText(error, t) }); }
  };
  const download = async (folder: string, names: string[]) => {
    const into = await pickLocalFolder();
    if (!into) return;
    const runId = newRunId();
    await run({ kind: "download", runId, running: true, into }, () => downloadRemoteItems({ profileId, folder, names, localPaths: [into], runId }), folder);
  };
  const upload = async (folder: string, pick: "files" | "folder") => {
    const chosen = pick === "files" ? await pickLocalFiles() : [await pickLocalFolder()].filter((path): path is string => Boolean(path));
    if (chosen.length === 0) return;
    const taken = chosen.map((path) => leafName(path.replace(/\\/gu, "/"))).filter((name) => existing(folder).includes(name));
    const runId = newRunId();
    if (taken.length > 0) { setState({ kind: "upload", runId, running: false, failure: `${t("fmAlreadyThere")} ${taken.join(", ")}` }); return; }
    await run({ kind: "upload", runId, running: true }, () => uploadLocalItems({ profileId, folder, names: [], localPaths: chosen, runId }), folder);
  };
  const cancel = () => { if (state?.running) void cancelJob(state.runId); };
  return { state, download, upload, cancel, dismiss: () => setState(undefined) };
}

export type Transfer = ReturnType<typeof useTransfer>;
