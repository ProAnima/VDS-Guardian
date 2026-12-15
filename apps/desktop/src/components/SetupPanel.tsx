import { useEffect, useRef, useState } from "react";
import type { Translate } from "../i18n";
import { tip } from "../shared/tip";
import { BackupWorkspace } from "./backup/BackupWorkspace";
import { ModalDrawer } from "./ModalDrawer";
import { RecoveryBundlePanel } from "./RecoveryBundlePanel";
import { RecoveryImportPanel } from "./RecoveryImportPanel";
import { RepositoryPanel } from "./RepositoryPanel";
import { SetupStatusPanel } from "./SetupStatusPanel";
import { SigningIdentityPanel } from "./SigningIdentityPanel";
import { Icon } from "./Icon";

interface SetupPanelProps {
  onManageServers: () => void;
  /** Opens the settings drawer on this section right away (from an Overview readiness tile). */
  initialTarget?: "protection" | "storage";
  /** The server to back up, chosen on the Servers view; it is selected on every visit that names it. */
  profileId?: string;
  /** Changes on every visit to the view; used to refresh quietly and honour a new target. */
  refreshKey?: number;
  t: Translate;
}

type SettingsTarget = "protection" | "storage";

export function SetupPanel({ onManageServers, initialTarget, profileId, refreshKey = 0, t }: SetupPanelProps) {
  const [resourcesRevision, setResourcesRevision] = useState(0);
  const [settings, setSettings] = useState<{ open: boolean; target?: SettingsTarget }>({ open: Boolean(initialTarget), target: initialTarget });
  const resourcesChanged = () => setResourcesRevision((current) => current + 1);
  useEffect(() => { if (initialTarget) setSettings({ open: true, target: initialTarget }); }, [initialTarget, refreshKey]);
  const openSettings = (target?: SettingsTarget) => setSettings({ open: true, target });
  const closeSettings = () => setSettings({ open: false });
  return (
    <main className="view view--backup">
      <BackupWorkspace
        onPlansChanged={resourcesChanged} resourcesRevision={resourcesRevision + refreshKey} profileId={profileId} profileRequest={refreshKey} t={t}
        toolbarEnd={<button className="icon-button icon-button--large" type="button" data-active={settings.open || undefined} onClick={() => (settings.open ? closeSettings() : openSettings())} {...tip(t("backupSettingsTitle"))}><Icon name="settings-2" size={20} /></button>}
        notReady={<SetupStatusPanel onManageServers={onManageServers} onOpenSettings={openSettings} resourcesRevision={resourcesRevision + refreshKey} t={t} />}
      />
      {settings.open && <SettingsDrawer target={settings.target} onClose={closeSettings} onChanged={resourcesChanged} revision={resourcesRevision} t={t} />}
    </main>
  );
}

interface SettingsDrawerProps {
  target?: SettingsTarget;
  revision: number;
  onChanged: () => void;
  onClose: () => void;
  t: Translate;
}

function SettingsDrawer({ target, revision, onChanged, onClose, t }: SettingsDrawerProps) {
  const protectionRef = useRef<HTMLDivElement>(null);
  const storageRef = useRef<HTMLDivElement>(null);
  // Scroll only when the requested section changes, not on every re-render of the drawer.
  useEffect(() => {
    const frame = requestAnimationFrame(() => (target === "storage" ? storageRef : protectionRef).current?.scrollIntoView({ block: "start" }));
    return () => cancelAnimationFrame(frame);
  }, [target]);
  return (
    <ModalDrawer title={t("backupSettingsTitle")} icon="settings-2" onClose={onClose} t={t}>
      <div className="drawer__content">
        <div ref={protectionRef}><SigningIdentityPanel onIdentityChanged={onChanged} t={t} /></div>
        <div ref={storageRef}><RepositoryPanel onRepositoriesChanged={onChanged} t={t} /></div>
        <details className="drawer__more">
          <summary><Icon name="key-round" size={16} />{t("recoveryExportEyebrow")}</summary>
          <RecoveryBundlePanel resourcesRevision={revision} t={t} />
          <RecoveryImportPanel onRepositoriesChanged={onChanged} t={t} />
        </details>
      </div>
    </ModalDrawer>
  );
}
