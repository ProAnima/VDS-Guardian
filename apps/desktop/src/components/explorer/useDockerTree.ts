import { useCallback, useEffect, useRef, useState } from "react";
import { hasTauriRuntime, listDockerContainers } from "../../shared/commands";
import { buildDockerModel, type DockerModel } from "./docker-model";

export type DockerStatus = "idle" | "loading" | "ready" | "unavailable";

const emptyModel: DockerModel = { projects: [], standalone: [] };

/**
 * Reads the Docker inventory as soon as a server is chosen. With `openProjects` (the Docker tab)
 * every Compose application starts open, so its containers are visible at once.
 */
export function useDockerTree(profileId: string, openProjects = false) {
  const [status, setStatus] = useState<DockerStatus>("idle");
  const [problem, setProblem] = useState<unknown>();
  const [model, setModel] = useState<DockerModel>(emptyModel);
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(new Set());
  const epoch = useRef(0);
  const load = useCallback(async () => {
    if (!profileId || !hasTauriRuntime()) return;
    const current = epoch.current;
    setStatus("loading");
    try {
      const containers = await listDockerContainers(profileId);
      if (current !== epoch.current) return;
      const next = buildDockerModel(containers);
      setModel(next); setStatus("ready");
      if (openProjects) setExpanded((all) => new Set([...all, ...next.projects.map((project) => `project:${project.id}`)]));
    } catch (error) {
      if (current === epoch.current) { setProblem(error); setStatus("unavailable"); }
    }
  }, [profileId, openProjects]);
  useEffect(() => {
    epoch.current += 1;
    setModel(emptyModel); setExpanded(new Set()); setStatus("idle");
    void load();
  }, [load]);
  const toggle = (id: string) => setExpanded((current) => { const next = new Set(current); if (!next.delete(id)) next.add(id); return next; });
  return { status, problem, model, expanded, toggle, reload: load };
}

export type DockerTree = ReturnType<typeof useDockerTree>;
