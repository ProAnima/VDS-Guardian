import { useEffect, useRef, useState, type ReactNode } from "react";
import type { Translate } from "../../i18n";
import { tip } from "../../shared/tip";
import { ExplorerTree } from "../explorer/ExplorerTree";
import { OperationFailureNotice } from "../OperationFailureNotice";
import { ResourceLoadFailure } from "../ResourceLoadFailure";
import { BackupToolbar } from "./BackupToolbar";
import { ReviewPane } from "./ReviewPane";
import { SelectionBasket } from "./SelectionBasket";
import { useBackupItems } from "./useBackupItems";
import { useCaptureResources } from "./useCaptureResources";
import { useCaptureRun } from "./useCaptureRun";
import { WorkCore } from "../WorkCore";
import { Icon } from "../Icon";

interface BackupWorkspaceProps {
  onPlansChanged: () => void;
  resourcesRevision: number;
  /** Rendered at the end of the toolbar (the setup toggle); also shown while prerequisites are missing. */
  toolbarEnd?: ReactNode;
  notReady: ReactNode;
  /** A server chosen elsewhere; selected whenever `profileRequest` changes, unless a backup is running. */
  profileId?: string;
  profileRequest?: number;
  t: Translate;
}

export function BackupWorkspace({ onPlansChanged, resourcesRevision, toolbarEnd, notReady, profileId, profileRequest, t }: BackupWorkspaceProps) {
  const resources = useCaptureResources(resourcesRevision, t);
  const selection = useBackupItems();
  const [sqlitePath, setSqlitePath] = useState("");
  const run = useCaptureRun({
    profileId: resources.profileId, repositoryId: resources.repositoryId, items: selection.items, sqlitePath: sqlitePath.trim() || undefined,
  }, onPlansChanged, t);
  const changeProfile = (id: string) => { resources.setProfileId(id); selection.clear(); };
  usePickedProfile(resources, profileId, profileRequest, run.running, selection.clear);
  if (resources.loading) return <div className="workspace-state"><WorkCore size={20} /><span>{t("readinessLoading")}</span></div>;
  if (resources.failure) {
    return (
      <section className="backup-workspace">
        <div className="backup-toolbar"><span className="backup-toolbar__spacer" />{toolbarEnd}</div>
        <ResourceLoadFailure message={resources.failure} onRetry={resources.retry} retryLabel={t("readinessRefresh")} retrying={false} />
      </section>
    );
  }
  return (
    <section className="backup-workspace" data-ready={resources.ready || undefined}>
      <BackupToolbar {...resources} disabled={run.running} onProfile={changeProfile} onRepository={resources.setRepositoryId} t={t}>{toolbarEnd}</BackupToolbar>
      {resources.ready ? (
        <div className="backup-workspace__body" inert={run.running}>
          <ExplorerTree profileId={resources.profileId} items={selection.items} onTogglePath={selection.togglePath} onSetDocker={selection.setDocker} t={t} />
        </div>
      ) : notReady}
      {resources.ready && (run.preview
        ? <ReviewPane preview={run.preview} running={run.running} cancelling={run.cancelling} onBack={run.back} onCreate={() => void run.run()} onCancel={() => void run.cancel()} t={t} />
        : <SelectionBasket items={selection.items} sqlitePath={sqlitePath} reviewing={run.reviewing} onSqliteChange={setSqlitePath} onRemove={selection.remove} onClear={selection.clear} onReview={() => void run.review()} t={t} />)}
      <Feedback run={run} t={t} />
    </section>
  );
}

/** Selects a server chosen on the Servers view once per request; the toolbar choice wins afterwards. */
function usePickedProfile(resources: ReturnType<typeof useCaptureResources>, profileId: string | undefined, request: number | undefined, running: boolean, clear: () => void) {
  const applied = useRef<number>(undefined);
  const { setProfileId, profiles, profileId: current } = resources;
  const known = profiles.some((profile) => profile.profileId === profileId);
  useEffect(() => {
    if (!profileId || !known || running || applied.current === request) return;
    applied.current = request;
    if (current !== profileId) { setProfileId(profileId); clear(); }
  }, [profileId, request, known, running, current, setProfileId, clear]);
}

function Feedback({ run, t }: { run: ReturnType<typeof useCaptureRun>; t: Translate }) {
  if (!run.result && !run.failure) return null;
  return (
    <div className="backup-feedback">
      {run.result && <p className="backup-feedback__ok" role="status"><Icon name="check" size={16} />{run.result}<button className="icon-button" type="button" onClick={run.dismissResult} {...tip(t("action.close"))}><Icon name="x" size={16} /></button></p>}
      {run.failure && <OperationFailureNotice message={run.failure} safe="captureFailureSafe" changed="captureFailureChanged" t={t} />}
    </div>
  );
}
