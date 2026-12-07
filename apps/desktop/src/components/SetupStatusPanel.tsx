import { evaluateSetupReadiness, type SetupStatusItem } from "./setup-readiness";
import { useSetupStatus } from "./use-setup-status";
import type { Translate } from "../i18n";
import { tip } from "../shared/tip";
import { WorkCore } from "./WorkCore";
import { Icon } from "./Icon";

interface SetupStatusPanelProps {
  onManageServers?: () => void;
  onOpenSettings?: (target: "protection" | "storage") => void;
  resourcesRevision: number;
  t: Translate;
}

export function SetupStatusPanel({ onManageServers, onOpenSettings, resourcesRevision, t }: SetupStatusPanelProps) {
  const model = useSetupStatus(resourcesRevision, t);
  const items = model.resources ? evaluateSetupReadiness(model.resources, t) : [];
  const ready = items.length > 0 && items.every((item) => item.readiness === "ready");
  return <section className="setup-status" aria-labelledby="setup-status-title">
    <header><h2 id="setup-status-title">{ready && <Icon name="circle-check" size={16} />}{t(ready ? "backupReadyTitle" : "backupChecklistTitle")}</h2><button className="text-button" disabled={model.loading} onClick={model.reload} type="button" {...tip(t("readinessRefresh"))}>{model.loading ? <WorkCore size={16} /> : <Icon name="refresh-cw" size={16} />}</button></header>
    {model.loading && !model.resources && <p className="setup-status__loading"><WorkCore size={16} />{t("readinessLoading")}</p>}
    {!ready && items.length > 0 && <div className="setup-status__items">{items.map((item) => <StatusItem key={item.label} item={item} onClick={statusAction(item, onManageServers, onOpenSettings)} />)}</div>}
    {model.failures.length > 0 && <div className="setup-status__failures" role="alert">{model.failures.map((failure) => <p key={failure.label}><Icon name="circle-exclamation-point" size={16} /><span>{t("readinessFailurePrefix")} <strong>{failure.label}</strong>: {failure.detail}</span></p>)}</div>}
  </section>;
}

function StatusItem({ item, onClick }: { item: SetupStatusItem; onClick?: () => void }) {
  if (item.readiness === "ready") return <div data-ready><Icon name="circle-check" size={16} /><div><strong>{item.label}</strong><span>{item.detail}</span></div></div>;
  return <button type="button" disabled={!onClick} onClick={onClick}><Icon name="circle-exclamation-point" size={16} /><span><strong>{item.label}</strong><small>{item.detail}</small></span><Icon name="arrow-up-right" size={16} /></button>;
}

function statusAction(item: SetupStatusItem, servers?: () => void, settings?: (target: "protection" | "storage") => void): (() => void) | undefined {
  if (item.target === "servers") return servers;
  const target = item.target;
  return settings ? () => settings(target) : undefined;
}
