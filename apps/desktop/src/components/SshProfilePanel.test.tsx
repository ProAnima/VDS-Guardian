import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { SshProfilePanel } from "./SshProfilePanel";

(globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const commands = vi.hoisted(() => ({
  deleteSshProfile: vi.fn(), enrollSshProfile: vi.fn(), listSshProfiles: vi.fn(), pickSshKeyPath: vi.fn(), scanHostKey: vi.fn(),
  getBackupStatus: vi.fn(), listRepositories: vi.fn(),
}));

vi.mock("../shared/commands", async (importOriginal) => ({
  ...await importOriginal<typeof import("../shared/commands")>(), ...commands, hasTauriRuntime: () => true,
}));

describe("SSH profile loading", () => {
  let container: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    container = document.createElement("div"); document.body.append(container); root = createRoot(container);
    commands.getBackupStatus.mockResolvedValue({ checkedAt: "", servers: [], repositories: [] });
    commands.listRepositories.mockResolvedValue([]);
  });

  afterEach(async () => {
    await act(async () => root.unmount()); container.remove(); vi.clearAllMocks();
  });

  it("shows each server's last backup, a newer failure and its recent runs, and backs it up from its row", async () => {
    commands.listSshProfiles.mockResolvedValue([
      { profileId: "web", label: "Web", host: "web.example", port: 22, user: "backup", authKind: "ssh_key" },
      { profileId: "new", label: "New", host: "new.example", port: 22, user: "backup", authKind: "ssh_key" },
    ]);
    commands.listRepositories.mockResolvedValue([{ repositoryId: "usb", label: "USB disk", path: "E:\\b", recoveryReady: true }]);
    const failed = { at: "2026-12-15T03:00:00Z", state: "failed", code: "transport" };
    commands.getBackupStatus.mockResolvedValue({
      checkedAt: "2026-12-15T04:00:00Z",
      servers: [
        { profileId: "web", backupCount: 2, storedBytes: 3 * 1024 ** 3, recent: [{ at: "2026-12-14T03:00:00Z", state: "sealed", backupId: "b1" }, failed],
          lastBackup: { backupId: "b1", repositoryId: "usb", sealedAt: "2026-12-14T03:00:00Z", storedBytes: 1024 }, lastOutcome: failed },
        { profileId: "new", backupCount: 0, storedBytes: 0, recent: [] },
      ],
      repositories: [{ repositoryId: "usb", available: false, backupCount: 0 }],
    });
    const onBackup = vi.fn();
    await act(async () => root.render(<SshProfilePanel onProfilesChanged={vi.fn()} onBackup={onBackup} t={(key) => key} />));
    await vi.waitFor(() => expect(container.querySelectorAll(".recent-runs i")).toHaveLength(2));

    const health = [...container.querySelectorAll<HTMLElement>(".server-row__icon")].map((icon) => icon.dataset.health);
    expect(health).toEqual(["failed", "never"]);
    expect(container.querySelectorAll(".server-row__backup")[1]?.textContent).toBe("serverBackupNever");
    expect(container.querySelector(".server-row__backup")?.getAttribute("aria-label")).toContain("serverFailureTransport");
    expect(container.textContent).toContain("storageUnavailable: USB disk");
    await act(async () => container.querySelector<HTMLButtonElement>(".server-row__run")?.click());
    expect(onBackup).toHaveBeenCalledWith(expect.objectContaining({ profileId: "web" }));
  });

  it("does not flash an empty state or enrollment form while profiles load", async () => {
    let finish!: (profiles: never[]) => void;
    commands.listSshProfiles.mockReturnValue(new Promise((resolve) => { finish = resolve; }));
    await act(async () => root.render(<SshProfilePanel onProfilesChanged={vi.fn()} t={(key) => key} />));

    expect(container.textContent).toContain("readinessLoading");
    expect(container.textContent).not.toContain("serversEmpty");
    expect(container.textContent).not.toContain("setupServerTitle");

    await act(async () => finish([]));
    await vi.waitFor(() => expect(container.textContent).toContain("setupServerTitle"));
  });

  it("keeps enrollment collapsed when a saved server exists", async () => {
    commands.listSshProfiles.mockResolvedValue([
      { profileId: "server", label: "VDS", host: "vds.example", port: 22, user: "backup", authKind: "ssh_key" },
    ]);
    await act(async () => root.render(<SshProfilePanel onProfilesChanged={vi.fn()} t={(key) => key} />));

    await vi.waitFor(() => expect(container.textContent).toContain("VDS"));
    expect(container.querySelector(".server-form")).toBeNull();
    expect(container.querySelector('[aria-label="serversAdd"]')).not.toBeNull();
  });

  it("shows how each saved server is logged in to, marking a missing kind as unrecorded", async () => {
    commands.listSshProfiles.mockResolvedValue([
      { profileId: "a", label: "Key", host: "a.example", port: 22, user: "backup", authKind: "ssh_key" },
      { profileId: "b", label: "Agent", host: "b.example", port: 22, user: "backup", authKind: "ssh_agent" },
      { profileId: "c", label: "Password", host: "c.example", port: 22, user: "root", authKind: "password" },
      { profileId: "d", label: "Legacy", host: "d.example", port: 22, user: "backup" },
    ]);
    await act(async () => root.render(<SshProfilePanel onProfilesChanged={vi.fn()} t={(key) => key} />));
    await vi.waitFor(() => expect(container.querySelectorAll(".server-row")).toHaveLength(4));
    const kinds = [...container.querySelectorAll<HTMLElement>(".server-row__auth")].map((badge) => [badge.dataset.kind, badge.getAttribute("aria-label")]);
    expect(kinds).toEqual([
      ["ssh_key", "setupAuthKey"], ["ssh_agent", "serversAuthAgent"], ["password", "setupAuthPassword"], ["unknown", "serversAuthUnknown"],
    ]);
  });

  it("does not show an empty state or form when the server registry cannot be read", async () => {
    let unavailable = true;
    commands.listSshProfiles.mockImplementation(() => (unavailable ? Promise.reject(new Error("registry unavailable")) : Promise.resolve([])));
    await act(async () => root.render(<SshProfilePanel onProfilesChanged={vi.fn()} t={(key) => key} />));

    await vi.waitFor(() => expect(container.querySelector('[role="alert"]')).not.toBeNull());
    expect(container.textContent).not.toContain("serversEmpty");
    expect(container.textContent).not.toContain("setupServerTitle");
    unavailable = false;
    await act(async () => retryButton(container).click());
    await vi.waitFor(() => expect(container.textContent).toContain("setupServerTitle"));
  });
});

function retryButton(container: HTMLElement): HTMLButtonElement {
  const button = [...container.querySelectorAll("button")].find((item) => item.textContent?.includes("readinessRefresh"));
  if (!(button instanceof HTMLButtonElement)) throw new Error("Retry button not found");
  return button;
}
