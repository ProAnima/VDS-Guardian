import type { Translate } from "../i18n";
import { evaluateSetupReadiness, type SetupStatusItem } from "./setup-readiness";
import { useSetupStatus } from "./use-setup-status";
import { Icon, type IconName } from "./Icon";

const targetIcon: Record<SetupStatusItem["target"], IconName> = { protection: "key-round", storage: "archive", servers: "server" };

/** Only the setup steps that are still open; nothing once everything is ready. */
export function ReadinessStrip({ refreshKey, onOpen, t }: { refreshKey: number; onOpen: (target: SetupStatusItem["target"]) => void; t: Translate }) {
  const setup = useSetupStatus(refreshKey, t);
  const open = setup.resources ? evaluateSetupReadiness(setup.resources, t).filter((item) => item.readiness !== "ready") : [];
  if (open.length === 0) return null;
  return (
    <section className="readiness-strip" data-tour="readiness" aria-label={t("backupChecklistTitle")}>
      {open.map((item) => (
        <button key={item.target} className="readiness-tile" type="button" data-tip={item.detail} data-tip-side="start" onClick={() => onOpen(item.target)}>
          <span className="readiness-tile__icon"><Icon name={targetIcon[item.target]} size={16} /></span>
          <strong>{item.label}</strong>
          <Icon name="circle-exclamation-point" size={16} />
        </button>
      ))}
    </section>
  );
}
