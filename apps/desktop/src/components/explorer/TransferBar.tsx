import type { Translate } from "../../i18n";
import { tip } from "../../shared/tip";
import { RunProgress, WarningList } from "../backup/CaptureOutcome";
import { WorkCore } from "../WorkCore";
import { Icon } from "../Icon";
import type { Transfer } from "./useTransfer";

/** The running or finished download/upload under the tree (ADR 0024). */
export function TransferBar({ transfer, t }: { transfer: Transfer; t: Translate }) {
  const { state } = transfer;
  if (!state) return null;
  const close = <button className="icon-button" type="button" onClick={transfer.dismiss} {...tip(t("action.close"))}><Icon name="x" size={16} /></button>;
  if (state.running) {
    return (
      <div className="transfer-bar" role="status">
        <Icon name={state.kind === "download" ? "download" : "upload"} size={16} />
        <strong>{t(state.kind === "download" ? "fmDownloading" : "fmUploading")}</strong>
        <RunProgress progress={state.progress} t={t} />
        <button className="button button--secondary" type="button" onClick={transfer.cancel}><WorkCore size={16} />{t("captureCancel")}</button>
      </div>
    );
  }
  if (state.failure) return <div className="transfer-bar" data-failed="" role="alert"><Icon name="circle-exclamation-point" size={16} /><span>{state.failure}</span>{close}</div>;
  const result = state.result;
  return (
    <div className="transfer-bar" data-done="" role="status">
      <Icon name="circle-check" size={16} />
      <span>{state.kind === "download" ? `${t("fmDownloaded")} ${state.into ?? ""}` : `${t("fmUploaded")}: ${result?.items.join(", ") ?? ""}`}</span>
      {close}
      {result && result.skipped.length > 0 && <p className="transfer-bar__note">{t("fmSkipped")}: {result.skipped.slice(0, 20).join(", ")}</p>}
      {result && result.warnings.total > 0 && <WarningList warnings={result.warnings} t={t} />}
    </div>
  );
}
