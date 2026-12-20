import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AppSettingsView } from "../../shared/commands";
import type { AppSettingsState } from "../../shared/useAppSettings";
import { FirstRunTour } from "./FirstRunTour";
import { tourSteps } from "./tour-steps";

(globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const commands = vi.hoisted(() => ({ setStatistics: vi.fn() }));
vi.mock("../../shared/commands", async (importOriginal) => ({ ...await importOriginal<typeof import("../../shared/commands")>(), ...commands }));

const settings = (statisticsAsked: string | null): AppSettingsView => ({
  statisticsEnabled: false, statisticsAsked, updatesAuto: true, updatesChannel: "stable", firstRunDone: false, tours: true,
  version: "0.1.0", build: "abc1234", os: "windows", arch: "x86_64", updatesAvailable: true,
});

describe("first-run tour (set-first-run, stat-consent)", () => {
  let container: HTMLDivElement;
  let root: Root;
  const onFinish = vi.fn();
  const apply = vi.fn(async (change: () => Promise<AppSettingsView>) => { await change(); return true; });
  const render = async (asked: string | null) => {
    const app: AppSettingsState = { settings: settings(asked), apply, failed: false };
    await act(async () => root.render(<FirstRunTour app={app} t={(key) => key} onFinish={onFinish} />));
  };
  const button = (text: string) => [...container.querySelectorAll("button")].find((item) => item.textContent === text);
  const title = () => container.querySelector("#tour-title")?.textContent;
  beforeEach(() => { container = document.createElement("div"); document.body.append(container); root = createRoot(container); });
  afterEach(async () => { await act(async () => root.unmount()); container.remove(); vi.clearAllMocks(); });

  it("walks one step per part of the window and ends with the statistics question", async () => {
    await render(null);
    expect(tourSteps.length).toBeGreaterThanOrEqual(6);
    expect(container.querySelector("dialog")?.open).toBe(true);
    for (const step of tourSteps) {
      expect(title()).toBe(step.title);
      expect(button("tour.skip")).toBeDefined();
      await act(async () => button("tour.next")?.click());
    }
    expect(title()).toBe("consent.title");
    expect(button("tour.skip")).toBeDefined();
    expect(commands.setStatistics).not.toHaveBeenCalled();
    await act(async () => button("consent.yes")?.click());
    expect(commands.setStatistics).toHaveBeenCalledWith(true);
    expect(onFinish).toHaveBeenCalledOnce();
  });

  it("goes back, and skipping sends nothing and leaves the question unanswered", async () => {
    await render(null);
    await act(async () => button("tour.next")?.click());
    await act(async () => button("tour.back")?.click());
    expect(title()).toBe(tourSteps[0]?.title);
    await act(async () => button("tour.skip")?.click());
    expect(onFinish).toHaveBeenCalledOnce();
    expect(commands.setStatistics).not.toHaveBeenCalled();
  });

  it("does not ask again once answered: the last part's step says Done", async () => {
    await render("2026-12-18T00:00:00Z");
    for (let index = 1; index < tourSteps.length; index += 1) await act(async () => button("tour.next")?.click());
    expect(button("tour.next")).toBeUndefined();
    await act(async () => button("tour.done")?.click());
    expect(onFinish).toHaveBeenCalledOnce();
    expect(container.textContent).not.toContain("consent.title");
  });

  it("Esc skips the tour", async () => {
    await render(null);
    await act(async () => container.querySelector("dialog")?.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true })));
    expect(onFinish).toHaveBeenCalledOnce();
  });
});
