import type { Translate } from "../i18n";
import type { FoundationStatus } from "../shared/commands";
import { evaluateOverviewReadiness, evaluateSetupReadiness, type SetupStatusItem } from "./setup-readiness";
import { useSetupStatus } from "./use-setup-status";
import { WorkCore } from "./WorkCore";
import { Icon, type IconName } from "./Icon";

interface DashboardProps {
  status: FoundationStatus;
  t: Translate;
  onAddServer: () => void;
  onRunBackup: () => void;
  onRestore: () => void;
  onOpenSetup?: (target: "protection" | "storage") => void;
  refreshKey?: number;
}

const targetIcon: Record<SetupStatusItem["target"], IconName> = { protection: "key-round", storage: "archive", servers: "server" };

export function Dashboard(props: DashboardProps) {
  const { status, t } = props;
  const setup = useSetupStatus(props.refreshKey ?? 0, t);
  const items = setup.resources ? evaluateSetupReadiness(setup.resources, t) : [];
  const verdict = evaluateOverviewReadiness({ resources: setup.resources, failureCount: setup.failures.length, loading: setup.loading }, t);
  return (
    <main className="view overview">
      <SafetyStatus locked={!status.liveOperationsEnabled} verdict={verdict} t={t} />
      <section className="overview__readiness" aria-label={verdict.title}>
        {items.map((item) => <ReadinessTile key={item.target} item={item} props={props} />)}
      </section>
      <section className="overview__actions" aria-label={t("dashboardStartTitle")}>
        <ActionTile icon="server" label={t("navServers")} onClick={props.onAddServer} />
        <ActionTile icon="archive" label={t("navBackups")} onClick={props.onRunBackup} primary />
        <ActionTile icon="rotate-ccw" label={t("navRestore")} onClick={props.onRestore} />
      </section>
    </main>
  );
}

function SafetyStatus({ locked, verdict, t }: { locked: boolean; verdict: ReturnType<typeof evaluateOverviewReadiness>; t: Translate }) {
  const state = locked ? "locked" : verdict.state;
  const statusIcon = ({ locked: "lock-keyhole", ready: "shield-check", attention: "circle-exclamation-point", loading: undefined } as const)[state];
  return (
    <aside className="overview-status" data-ready={state === "ready" || undefined} data-state={state} aria-live="polite" data-tip={locked ? t("lockedBody") : verdict.body} data-tip-side="start">
      {statusIcon ? <Icon name={statusIcon} size={20} /> : <WorkCore size={20} />}
      <strong>{locked ? t("lockedTitle") : verdict.title}</strong>
    </aside>
  );
}

function ReadinessTile({ item, props }: { item: SetupStatusItem; props: DashboardProps }) {
  const ready = item.readiness === "ready";
  const open = () => {
    if (item.target === "servers") props.onAddServer();
    else if (props.onOpenSetup) props.onOpenSetup(item.target);
    else props.onRunBackup();
  };
  return (
    <button className="readiness-tile" type="button" data-ready={ready || undefined} data-tip={item.detail} data-tip-side="start" onClick={open}>
      <span className="readiness-tile__icon"><Icon name={targetIcon[item.target]} size={16} /></span>
      <strong>{item.label}</strong>
      {ready ? <Icon name="circle-check" size={16} /> : <Icon name="circle-exclamation-point" size={16} />}
    </button>
  );
}

function ActionTile({ icon, label, onClick, primary }: { icon: IconName; label: string; onClick: () => void; primary?: boolean }) {
  return (
    <button className="action-tile" type="button" data-primary={primary || undefined} onClick={onClick}>
      <Icon name={icon} size={24} />
      <strong>{label}</strong>
    </button>
  );
}
