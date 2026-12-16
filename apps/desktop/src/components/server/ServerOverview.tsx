import type { Translate } from "../../i18n";
import { tip } from "../../shared/tip";
import { exactTime, relativeTime } from "../servers/backup-status";
import { ServerReportBody } from "../servers/ServerReportBody";
import { useServerReport } from "../servers/useServerReport";
import { WorkCore } from "../WorkCore";
import { Icon } from "../Icon";

/** The server's health (ADR 0020), read from the server when the tab first opens and on request. */
export function ServerOverview({ profileId, t }: { profileId: string; t: Translate }) {
  const { report, failure, loading, reload } = useServerReport(profileId, t);
  return (
    <div className="report">
      <div className="report__bar">
        {report && <small {...tip(exactTime(report.checkedAt))}>{relativeTime(report.checkedAt)}</small>}
        <button className="icon-button" type="button" disabled={loading} onClick={reload} {...tip(t("reportRefresh"))}>
          {loading ? <WorkCore size={16} /> : <Icon name="refresh-cw" size={16} />}
        </button>
      </div>
      {failure && <p className="servers-view__error" role="alert"><Icon name="circle-exclamation-point" size={16} />{failure}</p>}
      {report ? <ServerReportBody report={report} t={t} /> : loading && <div className="report__loading"><WorkCore size={24} /></div>}
    </div>
  );
}
