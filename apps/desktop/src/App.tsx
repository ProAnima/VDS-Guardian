import { useCallback, useEffect, useState, type ReactNode } from "react";
import { AppHeader } from "./components/AppHeader";
import { AppSidebar } from "./components/AppSidebar";
import { CloseGuard } from "./components/CloseGuard";
import { RestorePanel } from "./components/RestorePanel";
import { ServersPanel } from "./components/ServersPanel";
import { SettingsDrawer, type SettingsTarget } from "./components/settings/SettingsDrawer";
import { TooltipLayer } from "./components/TooltipLayer";
import { FirstRunTour } from "./components/tour/FirstRunTour";
import { useTour } from "./components/tour/useTour";
import { useAppSettings, useSetupLanguage, useUpdate } from "./shared/useAppSettings";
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

/** Ctrl+, (Cmd+, on macOS) opens Settings (studio standard `set-shortcut`). */
function useSettingsShortcut(open: () => void) {
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      // By the key or its place, so it also works on layouts where that key types another letter.
      if ((event.key !== "," && event.code !== "Comma") || !(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
      event.preventDefault(); open();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open]);
}

export function App() {
  const preferences = usePreferences();
  const { t } = preferences;
  const { view, visits, show } = useViews();
  const app = useAppSettings();
  useSetupLanguage(app.settings, preferences.setLanguage);
  const update = useUpdate();
  const tour = useTour(app);
  const [settings, setSettings] = useState<{ target?: SettingsTarget }>();
  useSettingsShortcut(useCallback(() => { if (!tour.open) setSettings((current) => current ?? {}); }, [tour.open]));
  const replayTour = () => { setSettings(undefined); show("servers"); tour.start(); };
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
      {settings && <SettingsDrawer target={settings.target} revision={revision} onChanged={changed} onClose={() => setSettings(undefined)} preferences={preferences} app={app} update={update} onTour={replayTour} />}
      {tour.open && <FirstRunTour app={app} t={t} onFinish={tour.finish} />}
      <CloseGuard t={t} />
      <TooltipLayer />
    </div>
  );
}
