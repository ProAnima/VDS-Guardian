import { useCallback, useEffect, useState } from "react";
import { captureWarnings, runHistory, type CaptureRun, type CaptureWarnings } from "../../shared/commands";

/** One server's capture runs, re-read when a backup ends elsewhere (\`revision\`) or on request. */
export function useRunHistory(profileId: string, revision: number) {
  const [runs, setRuns] = useState<CaptureRun[]>();
  const [failed, setFailed] = useState(false);
  const [request, setRequest] = useState(0);
  useEffect(() => {
    let active = true;
    runHistory(profileId)
      .then((next) => { if (active) { setRuns(next); setFailed(false); } })
      .catch(() => { if (active) setFailed(true); });
    return () => { active = false; };
  }, [profileId, revision, request]);
  return { runs, failed, reload: useCallback(() => setRequest((current) => current + 1), []) };
}

/** The warnings of one backup, read when its row is opened. */
export function useRunWarnings(run: CaptureRun | undefined) {
  const [warnings, setWarnings] = useState<CaptureWarnings>();
  useEffect(() => {
    setWarnings(undefined);
    if (!run?.backupId || !run.warnings) return undefined;
    let active = true;
    captureWarnings(run.repositoryId, run.backupId)
      .then((next) => { if (active) setWarnings(next); })
      .catch(() => undefined);
    return () => { active = false; };
  }, [run]);
  return warnings;
}
