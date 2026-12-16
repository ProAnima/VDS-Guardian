import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { CloseGuard } from "./CloseGuard";

(globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const commands = vi.hoisted(() => {
  const state: { ask?: () => void } = {};
  return { state, onCloseWhileRunning: vi.fn((handler: () => void) => { state.ask = handler; return () => undefined; }), cancelAllAndExit: vi.fn() };
});
vi.mock("../shared/commands", async (importOriginal) => ({ ...await importOriginal<typeof import("../shared/commands")>(), ...commands }));

describe("closing while a backup runs (ADR 0023)", () => {
  let container: HTMLDivElement;
  let root: Root;
  beforeEach(async () => {
    container = document.createElement("div"); document.body.append(container); root = createRoot(container);
    await act(async () => root.render(<CloseGuard t={(key) => key} />));
  });
  afterEach(async () => { await act(async () => root.unmount()); container.remove(); vi.clearAllMocks(); });
  const button = (text: string) => [...container.querySelectorAll("button")].find((item) => item.textContent === text);

  it("asks, keeps the backup by default, and cancels everything before closing only on request", async () => {
    expect(container.querySelector("dialog")).toBeNull();
    await act(async () => commands.state.ask?.());
    expect(container.textContent).toContain("closeRunningBody");
    expect(document.activeElement?.textContent).toBe("closeKeepRunning");
    await act(async () => button("closeKeepRunning")?.click());
    expect(container.querySelector("dialog")).toBeNull();
    expect(commands.cancelAllAndExit).not.toHaveBeenCalled();
    await act(async () => commands.state.ask?.());
    await act(async () => button("closeCancelAndQuit")?.click());
    expect(commands.cancelAllAndExit).toHaveBeenCalledOnce();
  });
});
