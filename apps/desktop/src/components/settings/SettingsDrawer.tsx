import { useEffect, useRef, useState, type ReactNode } from "react";
import type { MessageKey } from "../../i18n/messages-primary";
import type { CommonKey } from "../../i18n/common";
import type { AppSettingsState, UpdateState } from "../../shared/useAppSettings";
import type { Preferences } from "../../shared/usePreferences";
import { tip } from "../../shared/tip";
import { Icon, type IconName } from "../Icon";
import { ModalDrawer } from "../ModalDrawer";
import { RecoveryBundlePanel } from "../RecoveryBundlePanel";
import { RecoveryImportPanel } from "../RecoveryImportPanel";
import { RepositoryPanel } from "../RepositoryPanel";
import { SigningIdentityPanel } from "../SigningIdentityPanel";
import { AboutSection } from "./AboutSection";
import { AssistantsSection } from "./AssistantsSection";
import { GeneralSection } from "./GeneralSection";
import { PrivacySection, UpdatesSection } from "./UpdatesSection";

export type SettingsSection = "general" | "backups" | "assistants" | "updates" | "privacy" | "about";
export type SettingsTarget = "protection" | "storage" | SettingsSection;

/** The studio's order: General, product sections, Updates, Privacy, About. */
const sections: { id: SettingsSection; icon: IconName; label: MessageKey | CommonKey }[] = [
  { id: "general", icon: "settings", label: "settings.section.general" },
  { id: "backups", icon: "shield-check", label: "navBackups" },
  { id: "assistants", icon: "cable", label: "settingsAssistants" },
  { id: "updates", icon: "circle-arrow-up", label: "settings.section.updates" },
  { id: "privacy", icon: "eye-off", label: "settings.section.privacy" },
  { id: "about", icon: "info", label: "settings.section.about" },
];

const sectionOf = (target?: SettingsTarget): SettingsSection => (target === "protection" || target === "storage" || !target ? (target ? "backups" : "general") : target);

interface SettingsDrawerProps {
  target?: SettingsTarget;
  revision: number;
  onChanged: () => void;
  onClose: () => void;
  preferences: Preferences;
  app: AppSettingsState;
  update: UpdateState;
  onTour: () => void;
}

export function SettingsDrawer({ target, revision, onChanged, onClose, preferences, app, update, onTour }: SettingsDrawerProps) {
  const { t } = preferences;
  const [section, setSection] = useState(() => sectionOf(target));
  useEffect(() => setSection(sectionOf(target)), [target]);
  const content: Record<SettingsSection, () => ReactNode> = {
    general: () => <GeneralSection preferences={preferences} app={app} onTour={onTour} />,
    backups: () => <BackupsSection target={target} revision={revision} onChanged={onChanged} preferences={preferences} />,
    assistants: () => <AssistantsSection t={t} />,
    updates: () => <UpdatesSection app={app} update={update} t={t} />,
    privacy: () => <PrivacySection app={app} t={t} />,
    about: () => <AboutSection settings={app.settings} locale={preferences.locale} t={t} />,
  };
  const label = sections.find(({ id }) => id === section)?.label ?? "settings.title";
  return (
    <ModalDrawer title={t("settings.title")} icon="settings-2" onClose={onClose} t={t}>
      <nav className="settings-nav segmented" aria-label={t("settings.title")}>
        {sections.map(({ id, icon, label }) => (
          <button key={id} type="button" aria-current={id === section ? "page" : undefined} data-active={id === section || undefined} onClick={() => setSection(id)} {...tip(t(label))}>
            <Icon name={icon} size={16} label={t(label)} />
          </button>
        ))}
      </nav>
      <div className="drawer__content">
        <h2 className="settings-title">{t(label)}</h2>
        {content[section]()}
      </div>
    </ModalDrawer>
  );
}

interface BackupsProps { target?: SettingsTarget; revision: number; onChanged: () => void; preferences: Preferences }

/** Backup protection, storages and the recovery bundle: set up once for all servers. */
function BackupsSection({ target, revision, onChanged, preferences: { t } }: BackupsProps) {
  const protectionRef = useRef<HTMLDivElement>(null);
  const storageRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const frame = requestAnimationFrame(() => (target === "storage" ? storageRef : protectionRef).current?.scrollIntoView({ block: "start" }));
    return () => cancelAnimationFrame(frame);
  }, [target]);
  return (
    <>
      <div ref={protectionRef}><SigningIdentityPanel onIdentityChanged={onChanged} t={t} /></div>
      <div ref={storageRef}><RepositoryPanel onRepositoriesChanged={onChanged} t={t} /></div>
      <details className="drawer__more">
        <summary><Icon name="key-round" size={16} />{t("recoveryExportEyebrow")}</summary>
        <RecoveryBundlePanel resourcesRevision={revision} t={t} />
        <RecoveryImportPanel onRepositoriesChanged={onChanged} t={t} />
      </details>
    </>
  );
}
