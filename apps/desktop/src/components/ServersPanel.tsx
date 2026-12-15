import type { Translate } from "../i18n";
import { SshProfilePanel } from "./SshProfilePanel";

interface ServersPanelProps {
  onBackup: (profileId: string) => void;
  onOpenSetup: (target: "protection" | "storage") => void;
  refreshKey?: number;
  t: Translate;
}

export function ServersPanel({ onBackup, onOpenSetup, refreshKey = 0, t }: ServersPanelProps) {
  return <main className="view"><SshProfilePanel onProfilesChanged={() => undefined} onBackup={onBackup} onOpenSetup={onOpenSetup} refreshKey={refreshKey} t={t} /></main>;
}
