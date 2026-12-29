import { useCallback, useEffect, useState } from "react";
import type { Translate } from "../../i18n";
import { getServerReport, type ServerReport } from "../../shared/commands";
import { loginProblemText } from "../../shared/login-problem";
import { useLatest } from "../../shared/useLatest";

/** A server's health report, read when the card opens and again on request; never stored. */
export function useServerReport(profileId: string, t: Translate) {
  const translate = useLatest(t);
  const [report, setReport] = useState<ServerReport>();
  const [failure, setFailure] = useState<string>();
  const [loading, setLoading] = useState(true);
  const [revision, setRevision] = useState(0);
  useEffect(() => {
    let active = true;
    setLoading(true); setFailure(undefined);
    getServerReport(profileId)
      .then((next) => { if (active) setReport(next); })
      .catch((error: unknown) => { if (active) setFailure(reportFailure(error, translate.current)); })
      .finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, [profileId, revision, translate]);
  const reload = useCallback(() => setRevision((current) => current + 1), []);
  return { report, failure, loading, reload };
}

function reportFailure(error: unknown, t: Translate): string {
  const code = typeof error === "object" && error !== null && "code" in error ? error.code : undefined;
  return loginProblemText(error, t) ?? t(code === "server_unreachable" ? "serverFailureTransport" : "reportFailed");
}
