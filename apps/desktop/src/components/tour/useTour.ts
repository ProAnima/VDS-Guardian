import { useCallback, useState } from "react";
import { finishFirstRun } from "../../shared/commands";
import type { AppSettingsState } from "../../shared/useAppSettings";

/**
 * The tour opens by itself until the first run is marked done, unless tours are turned off (`tours`),
 * and again from Settings on request. Closing it marks the first run done; if that cannot be saved
 * it still closes for this session.
 */
export function useTour(app: AppSettingsState) {
  const [state, setState] = useState<"auto" | "replay" | "closed">("auto");
  const firstRun = app.settings !== null && !app.settings.firstRunDone;
  const open = state === "replay" || (state === "auto" && firstRun && app.settings?.tours !== false);
  const { apply } = app;
  const finish = useCallback(() => {
    setState("closed");
    if (firstRun) void apply(finishFirstRun);
  }, [apply, firstRun]);
  const start = useCallback(() => setState("replay"), []);
  return { open, start, finish };
}
