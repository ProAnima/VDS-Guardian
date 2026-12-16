import type { Translate } from "../../i18n";
import type { MessageKey } from "../../i18n/messages-primary";
import type { CaptureJobSummary, CapturePhase, CaptureProgress, CaptureWarning, CaptureWarnings } from "../../shared/commands";
import { clock } from "../../shared/format-time";
import { tip } from "../../shared/tip";
import { byteSize } from "../servers/backup-status";
import { WorkCore } from "../WorkCore";
import { Icon } from "../Icon";

const phaseText: Record<CapturePhase, MessageKey> = { preparing: "progressPreparing", receiving: "progressReceiving", securing: "progressSecuring" };

/** What a running backup is doing: its phase, how much has arrived, how fast, for how long. */
export function RunProgress({ progress, t }: { progress: CaptureProgress | undefined; t: Translate }) {
  const phase = progress?.phase ?? "preparing";
  const seconds = Math.max(1, (progress?.elapsedMs ?? 0) / 1000);
  const bytes = progress?.bytes ?? 0;
  return (
    <span className="run-progress" data-phase={phase}>
      <strong>{t(phaseText[phase])}</strong>
      {bytes > 0 && <span>{byteSize(bytes)}{phase === "receiving" && ` · ${byteSize(bytes / seconds)}/s`}</span>}
      <time>{clock(progress?.elapsedMs ?? 0)}</time>
    </span>
  );
}

/** A created backup: green when clean, amber with the list of files the server could not read cleanly. */
export function CaptureOutcome({ result, onDismiss, t }: { result: CaptureJobSummary; onDismiss: () => void; t: Translate }) {
  const close = <button className="icon-button" type="button" onClick={onDismiss} {...tip(t("action.close"))}><Icon name="x" size={16} /></button>;
  if (result.warnings.total === 0) {
    return <p className="backup-feedback__ok" role="status"><Icon name="circle-check" size={16} />{t("captureSealed")} <code>{result.backupId}</code>{close}</p>;
  }
  return (
    <section className="capture-warnings" role="status">
      <header><Icon name="triangle-exclamation-point" size={16} /><strong>{t("captureSealedWarnings")}</strong><b>{result.warnings.total}</b>{close}</header>
      <code>{result.backupId}</code>
      <WarningList warnings={result.warnings} t={t} />
    </section>
  );
}

const kindText: Record<CaptureWarning["kind"], MessageKey> = { changed: "warningChanged", unreadable: "warningUnreadable", vanished: "warningVanished", other: "warningOther" };

export function WarningList({ warnings, t }: { warnings: CaptureWarnings; t: Translate }) {
  const hidden = warnings.total - warnings.warnings.length;
  return (
    <ul className="warning-list">
      {warnings.warnings.map((warning, index) => (
        <li key={`${index}-${warning.path ?? ""}`} data-kind={warning.kind} data-tip={warning.reason} data-tip-side="start">
          <code>{warning.path ?? warning.reason ?? ""}</code><span>{t(kindText[warning.kind])}</span>
        </li>
      ))}
      {hidden > 0 && <li className="warning-list__more">+{hidden} {t("warningsMore")}</li>}
    </ul>
  );
}

export function Running({ progress, cancelling, onCancel, t }: { progress: CaptureProgress | undefined; cancelling: boolean; onCancel: () => void; t: Translate }) {
  return (
    <div className="review__running" role="status">
      <WorkCore size={16} />
      <RunProgress progress={progress} t={t} />
      <button className="button button--secondary" type="button" disabled={cancelling} onClick={onCancel}>{t("captureCancel")}</button>
    </div>
  );
}
