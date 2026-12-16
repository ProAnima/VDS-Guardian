import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ServerTab } from "./server-tabs";
import { ServerWorkspace } from "./ServerWorkspace";

(globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const commands = vi.hoisted(() => ({
  browseRemoteDirectory: vi.fn(), cancelJob: vi.fn(), listDockerContainers: vi.fn(), listRepositories: vi.fn(),
  previewCaptureSelection: vi.fn(), runCaptureSelection: vi.fn(), getServerReport: vi.fn(),
}));
vi.mock("../../shared/commands", async (importOriginal) => ({ ...await importOriginal<typeof import("../../shared/commands")>(), ...commands, hasTauriRuntime: () => true }));

const profile = { profileId: "server-1", label: "VDS", host: "vds.example", port: 22, user: "backup", authKind: "ssh_key" as const };

describe("server page", () => {
  let container: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    container = document.createElement("div"); document.body.append(container); root = createRoot(container);
    commands.listRepositories.mockResolvedValue([
      { repositoryId: "repo-1", label: "Archive 1", path: "D:/one", recoveryReady: true },
      { repositoryId: "repo-2", label: "Archive 2", path: "D:/two", recoveryReady: true },
    ]);
    commands.listDockerContainers.mockResolvedValue([]);
    commands.runCaptureSelection.mockResolvedValue({ backupId: "backup-1", warnings: { total: 0, warnings: [] } });
    commands.cancelJob.mockResolvedValue(true);
    commands.getServerReport.mockReturnValue(new Promise(() => undefined));
    commands.previewCaptureSelection.mockResolvedValue({
      profileId: "server-1", repositoryId: "repo-1", normalizedRoots: ["/srv"], logicalItems: [{ kind: "remote_path", absolutePath: "/srv" }],
      warnings: [], confirmation: "CREATE BACKUP FOR server-1 IN repo-1 abcdef123456",
    });
    commands.browseRemoteDirectory.mockResolvedValue({ directory: "/", entries: [{ name: "srv", absolutePath: "/srv", kind: "directory", selectable: true }], truncated: false });
  });
  afterEach(async () => { await act(async () => root.unmount()); container.remove(); vi.clearAllMocks(); });

  const render = (props: { tab?: ServerTab; request?: number; revision?: number; onSealed?: () => void } = {}) => act(async () => root.render(
    <ServerWorkspace profile={profile} tab={props.tab ?? "files"} request={props.request ?? 1} revision={props.revision ?? 0} onBack={vi.fn()} onOpenStorage={vi.fn()} onSealed={props.onSealed ?? vi.fn()} t={(key) => key} />,
  ));
  const button = (label: string) => {
    const match = [...container.querySelectorAll("button")].find((candidate) => candidate.textContent?.includes(label));
    if (!(match instanceof HTMLButtonElement)) throw new Error(`Button not found: ${label}`);
    return match;
  };
  const pick = async () => {
    const box = await vi.waitFor(() => { const found = container.querySelector<HTMLInputElement>('input[aria-label="browserSelect srv"]'); if (!found) throw new Error("tree not ready"); return found; });
    await act(async () => box.click());
  };

  it("shows the basket only once something is chosen and creates the backup from its review", async () => {
    const sealed = vi.fn();
    await render({ onSealed: sealed });
    await vi.waitFor(() => expect(container.querySelector(".explorer-tree")).not.toBeNull());
    expect(container.querySelector(".basket")).toBeNull();
    await pick();
    await vi.waitFor(() => expect(button("backupReview").disabled).toBe(false));
    await act(async () => button("backupReview").click());
    await vi.waitFor(() => expect(button("backupCreate")).toBeDefined());
    await act(async () => button("backupCreate").click());
    await vi.waitFor(() => expect(sealed).toHaveBeenCalledOnce());
    expect(commands.runCaptureSelection).toHaveBeenCalledWith(expect.objectContaining({ confirmation: "CREATE BACKUP FOR server-1 IN repo-1 abcdef123456" }));
    expect(container.textContent).toContain("captureSealed");
  });

  it("marks a backup with warnings and lists what the server could not read cleanly", async () => {
    commands.runCaptureSelection.mockResolvedValue({ backupId: "backup-2", warnings: { total: 3, warnings: [
      { kind: "changed", path: "srv/app/app.log" }, { kind: "unreadable", path: "srv/app/key.pem", reason: "Permission denied" },
    ] } });
    await render();
    await pick();
    await vi.waitFor(() => expect(button("backupReview").disabled).toBe(false));
    await act(async () => button("backupReview").click());
    await vi.waitFor(() => expect(button("backupCreate")).toBeDefined());
    await act(async () => button("backupCreate").click());
    const block = await vi.waitFor(() => { const found = container.querySelector(".capture-warnings"); if (!found) throw new Error("no warnings"); return found; });
    expect(block.textContent).toContain("captureSealedWarnings");
    expect([...block.querySelectorAll(".warning-list li")].map((item) => item.textContent)).toEqual([
      "srv/app/app.logwarningChanged", "srv/app/key.pemwarningUnreadable", "+1 warningsMore",
    ]);
    expect(container.querySelector(".backup-feedback__ok")).toBeNull();
  });

  it("locks the tree while a backup runs and sends one cancellation", async () => {
    commands.runCaptureSelection.mockReturnValue(new Promise(() => undefined));
    await render();
    await pick();
    await vi.waitFor(() => expect(button("backupReview").disabled).toBe(false));
    await act(async () => button("backupReview").click());
    await vi.waitFor(() => expect(button("backupCreate")).toBeDefined());
    await act(async () => button("backupCreate").click());
    const cancel = await vi.waitFor(() => button("captureCancel"));
    expect(container.querySelector(".explorer-tree")?.closest("[role='tabpanel']")?.hasAttribute("inert")).toBe(true);
    await act(async () => cancel.click());
    await act(async () => cancel.click());
    expect(commands.cancelJob).toHaveBeenCalledTimes(1);
  });

  it("asks for a storage instead of reviewing when none is ready", async () => {
    commands.listRepositories.mockResolvedValue([]);
    await render();
    await pick();
    await vi.waitFor(() => expect(container.querySelector(".capture-pane .readiness-tile")).not.toBeNull());
    expect(button("backupReview").disabled).toBe(true);
  });

  it("keeps the chosen storage and the tree across a quiet refresh", async () => {
    await render();
    await pick();
    const storage = await vi.waitFor(() => { const found = container.querySelector<HTMLSelectElement>('select[aria-label="setupStorage"]'); if (!found) throw new Error("no picker"); return found; });
    await act(async () => { Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value")?.set?.call(storage, "repo-2"); storage.dispatchEvent(new Event("change", { bubbles: true })); });
    const tree = container.querySelector(".explorer-tree");
    await render({ revision: 1 });
    await vi.waitFor(() => expect(commands.listRepositories).toHaveBeenCalledTimes(2));
    expect(container.querySelector<HTMLSelectElement>('select[aria-label="setupStorage"]')?.value).toBe("repo-2");
    expect(container.querySelector(".explorer-tree")).toBe(tree);
  });

  it("opens the requested tab on every new request and keeps visited tabs mounted", async () => {
    await render({ tab: "overview", request: 1 });
    expect(container.querySelector("[role='tab'][aria-selected='true']")?.textContent).toBe("serverTabOverview");
    await render({ tab: "files", request: 2 });
    expect(container.querySelector("[role='tab'][aria-selected='true']")?.textContent).toBe("explorerFiles");
    expect(container.querySelectorAll("[role='tabpanel']")).toHaveLength(2);
    expect(commands.listDockerContainers).not.toHaveBeenCalled();
  });
});
