import { useEffect, useState } from "react";
import type { Translate } from "../i18n";
import type { SshProfileSummary } from "../shared/commands";
import { tip } from "../shared/tip";
import { useLatest } from "../shared/useLatest";
import { EmptyNotice } from "./EmptyNotice";
import { ReadinessStrip } from "./ReadinessStrip";
import { ResourceLoadFailure } from "./ResourceLoadFailure";
import { statusByServer } from "./servers/backup-status";
import { ServerForm } from "./servers/ServerForm";
import { ServerList } from "./servers/ServerList";
import { useBackupStatus } from "./servers/useBackupStatus";
import { useServers, type ServersModel } from "./servers/useServers";
import { WorkCore } from "./WorkCore";
import { Icon } from "./Icon";

interface SshProfilePanelProps {
  onProfilesChanged: () => void;
  onBackup?: (profile: SshProfileSummary) => void;
  onOpen?: (profile: SshProfileSummary) => void;
  /** Every time the saved servers are (re)read: pages of removed servers can be closed. */
  onProfiles?: (profiles: SshProfileSummary[]) => void;
  onOpenSetup?: (target: "protection" | "storage") => void;
  refreshKey?: number;
  t: Translate;
}

/** The home view: every server with its backup status, and adding or removing a server. */
export function SshProfilePanel({ onProfilesChanged, onBackup = () => undefined, onOpen = () => undefined, onProfiles, onOpenSetup, refreshKey = 0, t }: SshProfilePanelProps) {
  const [revision, setRevision] = useState(0);
  const backups = useBackupStatus(refreshKey + revision);
  const model = useServers(() => { onProfilesChanged(); backups.reload(); }, t, refreshKey);
  const { list } = model;
  const notifyProfiles = useLatest(onProfiles);
  useEffect(() => { notifyProfiles.current?.(list.profiles); }, [list.profiles, notifyProfiles]);
  const openSetup = (target: "protection" | "storage" | "servers") => (target === "servers" ? model.setFormOpen(true) : onOpenSetup?.(target));
  return (
    <div className="servers-view">
      <div className="backup-toolbar" role="toolbar" aria-label={t("serverManagerTitle")}>
        <ReadinessStrip refreshKey={refreshKey + revision} onOpen={openSetup} t={t} />
        <span className="backup-toolbar__spacer" />
        <button className="icon-button icon-button--large" type="button" disabled={backups.loading} onClick={() => { setRevision((current) => current + 1); void list.refresh(); }} {...tip(t("readinessRefresh"))}>
          {backups.loading ? <WorkCore size={16} /> : <Icon name="refresh-cw" size={16} />}
        </button>
        <button className="icon-button icon-button--large" type="button" data-tour="add-server" disabled={list.loading || Boolean(list.loadFailure) || model.formOpen} onClick={() => model.setFormOpen(true)} {...tip(t("serversAdd"))}><Icon name="plus" size={20} /></button>
      </div>
      <div className="servers-view__body" data-tour="servers">
        <Body model={model} status={statusByServer(backups.status)} onBackup={onBackup} onOpen={onOpen} t={t} />
        <UnavailableStorage names={backups.unavailable} t={t} />
      </div>
      <Notices model={model} t={t} />
      {model.formOpen && !list.loading && !list.loadFailure && <ServerForm model={model} t={t} />}
    </div>
  );
}

interface BodyProps { model: ServersModel; status: ReturnType<typeof statusByServer>; onBackup: (profile: SshProfileSummary) => void; onOpen: (profile: SshProfileSummary) => void; t: Translate }

function Body({ model, status, onBackup, onOpen, t }: BodyProps) {
  const { list } = model;
  if (list.loadFailure) return <ResourceLoadFailure message={list.loadFailure} onRetry={() => void list.refresh()} retryLabel={t("readinessRefresh")} retrying={list.loading} />;
  if (list.loading) return <p className="empty-notice">{t("readinessLoading")}</p>;
  if (list.profiles.length === 0) return <EmptyNotice icon={"server"} message={t("serversEmpty")} action={t("serversAdd")} onAction={() => model.setFormOpen(true)} />;
  return <ServerList model={model} status={status} onBackup={onBackup} onOpen={onOpen} t={t} />;
}

/** A registered storage that could not be read now (an unplugged disk): its servers' figures are incomplete. */
function UnavailableStorage({ names, t }: { names: string[]; t: Translate }) {
  if (names.length === 0) return null;
  return <p className="servers-view__error" role="status"><Icon name="circle-exclamation-point" size={16} />{t("storageUnavailable")}: {names.join(", ")}</p>;
}

function Notices({ model, t }: { model: ServersModel; t: Translate }) {
  if (!model.result && !model.failure) return null;
  return (
    <div className="backup-feedback">
      {model.result && <p className="backup-feedback__ok" role="status"><Icon name="check" size={16} />{model.result}<button className="icon-button" type="button" onClick={model.dismiss} {...tip(t("action.close"))}><Icon name="x" size={16} /></button></p>}
      {model.failure && <p className="servers-view__error" role="alert"><Icon name="circle-exclamation-point" size={16} />{model.failure}</p>}
    </div>
  );
}
