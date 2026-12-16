import { useEffect, useRef } from "react";
import type { Translate } from "../i18n";
import { ModalDrawer } from "./ModalDrawer";
import { RecoveryBundlePanel } from "./RecoveryBundlePanel";
import { RecoveryImportPanel } from "./RecoveryImportPanel";
import { RepositoryPanel } from "./RepositoryPanel";
import { SigningIdentityPanel } from "./SigningIdentityPanel";
import { Icon } from "./Icon";

export type SettingsTarget = "protection" | "storage";

interface SettingsDrawerProps {
  target?: SettingsTarget;
  revision: number;
  onChanged: () => void;
  onClose: () => void;
  t: Translate;
}

/** Backup protection, storages and the recovery bundle: everything set up once for all servers. */
export function SettingsDrawer({ target, revision, onChanged, onClose, t }: SettingsDrawerProps) {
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
