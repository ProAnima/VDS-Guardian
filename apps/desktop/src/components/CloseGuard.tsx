import { useEffect, useState } from "react";
import type { Translate } from "../i18n";
import { cancelAllAndExit, onCloseWhileRunning } from "../shared/commands";
import { KeepQuestion } from "./UnsavedQuestion";

/**
 * Closing the window while a backup runs (ADR 0023): the app stays open and asks. Keeping goes
 * on; cancelling stops every running job and closes once they have ended.
 */
export function CloseGuard({ t }: { t: Translate }) {
  const [asking, setAsking] = useState(false);
  useEffect(() => onCloseWhileRunning(() => setAsking(true)), []);
  if (!asking) return null;
  return (
    <KeepQuestion
      title={t("closeRunningTitle")} body={t("closeRunningBody")} keep={t("closeKeepRunning")} leave={t("closeCancelAndQuit")}
      onKeep={() => setAsking(false)} onLeave={() => { setAsking(false); void cancelAllAndExit(); }}
    />
  );
}
