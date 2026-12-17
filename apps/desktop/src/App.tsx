import { useState, type ReactNode } from "react";
import { AppHeader } from "./components/AppHeader";
import { AppSidebar } from "./components/AppSidebar";
import { CloseGuard } from "./components/CloseGuard";
import { RestorePanel } from "./components/RestorePanel";
import { ServersPanel } from "./components/ServersPanel";
import { ConsentPrompt } from "./components/settings/ConsentPrompt";
import { SettingsDrawer, type SettingsTarget } from "./components/settings/SettingsDrawer";
import { TooltipLayer } from "./components/TooltipLayer";
import { useAppSettings, useUpdate } from "./shared/useAppSettings";
import { usePreferences } from "./shared/usePreferences";

export type ViewId = "servers" | "restore";

const viewIds: ViewId[] = ["servers", "restore"];

/**
 * Views are mounted on their first visit and then kept (hidden) so a running backup or restore,
 * its Cancel button and the explorer state survive switching views. Every visit bumps the view's
 * refresh key so its data is re-read quietly when the operator comes back.
 */
function useViews() {
  const [view, setView] = useState<ViewId>("servers");
  const [visits, setVisits] = useState<Record<ViewId, number>>({ servers: 1, restore: 0 });
  const show = (next: ViewId) => { setView(next); setVisits((current) => ({ ...current, [next]: current[next] + 1 })); };
  return { view, visits, show };
}

export function App() {
  const preferences = usePreferences();
  const { t } = preferences;
  const { view, visits, show } = useViews();
  const app = useAppSettings();
  const update = useUpdate();
  const [settings, setSettings] = useState<{ target?: SettingsTarget }>();
  // Bumped whenever protection, storages or backups change, so every view re-reads them.
  const [revision, setRevision] = useState(0);
  const changed = () => setRevision((current) => current + 1);

  const content: Record<ViewId, () => ReactNode> = {
    servers: () => <ServersPanel refreshKey={visits.servers} revision={revision} onSealed={changed} onOpenSetup={(target) => setSettings({ target })} t={t} />,
    restore: () => <RestorePanel onManageBackups={() => setSettings({ target: "storage" })} onManageServers={() => show("servers")} refreshKey={visits.restore + revision} t={t} />,
  };

  return (
    <div className="app-frame">
      <AppSidebar t={t} activeView={view} onNavigate={show} settingsOpen={Boolean(settings)} onSettings={() => setSettings({})} />
      <div className="app-workspace">
        <AppHeader preferences={preferences} update={update} />
        {viewIds.filter((id) => visits[id] > 0).map((id) => (
          <div className="view-host" hidden={view !== id} key={id}>{content[id]()}</div>
        ))}
      </div>
      {settings && <SettingsDrawer target={settings.target} revision={revision} onChanged={changed} onClose={() => setSettings(undefined)} preferences={preferences} app={app} update={update} />}
      <ConsentPrompt app={app} t={t} />
      <CloseGuard t={t} />
      <TooltipLayer />
    </div>
  );
}
