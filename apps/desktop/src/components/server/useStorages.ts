import { useEffect, useState } from "react";
import { listRepositories, type RepositorySummary } from "../../shared/commands";

/** Storages a backup can be written to (recovery-ready), with the chosen one kept across reloads. */
export function useStorages(revision: number) {
  const [storages, setStorages] = useState<RepositorySummary[]>([]);
  const [storageId, setStorageId] = useState("");
  useEffect(() => {
    let active = true;
    listRepositories()
      .then((all) => {
        if (!active) return;
        const ready = all.filter((repository) => repository.recoveryReady);
        setStorages(ready);
        setStorageId((current) => (ready.some((item) => item.repositoryId === current) ? current : ready[0]?.repositoryId ?? ""));
      })
      .catch(() => { if (active) setStorages([]); });
    return () => { active = false; };
  }, [revision]);
  return { storages, storageId, setStorageId };
}
