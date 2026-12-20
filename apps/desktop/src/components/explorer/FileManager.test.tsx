import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ExplorerTree } from "./ExplorerTree";

(globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const commands = vi.hoisted(() => ({
  browseRemoteDirectory: vi.fn(), listDockerContainers: vi.fn(), createRemoteFolder: vi.fn(), renameRemoteItem: vi.fn(),
  previewRemoteDelete: vi.fn(), deleteRemoteItem: vi.fn(), downloadRemoteItems: vi.fn(), uploadLocalItems: vi.fn(),
  pickLocalFolder: vi.fn(), pickLocalFiles: vi.fn(), onTransferProgress: vi.fn(() => () => undefined), cancelJob: vi.fn(),
}));
vi.mock("../../shared/commands", async (importOriginal) => ({ ...await importOriginal<typeof import("../../shared/commands")>(), ...commands, hasTauriRuntime: () => true }));

const page = { directory: "/", truncated: false, entries: [
  { name: "app", absolutePath: "/app", kind: "directory", selectable: true },
  { name: "notes.txt", absolutePath: "/notes.txt", kind: "regular_file", size: 5, selectable: true },
] };

describe("file manager (ADR 0024)", () => {
  let container: HTMLDivElement; let root: Root;
  beforeEach(async () => {
    container = document.createElement("div"); document.body.append(container); root = createRoot(container);
    commands.browseRemoteDirectory.mockResolvedValue(page);
    await act(async () => root.render(<ExplorerTree profileId="web" section="files" items={[]} onTogglePath={vi.fn()} onSetDocker={vi.fn()} t={(key) => key} />));
    await vi.waitFor(() => expect(container.textContent).toContain("notes.txt"));
  });
  afterEach(async () => { await act(async () => root.unmount()); container.remove(); vi.clearAllMocks(); });

  const byLabel = (label: string) => container.querySelector<HTMLButtonElement>(`[aria-label="${label}"]`);
  const type = (input: HTMLInputElement, value: string) => act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(input, value);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });

  it("deletes only after showing what the server counted, with that exact count", async () => {
    commands.previewRemoteDelete.mockResolvedValue({ entries: 1234, kib: 2048 });
    commands.deleteRemoteItem.mockResolvedValue(undefined);
    await act(async () => byLabel("fmDelete app")?.click());
    await vi.waitFor(() => expect(container.querySelector(".file-delete__count")?.textContent).toContain("fmDeleteItems"));
    expect(container.querySelector(".file-delete__path")?.textContent).toBe("/app");
    expect(document.activeElement?.textContent).toBe("fmCancel");
    await act(async () => [...container.querySelectorAll("button")].find((button) => button.textContent?.includes("fmDeleteConfirm"))?.click());
    expect(commands.deleteRemoteItem).toHaveBeenCalledWith("web", "/app", { entries: 1234, kib: 2048 });
    await vi.waitFor(() => expect(container.querySelector(".file-dialog")).toBeNull());
    expect(commands.browseRemoteDirectory).toHaveBeenCalledTimes(2);
  });

  it("renames in place and says why when the name is taken", async () => {
    commands.renameRemoteItem.mockRejectedValue({ code: "file_conflict", message: "x", remediation: "y" });
    await act(async () => byLabel("fmRename notes.txt")?.click());
    const input = container.querySelector<HTMLInputElement>(".file-dialog input");
    if (!input) throw new Error("no name field");
    expect(input.value).toBe("notes.txt");
    await type(input, "app");
    await act(async () => input.form?.requestSubmit());
    expect(commands.renameRemoteItem).toHaveBeenCalledWith("web", "/notes.txt", "app");
    await vi.waitFor(() => expect(container.querySelector(".file-dialog [role='alert']")?.textContent).toBe("fileConflict"));
  });

  it("refuses an upload whose name already exists before sending anything", async () => {
    commands.pickLocalFiles.mockResolvedValue(["C:\\Users\\op\\notes.txt", "C:\\Users\\op\\new.txt"]);
    await act(async () => byLabel("fmUploadFiles")?.click());
    await vi.waitFor(() => expect(container.querySelector(".transfer-bar")?.textContent).toContain("fmAlreadyThere notes.txt"));
    expect(commands.uploadLocalItems).not.toHaveBeenCalled();
  });

  it("downloads into a chosen local folder and says where", async () => {
    commands.pickLocalFolder.mockResolvedValue("D:\\Downloads");
    commands.downloadRemoteItems.mockResolvedValue({ items: ["D:\\Downloads\\notes.txt"], skipped: [], warnings: { total: 0, warnings: [] } });
    await act(async () => byLabel("fmDownload notes.txt")?.click());
    await vi.waitFor(() => expect(container.querySelector(".transfer-bar")?.textContent).toContain("fmDownloaded D:\\Downloads"));
    expect(commands.downloadRemoteItems).toHaveBeenCalledWith(expect.objectContaining({ profileId: "web", folder: "/", names: ["notes.txt"], localPaths: ["D:\\Downloads"] }));
  });

  it("creates a folder in the current folder", async () => {
    commands.createRemoteFolder.mockResolvedValue(undefined);
    await act(async () => byLabel("fmNewFolder")?.click());
    const input = container.querySelector<HTMLInputElement>(".file-dialog input");
    if (!input) throw new Error("no name field");
    await type(input, "releases");
    await act(async () => input.form?.requestSubmit());
    expect(commands.createRemoteFolder).toHaveBeenCalledWith("web", "/", "releases");
  });

  it("asks before Esc drops a typed name, and closes an untouched one at once", async () => {
    const escape = (target: Element) => act(async () => { target.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true })); });
    await act(async () => byLabel("fmNewFolder")?.click());
    const input = container.querySelector<HTMLInputElement>(".file-dialog input");
    if (!input) throw new Error("no name field");
    await type(input, "releases");
    await escape(input);
    expect(container.querySelector("dialog.unsaved-question[role='alertdialog']")).not.toBeNull();
    await act(async () => [...container.querySelectorAll("button")].find((button) => button.textContent === "dialog.unsaved.keep")?.click());
    expect(input.value).toBe("releases");
    await act(async () => [...container.querySelectorAll("button")].find((button) => button.textContent === "fmCancel")?.click());
    expect(container.querySelector(".file-dialog")).toBeNull();
    await act(async () => byLabel("fmRename notes.txt")?.click());
    const rename = container.querySelector(".file-dialog input");
    if (!rename) throw new Error("no name field");
    await escape(rename);
    expect(container.querySelector(".file-dialog")).toBeNull();
  });
});
