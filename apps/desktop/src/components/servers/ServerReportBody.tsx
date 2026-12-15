import type { Translate } from "../../i18n";
import type { DockerReport, ServerReport } from "../../shared/commands";
import { tip } from "../../shared/tip";
import { Icon } from "../Icon";
import { kibSize, loadText, uptime, usageLevel } from "./report-format";

/** The facts of one report: system, resources, containers and failed services. */
export function ServerReportBody({ report, t }: { report: ServerReport; t: Translate }) {
  const { memory } = report;
  return (
    <>
      <section className="report__system">
        <strong>{report.os ?? report.kernel ?? "—"}</strong>
        {report.os && report.kernel && <small>{report.kernel}</small>}
        <div className="report__facts">
          {report.uptimeSeconds !== null && <span {...tip(t("reportUptime"))}><Icon name="clock" size={16} />{uptime(report.uptimeSeconds)}</span>}
          {report.load && <span {...tip(t("reportLoad"))}><Icon name="gauge" size={16} />{loadText(report.load)}</span>}
          {report.cpus !== null && <span {...tip(t("reportCpus"))}><Icon name="server-cog" size={16} />{report.cpus}</span>}
        </div>
      </section>
      <section className="report__meters">
        {memory && <Meter label={t("reportMemory")} used={memory.totalKib - memory.availableKib} total={memory.totalKib} />}
        {memory && memory.swapTotalKib > 0 && <Meter label={t("reportSwap")} used={memory.swapTotalKib - memory.swapFreeKib} total={memory.swapTotalKib} />}
        {report.disks.map((disk) => <Meter key={disk.mountPoint} label={disk.mountPoint} path used={disk.usedKib} total={disk.usedKib + disk.availableKib} />)}
      </section>
      <Containers docker={report.docker} t={t} />
      {report.failedUnits.length > 0 && (
        <section className="report__list" aria-label={t("reportFailedUnits")}>
          <h3>{t("reportFailedUnits")}</h3>
          <ul>{report.failedUnits.map((unit) => <li key={unit} data-health="unhealthy"><i /><code>{unit}</code></li>)}</ul>
        </section>
      )}
    </>
  );
}

function Meter({ label, used, total, path = false }: { label: string; used: number; total: number; path?: boolean }) {
  const percent = total > 0 ? Math.min(100, Math.round((used / total) * 100)) : 0;
  return (
    <div className="report-meter" data-level={usageLevel(used, total)}>
      {path ? <code>{label}</code> : <span>{label}</span>}
      <small>{kibSize(used)} / {kibSize(total)}</small>
      <div role="meter" aria-label={label} aria-valuemin={0} aria-valuemax={100} aria-valuenow={percent}><i style={{ inlineSize: `${percent}%` }} /></div>
    </div>
  );
}

function Containers({ docker, t }: { docker: DockerReport; t: Translate }) {
  if (docker.state !== "listed") return docker.state === "absent" ? null : <p className="report__note"><Icon name="container" size={16} />{t("reportDockerUnavailable")}</p>;
  if (docker.containers.length === 0) return null;
  return (
    <section className="report__list" aria-label={t("reportContainers")}>
      <h3>{t("reportContainers")}</h3>
      <ul>
        {docker.containers.map((container) => (
          <li key={container.name} data-state={container.state} data-health={container.health}>
            <i /><span>{container.name}</span><small>{container.status}</small>
          </li>
        ))}
      </ul>
    </section>
  );
}
