import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AppSettingsView } from "../../shared/commands";
import { useAppSettings } from "../../shared/useAppSettings";
import { PrivacySection } from "./UpdatesSection";

(globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const commands = vi.hoisted(() => ({ getAppSettings: vi.fn(), setStatistics: vi.fn(), closePreviousInstallId: vi.fn(), onInstallId: vi.fn() }));
vi.mock("../../shared/commands", async (importOriginal) => ({ ...await importOriginal<typeof import("../../shared/commands")>(), ...commands }));

const FIRST = "6f1c2f0e-3a67-4d53-9a3c-0d8a4f5e7b21";
const SECOND = "0b9f6c1d-52aa-4e0e-8c1f-7a2d3e4f5a6b";
const THIRD = "c3d2e1f0-1a2b-4c3d-8e4f-5a6b7c8d9e0f";
const settings = (change: Partial<AppSettingsView>): AppSettingsView => ({
  statisticsEnabled: false, statisticsAsked: "2026-12-29T10:00:00Z", updatesAuto: true, updatesChannel: "stable", firstRunDone: true, tours: true,
  version: "0.1.0", build: "abc1234", os: "windows", arch: "x86_64", updatesAvailable: true, installId: FIRST, previousInstallId: null, ...change,
});

function Privacy() {
  return <PrivacySection app={useAppSettings()} t={(key) => key} />;
}

describe("install number in Privacy (stat-number, stat-number-old)", () => {
  let container: HTMLDivElement;
  let root: Root;
  const open = async (view: AppSettingsView) => { commands.getAppSettings.mockResolvedValue(view); await act(async () => root.render(<Privacy />)); };
  const numbers = () => [...container.querySelectorAll("bdi")].map((item) => item.textContent);
  const text = () => container.querySelector('[role="status"]')?.textContent ?? "";
  const copy = () => [...container.querySelectorAll("button")].find((item) => item.textContent === "action.copy");
  const close = () => container.querySelector<HTMLButtonElement>('[aria-label="action.close"]');
  const flip = () => act(async () => container.querySelector<HTMLInputElement>('input[type="checkbox"]')?.click());
  beforeEach(() => {
    container = document.createElement("div"); document.body.append(container); root = createRoot(container);
    commands.onInstallId.mockReturnValue(() => undefined);
  });
  afterEach(async () => { await act(async () => root.unmount()); container.remove(); vi.clearAllMocks(); vi.unstubAllGlobals(); });

  it("shows the whole number with statistics off too, and no row without a number", async () => {
    await open(settings({}));
    expect(numbers()).toEqual([FIRST]);
    expect(container.querySelector("bdi")?.dir).toBe("ltr");
    expect(text()).toContain("settings.install_id.label");
    expect(text()).toContain("settings.install_id.hint");
    expect(close()).toBeNull();
    await act(async () => root.unmount());
    root = createRoot(container);
    await open(settings({ installId: null }));
    expect(numbers()).toEqual([]);
    expect(copy()).toBeUndefined();
  });

  it("shows the number as soon as the first update check makes it", async () => {
    await open(settings({ installId: null }));
    await act(async () => commands.onInstallId.mock.calls[0]?.[0](FIRST));
    expect(numbers()).toEqual([FIRST]);
  });

  it("puts the previous number in the row's place when statistics go off, until it is closed", async () => {
    await open(settings({ statisticsEnabled: true }));
    commands.setStatistics.mockResolvedValue(settings({ installId: SECOND, previousInstallId: FIRST }));
    await flip();
    expect(commands.setStatistics).toHaveBeenCalledWith(false);
    expect(numbers()).toEqual([FIRST]);
    expect(text()).toContain("settings.install_id.old");
    expect(text()).toContain("settings.install_id.old_hint");
    expect(text()).not.toContain("settings.install_id.label");
    commands.closePreviousInstallId.mockResolvedValue(settings({ installId: SECOND }));
    await act(async () => close()?.click());
    expect(commands.closePreviousInstallId).toHaveBeenCalledWith(FIRST);
    expect(numbers()).toEqual([SECOND]);
    expect(document.activeElement).toBe(copy());
  });

  it("shows no message when the number did not change", async () => {
    await open(settings({ statisticsEnabled: true }));
    commands.setStatistics.mockResolvedValue(settings({}));
    await flip();
    expect(numbers()).toEqual([FIRST]);
    expect(close()).toBeNull();
  });

  it("shows the message for a tick taken off in the installer, and the earlier number after the later", async () => {
    await open(settings({ installId: THIRD, previousInstallId: SECOND }));
    expect(numbers()).toEqual([SECOND]);
    commands.closePreviousInstallId.mockResolvedValue(settings({ installId: THIRD, previousInstallId: FIRST }));
    await act(async () => close()?.click());
    expect(numbers()).toEqual([FIRST]);
    expect(document.activeElement).toBe(copy());
  });

  it("copies the number shown and says so", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    vi.stubGlobal("navigator", { clipboard: { writeText } });
    await open(settings({ installId: SECOND, previousInstallId: FIRST }));
    const button = copy();
    expect(container.querySelector(`[id="${button?.getAttribute("aria-describedby")}"]`)?.textContent).toBe("settings.install_id.old");
    await act(async () => button?.click());
    expect(writeText).toHaveBeenCalledWith(FIRST);
    expect(button?.textContent).toBe("settings.install_id.copied");
  });
});
