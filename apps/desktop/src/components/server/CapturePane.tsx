import type { Translate } from "../../i18n";
import { tip } from "../../shared/tip";
import { ReviewPane } from "../backup/ReviewPane";
import { SelectionBasket } from "../backup/SelectionBasket";
import type { CaptureRun } from "../backup/useCaptureRun";
import { OperationFailureNotice } from "../OperationFailureNotice";
import { Icon } from "../Icon";
import type { ServerCapture } from "./useServerCapture";

/** What is chosen for a backup of this server, its review and the run; shown once something is chosen. */
export function CapturePane({ capture, onOpenStorage, t }: { capture: ServerCapture; onOpenStorage: () => void; t: Translate }) {
  const { run, selection, storages } = capture;
  if (!capture.visible) return null;
  return (
    <div className="capture-pane">
      {run.preview
        ? <ReviewPane preview={run.preview} running={run.running} cancelling={run.cancelling} onBack={run.back} onCreate={() => void run.run()} onCancel={() => void run.cancel()} t={t} />
        : <SelectionBasket
          items={selection.items} sqlitePath={capture.sqlitePath} reviewing={run.reviewing} blocked={!storages.storageId}
          onSqliteChange={capture.setSqlitePath} onRemove={selection.remove} onClear={selection.clear} onReview={() => void run.review()} t={t}
        >
          {storages.storages.length === 0
            ? <button className="readiness-tile" type="button" onClick={onOpenStorage}><Icon name="archive" size={16} /><strong>{t("setupStorage")}</strong><Icon name="circle-exclamation-point" size={16} /></button>
            : <label className="picker" data-tip={t("setupStorage")}>
              <Icon name="archive" size={16} />
              <select value={storages.storageId} aria-label={t("setupStorage")} onChange={(event) => storages.setStorageId(event.target.value)}>
                {storages.storages.map((item) => <option key={item.repositoryId} value={item.repositoryId}>{item.label}</option>)}
              </select>
            </label>}
        </SelectionBasket>}
      <Feedback run={run} t={t} />
    </div>
  );
}

function Feedback({ run, t }: { run: CaptureRun; t: Translate }) {
  if (!run.result && !run.failure) return null;
  return (
    <div className="backup-feedback">
      {run.result && <p className="backup-feedback__ok" role="status"><Icon name="check" size={16} />{run.result}<button className="icon-button" type="button" onClick={run.dismissResult} {...tip(t("action.close"))}><Icon name="x" size={16} /></button></p>}
      {run.failure && <OperationFailureNotice message={run.failure} safe="captureFailureSafe" changed="captureFailureChanged" t={t} />}
    </div>
  );
}
