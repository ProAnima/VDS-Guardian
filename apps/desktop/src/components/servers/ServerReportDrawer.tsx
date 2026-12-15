import type { Translate } from "../../i18n";
import type { SshProfileSummary } from "../../shared/commands";
import { tip } from "../../shared/tip";
import { ModalDrawer } from "../ModalDrawer";
import { WorkCore } from "../WorkCore";
import { Icon } from "../Icon";
import { exactTime, relativeTime } from "./backup-status";
import { ServerReportBody } from "./ServerReportBody";
import { useServerReport } from "./useServerReport";

/** A server's card: its health, read from the server when opened and on request. */
export function ServerReportDrawer({ profile, onClose, t }: { profile: SshProfileSummary; onClose: () => void; t: Translate }) {
  const { report, failure, loading, reload } = useServerReport(profile.profileId, t);
  return (
    <ModalDrawer title={profile.label} icon="server" onClose={onClose} t={t}>
      <div className="report">
        <div className="report__bar">
          <code>{profile.user}@{profile.host}:{profile.port}</code>
          {report && <small {...tip(exactTime(report.checkedAt))}>{relativeTime(report.checkedAt)}</small>}
          <button className="icon-button" type="button" disabled={loading} onClick={reload} {...tip(t("reportRefresh"))}>
            {loading ? <WorkCore size={16} /> : <Icon name="refresh-cw" size={16} />}
          </button>
        </div>
        {failure && <p className="servers-view__error" role="alert"><Icon name="circle-exclamation-point" size={16} />{failure}</p>}
        {report ? <ServerReportBody report={report} t={t} /> : loading && <div className="report__loading"><WorkCore size={24} /></div>}
      </div>
    </ModalDrawer>
  );
}
