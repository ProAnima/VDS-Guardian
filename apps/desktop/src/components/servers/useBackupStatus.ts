import { useCallback, useEffect, useState } from "react";
import { getBackupStatus, listRepositories, type FleetBackupStatus } from "../../shared/commands";

/**
 * Every server's backup status, read from the repositories (no server is contacted), and the
 * names of registered storages that could not be read. A failure leaves the server list usable;
 * the status columns then stay empty.
 */
export function useBackupStatus(refreshKey: number) {
  const [status, setStatus] = useState<FleetBackupStatus>();
  const [unavailable, setUnavailable] = useState<string[]>([]);
  const [loading, setLoading] = useState(true);
  const [revision, setRevision] = useState(0);
  useEffect(() => {
    let active = true;
    setLoading(true);
    Promise.all([getBackupStatus(), listRepositories()])
      .then(([next, repositories]) => {
        if (!active) return;
        const label = new Map(repositories.map((repository) => [repository.repositoryId, repository.label]));
        setStatus(next);
        setUnavailable(next.repositories.filter((repository) => !repository.available).map((repository) => label.get(repository.repositoryId) ?? repository.repositoryId));
      })
      .catch(() => { if (active) { setStatus(undefined); setUnavailable([]); } })
      .finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, [refreshKey, revision]);
  const reload = useCallback(() => setRevision((current) => current + 1), []);
  return { status, unavailable, loading, reload };
}
