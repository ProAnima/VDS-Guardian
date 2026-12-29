import { useCallback, useEffect, useState } from "react";
import { localeIds, type LocaleId } from "../i18n";
import { checkForUpdate, getAppSettings, installUpdate, onInstallId, onUpdateAvailable, type AppSettingsView, type UpdateInfo } from "./commands";

/** The app's own settings (ADR 0025): read once, replaced by what each change returns. */
export function useAppSettings() {
  const [settings, setSettings] = useState<AppSettingsView | null>(null);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let live = true;
    getAppSettings().then((value) => { if (live) setSettings(value); }).catch(() => undefined);
    return () => { live = false; };
  }, []);
  useEffect(() => onInstallId((installId) => setSettings((current) => current && { ...current, installId })), []);
  const apply = useCallback(async (change: () => Promise<AppSettingsView>) => {
    try { setSettings(await change()); setFailed(false); return true; } catch { setFailed(true); return false; }
  }, []);
  return { settings, apply, failed };
}

export type AppSettingsState = ReturnType<typeof useAppSettings>;

/** The language picked in the installer, applied once (brand rule `inst-handoff`). */
export function useSetupLanguage(settings: AppSettingsView | null, setLanguage: (language: LocaleId) => void) {
  const language = settings?.setupLanguage;
  useEffect(() => {
    const picked = localeIds.find((id) => id === language);
    if (picked) setLanguage(picked);
  }, [language, setLanguage]);
}

export type UpdatePhase =
  | { phase: "idle" }
  | { phase: "checking" }
  | { phase: "current" }
  | { phase: "ready"; update: UpdateInfo }
  | { phase: "installing"; update: UpdateInfo }
  | { phase: "failed"; code: string; update?: UpdateInfo };

const codeOf = (error: unknown) => (typeof error === "object" && error && "code" in error && typeof error.code === "string" ? error.code : "update_check_failed");

/** A found update, from the daily check or a press of Check; installing restarts the app. */
export function useUpdate() {
  const [state, setState] = useState<UpdatePhase>({ phase: "idle" });
  useEffect(() => onUpdateAvailable((update) => setState({ phase: "ready", update })), []);
  const check = useCallback(async () => {
    setState({ phase: "checking" });
    try {
      const update = await checkForUpdate();
      setState(update ? { phase: "ready", update } : { phase: "current" });
    } catch (error) { setState({ phase: "failed", code: codeOf(error) }); }
  }, []);
  const install = useCallback(async (update: UpdateInfo) => {
    setState({ phase: "installing", update });
    try { await installUpdate(); } catch (error) { setState({ phase: "failed", code: codeOf(error), update }); }
  }, []);
  return { state, check, install };
}

export type UpdateState = ReturnType<typeof useUpdate>;
