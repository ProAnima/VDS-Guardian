import { useState } from "react";
import type { Translate } from "../i18n";
import type { SshProfileSummary } from "../shared/commands";
import type { ServerTab } from "./server/server-tabs";
import { ServerWorkspace } from "./server/ServerWorkspace";
import type { SettingsTarget } from "./settings/SettingsDrawer";
import { SshProfilePanel } from "./SshProfilePanel";

interface ServersPanelProps {
  onOpenSetup: (target: SettingsTarget) => void;
  /** Bumped when storages, protection or backups change. */
  revision: number;
  onSealed: () => void;
  refreshKey?: number;
  t: Translate;
}

interface OpenedServer { profile: SshProfileSummary; tab: ServerTab; request: number }

/**
 * The server list, and each opened server's page. A page stays mounted (hidden) once opened, so a
 * running backup, its Cancel and the explorer state survive going back to the list.
 */
export function ServersPanel({ onOpenSetup, revision, onSealed, refreshKey = 0, t }: ServersPanelProps) {
  const [pages, setPages] = useState<ReadonlyMap<string, OpenedServer>>(new Map());
  const [current, setCurrent] = useState<string>();
  const open = (profile: SshProfileSummary, tab: ServerTab) => {
    setPages((all) => new Map(all).set(profile.profileId, { profile, tab, request: (all.get(profile.profileId)?.request ?? 0) + 1 }));
    setCurrent(profile.profileId);
  };
  const forget = (profiles: SshProfileSummary[]) => setPages((all) => new Map([...all].filter(([id]) => profiles.some((item) => item.profileId === id))));
  return (
    <main className="view view--servers">
      <div className="servers-host" hidden={current !== undefined}>
        <SshProfilePanel
          onProfilesChanged={() => undefined} onProfiles={forget} onOpen={(profile) => open(profile, "overview")} onBackup={(profile) => open(profile, "files")}
          onOpenSetup={onOpenSetup} refreshKey={refreshKey + revision} t={t}
        />
      </div>
      {[...pages.values()].map((page) => (
        <div className="servers-host" key={page.profile.profileId} hidden={current !== page.profile.profileId}>
          <ServerWorkspace
            profile={page.profile} tab={page.tab} request={page.request} revision={revision + refreshKey}
            onBack={() => setCurrent(undefined)} onOpenStorage={() => onOpenSetup("storage")} onSealed={onSealed} t={t}
          />
        </div>
      ))}
    </main>
  );
}
