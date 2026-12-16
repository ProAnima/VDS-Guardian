import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ServerHistory } from "./ServerHistory";

(globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const commands = vi.hoisted(() => ({ runHistory: vi.fn(), captureWarnings: vi.fn() }));
vi.mock("../../shared/commands", async (importOriginal) => ({ ...await importOriginal<typeof import("../../shared/commands")>(), ...commands, hasTauriRuntime: () => true }));

describe("server history (ADR 0023)", () => {
  let container: HTMLDivElement;
  let root: Root;
  beforeEach(() => { container = document.createElement("div"); document.body.append(container); root = createRoot(container); });
  afterEach(async () => { await act(async () => root.unmount()); container.remove(); vi.resetAllMocks(); });

  it("shows every run with its outcome, duration and what to do, and opens a warned run's files", async () => {
    commands.runHistory.mockResolvedValue([
      { runId: "r-live", repositoryId: "usb", startedAt: "2026-12-16T06:00:00Z", state: "started" },
      { runId: "r-cut", repositoryId: "usb", startedAt: "2026-12-16T05:00:00Z", endedAt: "2026-12-16T05:20:00Z", state: "interrupted" },
      { runId: "r-warn", repositoryId: "usb", startedAt: "2026-12-16T03:00:00Z", endedAt: "2026-12-16T03:01:05Z", state: "sealed", backupId: "backup-warned-1234", warnings: 2 },
      { runId: "r-fail", repositoryId: "usb", startedAt: "2026-12-15T03:00:00Z", endedAt: "2026-12-15T03:00:09Z", state: "failed", code: "nothing_readable" },
      { runId: "r-ok", repositoryId: "usb", startedAt: "2026-12-14T03:00:00Z", endedAt: "2026-12-14T03:02:00Z", state: "sealed", backupId: "backup-ok-5678" },
    ]);
    commands.captureWarnings.mockResolvedValue({ total: 2, warnings: [{ kind: "changed", path: "srv/a.log" }, { kind: "vanished", path: "srv/tmp" }] });
    await act(async () => root.render(<ServerHistory profileId="web" revision={0} t={(key) => key} />));
    await vi.waitFor(() => expect(container.querySelectorAll(".run-row")).toHaveLength(5));
    const outcomes = [...container.querySelectorAll<HTMLElement>(".run-row")].map((row) => row.dataset.outcome);
    expect(outcomes).toEqual(["running", "interrupted", "warned", "failed", "sealed"]);
    const rows = [...container.querySelectorAll(".run-row")];
    expect(rows[1]?.textContent).toContain("runInterruptedHint");
    expect(rows[2]?.textContent).toContain("1:05");
    expect(rows[3]?.textContent).toContain("failCaptureNothingReadable");
    expect(rows[4]?.querySelector("button")?.disabled).toBe(true);
    await act(async () => rows[2]?.querySelector<HTMLButtonElement>("button")?.click());
    await vi.waitFor(() => expect(rows[2]?.querySelectorAll(".warning-list li")).toHaveLength(2));
    expect(commands.captureWarnings).toHaveBeenCalledWith("usb", "backup-warned-1234");
  });

  it("says plainly when nothing has run yet", async () => {
    commands.runHistory.mockResolvedValue([]);
    await act(async () => root.render(<ServerHistory profileId="web" revision={0} t={(key) => key} />));
    await vi.waitFor(() => expect(container.textContent).toContain("historyEmpty"));
  });
});
