import type { Translate } from "../../i18n";
import type { BackupOutcome, ServerBackupStatus } from "../../shared/commands";
import { tip } from "../../shared/tip";
import { byteSize, exactTime, relativeTime, serverHealth, type ServerHealth } from "./backup-status";

/** Last backup, its size and the recent runs of one server. */
export function ServerBackupCell({ status, t }: { status: ServerBackupStatus | undefined; t: Translate }) {
  const health = serverHealth(status);
  const last = status?.lastBackup;
  return (
    <>
      <span className="server-row__backup" data-health={health} {...tip(healthText(health, status, t))}>
        {last ? relativeTime(last.sealedAt) : t("serverBackupNever")}
        {status && status.backupCount > 0 && <small>{byteSize(status.storedBytes)}</small>}
      </span>
      <RecentRuns outcomes={status?.recent ?? []} t={t} />
    </>
  );
}

function RecentRuns({ outcomes, t }: { outcomes: BackupOutcome[]; t: Translate }) {
  return (
    <span className="recent-runs" role="img" aria-label={t("serverBackupRecent")}>
      {outcomes.map((outcome) => (
        <i key={`${outcome.at}-${outcome.state}`} data-state={outcome.state} title={`${exactTime(outcome.at)} · ${outcomeText(outcome, t)}`} />
      ))}
    </span>
  );
}

function outcomeText(outcome: BackupOutcome, t: Translate): string {
  if (outcome.state === "failed") return failureText(outcome.code, t);
  if (outcome.state === "cancelled") return t("serverBackupCancelled");
  if (outcome.state === "interrupted") return t("runInterrupted");
  return t("serverBackupDone");
}

function failureText(code: string | undefined, t: Translate): string {
  if (code === "transport") return t("serverFailureTransport");
  if (code === "repository_disk_space_low") return t("serverFailureDiskSpace");
  return t("serverBackupFailed");
}

function healthText(health: ServerHealth, status: ServerBackupStatus | undefined, t: Translate): string {
  const last = status?.lastBackup;
  const lastLine = last ? `${exactTime(last.sealedAt)} · ${t("serverBackupCount")}: ${status.backupCount}` : t("serverBackupNever");
  const outcome = status?.lastOutcome;
  if ((health === "failed" || health === "cancelled") && outcome) return `${outcomeText(outcome, t)}, ${relativeTime(outcome.at)} · ${lastLine}`;
  return lastLine;
}
