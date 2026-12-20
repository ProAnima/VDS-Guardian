import { act } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it, vi } from "vitest";
import type { AppSettingsView } from "./commands";
import { useSetupLanguage } from "./useAppSettings";

(globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const settings = (setupLanguage: string | null): AppSettingsView => ({
  statisticsEnabled: false, statisticsAsked: null, updatesAuto: true, updatesChannel: "stable", firstRunDone: false, tours: true,
  version: "0.1.0", build: "abc1234", os: "windows", arch: "x86_64", updatesAvailable: true, setupLanguage,
});

function Probe({ value, onLanguage }: { value: AppSettingsView | null; onLanguage: (language: string) => void }) {
  useSetupLanguage(value, onLanguage);
  return null;
}

describe("the installer's language (inst-handoff)", () => {
  it("is applied once, and only when it is one of the app's languages", async () => {
    const root = createRoot(document.createElement("div"));
    const onLanguage = vi.fn();
    const render = (value: AppSettingsView | null) => act(async () => root.render(<Probe value={value} onLanguage={onLanguage} />));
    await render(null);
    await render(settings(null));
    await render(settings("xx"));
    expect(onLanguage).not.toHaveBeenCalled();
    await render(settings("pt-BR"));
    await render(settings("pt-BR"));
    expect(onLanguage).toHaveBeenCalledTimes(1);
    expect(onLanguage).toHaveBeenCalledWith("pt-BR");
    await act(async () => root.unmount());
  });
});
