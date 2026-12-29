import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ServerReport } from "../../shared/commands";
import { uptime, usageLevel } from "../servers/report-format";
import { ServerOverview } from "./ServerOverview";

(globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const commands = vi.hoisted(() => ({ getServerReport: vi.fn() }));
vi.mock("../../shared/commands", async (importOriginal) => ({ ...await importOriginal<typeof import("../../shared/commands")>(), ...commands }));

const report: ServerReport = {
  profileId: "web", checkedAt: "2026-12-15T10:00:00Z", os: "Debian GNU/Linux 12 (bookworm)", kernel: "Linux 6.1.0",
  uptimeSeconds: 3 * 86_400, cpus: 4, load: { one: 0.15, five: 0.3, fifteen: 0.25 },
  memory: { totalKib: 8_000_000, availableKib: 2_000_000, swapTotalKib: 0, swapFreeKib: 0 },
  disks: [{ mountPoint: "/", totalKib: 100, usedKib: 95, availableKib: 5 }],
  docker: { state: "listed", containers: [
    { name: "web", state: "running", health: "healthy", status: "Up 3 days (healthy)" },
    { name: "db", state: "running", health: "unhealthy", status: "Up 1 hour (unhealthy)" },
  ] },
  failedUnits: ["nginx.service"],
};

describe("server overview", () => {
  let container: HTMLDivElement;
  let root: Root;

  beforeEach(() => { container = document.createElement("div"); document.body.append(container); root = createRoot(container); });
  afterEach(async () => { await act(async () => root.unmount()); container.remove(); vi.clearAllMocks(); });

  const render = () => act(async () => root.render(<ServerOverview profileId="web" t={(key) => key} />));

  it("shows the system, resources, containers and failed services the server reported", async () => {
    commands.getServerReport.mockResolvedValue(report);
    await render();
    await vi.waitFor(() => expect(container.textContent).toContain("Debian GNU/Linux 12"));
    const meters = [...container.querySelectorAll<HTMLElement>(".report-meter")];
    expect(meters.map((meter) => [meter.dataset.level, meter.querySelector('[role="meter"]')?.getAttribute("aria-valuenow")]))
      .toEqual([["ok", "75"], ["high", "95"]]);
    expect(container.textContent).not.toContain("reportSwap");
    const rows = [...container.querySelectorAll<HTMLElement>(".report__list li")];
    expect(rows.map((row) => row.dataset.health)).toEqual(["healthy", "unhealthy", "unhealthy"]);
    expect(container.textContent).toContain("nginx.service");
  });

  it("names an unreachable server and reads it again on request", async () => {
    commands.getServerReport.mockRejectedValueOnce({ code: "server_unreachable", message: "x", remediation: "y" }).mockResolvedValueOnce(report);
    await render();
    await vi.waitFor(() => expect(container.querySelector('[role="alert"]')?.textContent).toBe("serverFailureTransport"));
    await act(async () => container.querySelector<HTMLButtonElement>('[aria-label="reportRefresh"]')?.click());
    await vi.waitFor(() => expect(container.querySelector('[role="alert"]')).toBeNull());
    expect(commands.getServerReport).toHaveBeenCalledTimes(2);
  });

  it("says why a password login cannot work here instead of blaming the server", async () => {
    commands.getServerReport.mockRejectedValueOnce({ code: "password_helper_name_unsupported", message: "x", remediation: "y" });
    await render();
    await vi.waitFor(() => expect(container.querySelector('[role="alert"]')?.textContent).toBe("failPasswordHelperName"));
  });

  it("hides Docker when it is not installed and says so when it is not accessible", async () => {
    commands.getServerReport.mockResolvedValue({ ...report, docker: { state: "unavailable" }, failedUnits: [] });
    await render();
    await vi.waitFor(() => expect(container.textContent).toContain("reportDockerUnavailable"));
    expect(container.querySelector(".report__list")).toBeNull();
  });
});

describe("report formatting", () => {
  it("takes the largest whole unit of uptime and marks usage from 80 and 90 percent", () => {
    const days = new Intl.NumberFormat(undefined, { style: "unit", unit: "day", unitDisplay: "long" }).format(2);
    expect(uptime(2 * 86_400 + 5_000)).toBe(days);
    expect([usageLevel(79, 100), usageLevel(80, 100), usageLevel(90, 100), usageLevel(1, 0)]).toEqual(["ok", "warn", "high", "ok"]);
  });
});
