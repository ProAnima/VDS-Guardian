import { useState } from "react";
import type { Translate } from "../../i18n";
import type { MessageKey } from "../../i18n/messages-primary";
import type { CaptureRun } from "../../shared/commands";
import { captureFailureKey } from "../../shared/capture-error";
import { clock } from "../../shared/format-time";
import { tip } from "../../shared/tip";
import { WarningList } from "../backup/CaptureOutcome";
import { EmptyNotice } from "../EmptyNotice";
import { exactTime } from "../servers/backup-status";
import { WorkCore } from "../WorkCore";
import { Icon, type IconName } from "../Icon";
import { useRunHistory, useRunWarnings } from "./useRunHistory";

type Outcome = "sealed" | "warned" | "failed" | "cancelled" | "interrupted" | "running";

const outcomeView: Record<Outcome, { icon: IconName; label: MessageKey }> = {
  sealed: { icon: "circle-check", label: "runSealed" },
  warned: { icon: "triangle-exclamation-point", label: "runSealedWarnings" },
  failed: { icon: "circle-x", label: "runFailed" },
  cancelled: { icon: "ban", label: "runCancelled" },
  interrupted: { icon: "circle-exclamation-point", label: "runInterrupted" },
  running: { icon: "loader-circle", label: "runRunning" },
};

function outcomeOf(run: CaptureRun): Outcome {
  if (run.state === "sealed") return run.warnings ? "warned" : "sealed";
  if (run.state === "failed" || run.state === "cancelled" || run.state === "interrupted") return run.state;
  return "running";
}

/** Every backup run of this server, newest first, with what happened and what to do (ADR 0023). */
export function ServerHistory({ profileId, revision, t }: { profileId: string; revision: number; t: Translate }) {
  const { runs, failed, reload } = useRunHistory(profileId, revision);
  const [opened, setOpened] = useState<string>();
  if (!runs) return failed ? <EmptyNotice icon="circle-exclamation-point" message={t("failGeneric")} action={t("readinessRefresh")} onAction={reload} /> : <div className="workspace-state"><WorkCore size={20} /></div>;
  if (runs.length === 0) return <EmptyNotice icon="scroll-text" message={t("historyEmpty")} />;
  return (
    <div className="run-history">
      <div className="explorer-bar"><span className="explorer-bar__spacer" /><button className="icon-button" type="button" onClick={reload} {...tip(t("readinessRefresh"))}><Icon name="refresh-cw" size={16} /></button></div>
      <ul>
        {runs.map((run) => <RunRow key={run.runId} run={run} open={opened === run.runId} onToggle={() => setOpened(opened === run.runId ? undefined : run.runId)} t={t} />)}
      </ul>
    </div>
  );
}

function RunRow({ run, open, onToggle, t }: { run: CaptureRun; open: boolean; onToggle: () => void; t: Translate }) {
  const outcome = outcomeOf(run);
  const view = outcomeView[outcome];
  const at = run.startedAt ?? run.endedAt ?? "";
  const took = run.startedAt && run.endedAt ? clock(Date.parse(run.endedAt) - Date.parse(run.startedAt)) : undefined;
  const detail = outcome === "failed" ? t(captureFailureKey(run.code)) : outcome === "interrupted" ? t("runInterruptedHint") : undefined;
  return (
    <li className="run-row" data-outcome={outcome}>
      <button className="run-row__line" type="button" aria-expanded={outcome === "warned" ? open : undefined} disabled={outcome !== "warned"} onClick={onToggle}>
        <Icon name={view.icon} size={16} />
        <time>{at && exactTime(at)}</time>
        <strong>{t(view.label)}{run.warnings ? <b>{run.warnings}</b> : null}</strong>
        {took && <span>{took}</span>}
        {run.backupId && <code data-tip={run.backupId}>…{run.backupId.slice(-8)}</code>}
      </button>
      {detail && <p className="run-row__detail">{detail}</p>}
      {open && <RunWarnings run={run} t={t} />}
    </li>
  );
}

function RunWarnings({ run, t }: { run: CaptureRun; t: Translate }) {
  const warnings = useRunWarnings(run);
  return warnings ? <WarningList warnings={warnings} t={t} /> : <WorkCore size={16} />;
}
