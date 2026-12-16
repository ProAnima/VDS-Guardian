import { useEffect, useState, type ReactNode } from "react";
import type { Translate } from "../../i18n";
import type { SshProfileSummary } from "../../shared/commands";
import { tip } from "../../shared/tip";
import { useBackupItems, type BackupItems } from "../backup/useBackupItems";
import { ExplorerTree } from "../explorer/ExplorerTree";
import { RestorePanel } from "../RestorePanel";
import { Icon } from "../Icon";
import { CapturePane } from "./CapturePane";
import { ServerHistory } from "./ServerHistory";
import { ServerOverview } from "./ServerOverview";
import { serverTabs, tabId, type ServerTab } from "./server-tabs";
import { ServerTabs } from "./ServerTabs";
import { useServerCapture } from "./useServerCapture";

interface ServerWorkspaceProps {
  profile: SshProfileSummary;
  /** The tab to show, applied whenever `request` changes (the list's Back up opens Files). */
  tab: ServerTab;
  request: number;
  revision: number;
  onBack: () => void;
  onOpenStorage: () => void;
  onSealed: () => void;
  t: Translate;
}

/** One server's page: its health, files, Docker and backups. Tabs mount on first visit and stay. */
export function ServerWorkspace({ profile, tab: requested, request, revision, onBack, onOpenStorage, onSealed, t }: ServerWorkspaceProps) {
  const [tab, setTab] = useState(requested);
  const [visited, setVisited] = useState<ReadonlySet<ServerTab>>(new Set([requested]));
  const selection = useBackupItems();
  const capture = useServerCapture(profile.profileId, selection, revision, onSealed, t);
  const show = (next: ServerTab) => { setTab(next); setVisited((current) => new Set(current).add(next)); };
  useEffect(() => { setTab(requested); setVisited((current) => new Set(current).add(requested)); }, [requested, request]);
  const capturing = tab === "files" || tab === "docker";
  return (
    <section className="server-page" aria-label={profile.label}>
      <header className="server-page__header">
        <button className="server-page__back" type="button" onClick={onBack} {...tip(t("serverManagerTitle"))}><Icon name="chevron-left" size={16} /></button>
        <h1>{profile.label}</h1>
        <code>{profile.user}@{profile.host}:{profile.port}</code>
      </header>
      <ServerTabs profileId={profile.profileId} tab={tab} onSelect={show} t={t} />
      <div className="server-page__body" data-capturing={capturing || undefined}>
        {serverTabs.filter((item) => visited.has(item.id)).map((item) => (
          <div key={item.id} id={tabId(profile.profileId, item.id)} className="server-page__panel" role="tabpanel" inert={capture.run.running && (item.id === "files" || item.id === "docker")} aria-labelledby={`${tabId(profile.profileId, item.id)}-tab`} hidden={item.id !== tab}>
            {panel(item.id, profile, selection, revision, t)}
          </div>
        ))}
        <div className="server-page__capture" hidden={!capturing || !capture.visible}>
          <CapturePane capture={capture} onOpenStorage={onOpenStorage} t={t} />
        </div>
      </div>
    </section>
  );
}

function panel(tab: ServerTab, profile: SshProfileSummary, selection: BackupItems, revision: number, t: Translate): ReactNode {
  if (tab === "overview") return <ServerOverview profileId={profile.profileId} t={t} />;
  if (tab === "backups") return <RestorePanel profileId={profile.profileId} refreshKey={revision} t={t} />;
  if (tab === "history") return <ServerHistory profileId={profile.profileId} revision={revision} t={t} />;
  return <ExplorerTree profileId={profile.profileId} section={tab} items={selection.items} onTogglePath={selection.togglePath} onSetDocker={selection.setDocker} t={t} />;
}
