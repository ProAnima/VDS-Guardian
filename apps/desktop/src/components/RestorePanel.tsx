import type { ReactNode } from "react";
import type { Translate } from "../i18n";
import { tip } from "../shared/tip";
import { EmptyNotice } from "./EmptyNotice";
import { OperationFailureNotice } from "./OperationFailureNotice";
import { ResourceLoadFailure } from "./ResourceLoadFailure";
import { BackupContents } from "./restore/BackupContents";
import { BackupList } from "./restore/BackupList";
import { DestinationBar } from "./restore/DestinationBar";
import { PlanConfirm } from "./restore/PlanConfirm";
import { useRestoreModel, type RestoreModel } from "./restore/useRestoreModel";
import { WorkCore } from "./WorkCore";
import { Icon } from "./Icon";

interface RestorePanelProps {
  onManageBackups?: () => void;
  onManageServers?: () => void;
  refreshKey?: number;
  /** Only this server's backups, inside its page rather than as a view of its own. */
  profileId?: string;
  t: Translate;
}

function Frame({ embedded, children }: { embedded: boolean; children: ReactNode }) {
  return embedded ? <div className="view">{children}</div> : <main className="view">{children}</main>;
}

export function RestorePanel({ onManageBackups, onManageServers, refreshKey = 0, profileId, t }: RestorePanelProps) {
  const model = useRestoreModel(t, refreshKey, profileId);
  const embedded = Boolean(profileId);
  const { resources } = model;
  if (resources.loading) return <Frame embedded={embedded}><div className="workspace-state"><WorkCore size={20} /><span>{t("readinessLoading")}</span></div></Frame>;
  if (resources.failure) return <Frame embedded={embedded}><ResourceLoadFailure message={resources.failure} onRetry={resources.retry} retryLabel={t("readinessRefresh")} retrying={false} /></Frame>;
  if (resources.repositories.length === 0) return <Frame embedded={embedded}><EmptyNotice icon={"archive"} message={t("restoreNoRepositories")} action={t("navBackups")} onAction={onManageBackups} /></Frame>;
  return (
    <Frame embedded={embedded}>
      <section className="restore-workspace">
        <div className="backup-toolbar">
          <label className="picker" data-tip={t("restoreRepository")}>
            <Icon name="archive" size={16} />
            <select value={resources.repositoryId} aria-label={t("restoreRepository")} disabled={model.action.busy} onChange={(event) => resources.setRepositoryId(event.target.value)}>
              {resources.repositories.map((item) => <option key={item.repositoryId} value={item.repositoryId}>{item.label}</option>)}
            </select>
          </label>
        </div>
        <aside className="restore-workspace__list"><BackupsColumn model={model} t={t} /></aside>
        <div className="restore-workspace__detail"><DetailColumn model={model} t={t} onManageServers={onManageServers} /></div>
        <Feedback model={model} t={t} />
      </section>
    </Frame>
  );
}

function Loading({ label }: { label: string }): ReactNode {
  return <div className="workspace-state"><WorkCore size={20} /><span>{label}</span></div>;
}

function BackupsColumn({ model, t }: { model: RestoreModel; t: Translate }) {
  const { backups } = model;
  if (backups.loading) return <Loading label={t("restorePreviewing")} />;
  if (backups.failure) return <ResourceLoadFailure message={backups.failure} onRetry={backups.retry} retryLabel={t("readinessRefresh")} retrying={false} />;
  if (backups.backups.length === 0) return <EmptyNotice icon={"archive"} message={t("restoreNoBackups")} />;
  return <BackupList backups={backups.backups} selectedId={backups.backupId} onSelect={backups.setBackupId} disabled={model.action.busy} t={t} />;
}

function DetailColumn({ model, t, onManageServers }: { model: RestoreModel; t: Translate; onManageServers?: () => void }) {
  const { selection, action, resources } = model;
  if (selection.loading) return <Loading label={t("restorePreviewing")} />;
  if (selection.failure) return <ResourceLoadFailure message={selection.failure} onRetry={selection.retry} retryLabel={t("readinessRefresh")} retrying={false} />;
  if (!selection.description) return null;
  return (
    <>
      <BackupContents description={selection.description} t={t} />
      {resources.profiles.length === 0
        ? <EmptyNotice icon={"server-off"} message={t("deployNoTargetProfiles")} action={t("addServer")} onAction={onManageServers} />
        : action.plan ? <PlanConfirm model={model} plan={action.plan} t={t} /> : <DestinationBar model={model} t={t} />}
    </>
  );
}

function Feedback({ model, t }: { model: RestoreModel; t: Translate }) {
  const { action } = model;
  if (!action.result && !action.failure) return null;
  return (
    <div className="backup-feedback restore-workspace__feedback">
      {action.result && <p className="backup-feedback__ok" role="status"><Icon name="check" size={16} />{action.result}<button className="icon-button" type="button" onClick={action.dismissResult} {...tip(t("action.close"))}><Icon name="x" size={16} /></button></p>}
      {action.failure && <OperationFailureNotice message={action.failure} safe="restoreFailureSafe" changed="restoreFailureChanged" t={t} />}
    </div>
  );
}
