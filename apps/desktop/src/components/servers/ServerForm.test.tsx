import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { SshProfilePanel } from "../SshProfilePanel";

(globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const commands = vi.hoisted(() => ({
  deleteSshProfile: vi.fn(), enrollSshProfile: vi.fn(), listSshProfiles: vi.fn(), pickSshKeyPath: vi.fn(), scanHostKey: vi.fn(),
  getBackupStatus: vi.fn(), listRepositories: vi.fn(), localSshKeys: vi.fn(), sshConfigHosts: vi.fn(),
}));
vi.mock("../../shared/commands", async (importOriginal) => ({ ...await importOriginal<typeof import("../../shared/commands")>(), ...commands, hasTauriRuntime: () => true }));

const scanned = { algorithm: "ssh-ed25519", publicKey: "AAAAC3NzaC1lZDI1NTE5AAAAIAgq", fingerprint: "SHA256:tLrx5oHgmHF9+Rj+Pvc8PH0KLLP6y3wrk/Mc4bF8Mb8" };
const slow = { timeout: 2500 };

describe("adding a server (ADR 0022)", () => {
  let container: HTMLDivElement;
  let root: Root;

  beforeEach(async () => {
    container = document.createElement("div"); document.body.append(container); root = createRoot(container);
    commands.listSshProfiles.mockResolvedValue([]);
    commands.getBackupStatus.mockResolvedValue({ checkedAt: "", servers: [], repositories: [] });
    commands.listRepositories.mockResolvedValue([]);
    commands.localSshKeys.mockResolvedValue([]);
    commands.sshConfigHosts.mockResolvedValue([]);
    commands.scanHostKey.mockResolvedValue(scanned);
    commands.enrollSshProfile.mockResolvedValue({ profileId: "p", label: "VDS", host: "vds.example", port: 22, user: "root", authKind: "ssh_key" });
  });
  afterEach(async () => { await act(async () => root.unmount()); container.remove(); vi.resetAllMocks(); });

  const open = async () => {
    await act(async () => root.render(<SshProfilePanel onProfilesChanged={vi.fn()} t={(key) => key} />));
    await vi.waitFor(() => expect(container.querySelector(".server-form")).not.toBeNull());
  };
  const field = (label: string): HTMLInputElement => {
    const match = [...container.querySelectorAll("label.field")].find((item) => item.querySelector(".field__label")?.textContent?.startsWith(label));
    const input = match?.querySelector("input");
    if (!input) throw new Error(`Field not found: ${label}`);
    return input;
  };
  const type = async (input: HTMLInputElement, value: string) => act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(input, value);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
  const button = (text: string) => [...container.querySelectorAll<HTMLButtonElement>("button")].find((item) => item.textContent?.includes(text));
  const card = () => container.querySelector<HTMLElement>(".host-key");
  const confirmed = () => button("setupFingerprintConfirmed")?.getAttribute("aria-pressed") === "true";
  const fingerprintShown = () => vi.waitFor(() => expect(card()?.textContent).toContain(scanned.fingerprint), slow);
  const submit = () => act(async () => container.querySelector<HTMLFormElement>(".server-form")?.requestSubmit());

  it("fetches the key by itself once the address is complete, and asks for an explicit confirmation", async () => {
    await open();
    await type(field("setupAddress"), "deploy@vds.example:2222");
    await fingerprintShown();
    expect(commands.scanHostKey).toHaveBeenCalledWith("vds.example", 2222);
    expect(commands.scanHostKey).toHaveBeenCalledOnce();
    expect(confirmed()).toBe(false);
    expect(button("serverAddCheck")?.disabled).toBe(true);
  });

  it("reads nothing from a half-typed or hostile address", async () => {
    await open();
    for (const text of ["vds.example", "root@-oProxyCommand=calc", "root@vds.example:0"]) await type(field("setupAddress"), text);
    await new Promise((resolve) => setTimeout(resolve, 800));
    expect(commands.scanHostKey).not.toHaveBeenCalled();
    expect(field("setupAddress").getAttribute("aria-invalid")).toBe("true");
  });

  it("sends the password once with the confirmed fingerprint and the host as name, then wipes it", async () => {
    await open();
    await type(field("setupAddress"), "root@vds.example");
    await fingerprintShown();
    await act(async () => button("setupAuthPassword")?.click());
    expect(container.querySelector(".server-form__warning")?.textContent).toContain("setupRootWarning");
    await type(field("setupPassword"), "S3cret-Pass!");
    await act(async () => button("setupConfirmFingerprint")?.click());
    await submit();
    await vi.waitFor(() => expect(commands.enrollSshProfile).toHaveBeenCalledOnce());
    expect(commands.enrollSshProfile).toHaveBeenCalledWith(expect.objectContaining({
      label: "vds.example", host: "vds.example", user: "root", port: 22, authKind: "password", password: "S3cret-Pass!",
      hostKeyConfirmed: true, confirmedFingerprint: scanned.fingerprint,
    }));
    await vi.waitFor(() => expect(JSON.stringify([...container.querySelectorAll("input")].map((input) => input.value))).not.toContain("S3cret"));
  });

  it("forgets a fetched key and its confirmation when the address changes", async () => {
    await open();
    await type(field("setupAddress"), "root@vds.example");
    await fingerprintShown();
    await act(async () => button("setupConfirmFingerprint")?.click());
    expect(confirmed()).toBe(true);
    await type(field("setupAddress"), "root@other.example");
    expect(card()?.textContent).not.toContain(scanned.fingerprint);
    await vi.waitFor(() => expect(commands.scanHostKey).toHaveBeenLastCalledWith("other.example", 22), slow);
    await fingerprintShown();
    expect(confirmed()).toBe(false);
  });

  it("keeps the key when only the user changes", async () => {
    await open();
    await type(field("setupAddress"), "root@vds.example");
    await fingerprintShown();
    await act(async () => button("setupConfirmFingerprint")?.click());
    await type(field("setupAddress"), "deploy@vds.example");
    expect(confirmed()).toBe(true);
    expect(commands.scanHostKey).toHaveBeenCalledOnce();
  });

  it("ignores a lookup that finishes after the address changed", async () => {
    let finish!: (key: typeof scanned) => void;
    commands.scanHostKey.mockReturnValueOnce(new Promise((resolve) => { finish = resolve; })).mockReturnValueOnce(new Promise(() => undefined));
    await open();
    await type(field("setupAddress"), "root@vds.example");
    await vi.waitFor(() => expect(commands.scanHostKey).toHaveBeenCalledOnce(), slow);
    await type(field("setupAddress"), "root@other.example");
    await act(async () => finish(scanned));
    expect(card()?.textContent).not.toContain(scanned.fingerprint);
  });

  it("offers a retry and manual entry when the key cannot be read, and a typed key carries no fingerprint", async () => {
    commands.scanHostKey.mockRejectedValue(new Error("unreachable"));
    await open();
    await type(field("setupAddress"), "root@vds.example");
    await vi.waitFor(() => expect(container.querySelector(".host-key [role='alert']")?.textContent).toContain("setupFetchFailed"), slow);
    await act(async () => button("setupManualKey")?.click());
    await type(field("setupHostKey"), "ssh-ed25519 AAAA");
    await act(async () => button("setupConfirmFingerprint")?.click());
    await type(field("setupHostKey"), "ssh-ed25519 BBBB");
    expect(confirmed()).toBe(false);
    await act(async () => button("setupConfirmFingerprint")?.click());
    await act(async () => button("setupAuthPassword")?.click());
    await type(field("setupPassword"), "pw");
    await submit();
    await vi.waitFor(() => expect(commands.enrollSshProfile).toHaveBeenCalledOnce());
    expect(commands.enrollSshProfile).toHaveBeenCalledWith(expect.objectContaining({ hostKey: "ssh-ed25519 BBBB", hostKeyConfirmed: true, confirmedFingerprint: undefined }));
  });

  it("chooses the first key of ~/.ssh and fills the form from ~/.ssh/config", async () => {
    commands.localSshKeys.mockResolvedValue([
      { path: "C:/Users/op/.ssh/id_ed25519", agent: false, algorithm: "ssh-ed25519", comment: "op@pc", fingerprint: "SHA256:a" },
      { path: "C:/Users/op/.ssh/work.pub", agent: true, algorithm: "ecdsa-sha2-nistp256", fingerprint: "SHA256:b" },
    ]);
    commands.sshConfigHosts.mockResolvedValue([
      { alias: "web", host: "203.0.113.10", user: "deploy", port: 2222, identityFile: "C:/Users/op/.ssh/work.pub", proxied: false },
      { alias: "inner", host: "10.0.0.5", port: 22, proxied: true },
    ]);
    await open();
    const key = await vi.waitFor(() => { const found = container.querySelector<HTMLSelectElement>("label.field select"); if (!found) throw new Error("no key list"); return found; });
    await vi.waitFor(() => expect(key.value).toBe("C:/Users/op/.ssh/id_ed25519"));
    const config = container.querySelector<HTMLSelectElement>(".server-form__config select");
    expect([...(config?.options ?? [])].find((option) => option.value === "inner")?.disabled).toBe(true);
    await act(async () => { if (!config) return; Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value")?.set?.call(config, "web"); config.dispatchEvent(new Event("change", { bubbles: true })); });
    expect(field("setupAddress").value).toBe("deploy@203.0.113.10:2222");
    expect(field("setupLabel").value).toBe("web");
    expect(key.value).toBe("C:/Users/op/.ssh/work.pub");
    await vi.waitFor(() => expect(commands.scanHostKey).toHaveBeenCalledWith("203.0.113.10", 2222), slow);
  });

  it("keeps the form open and filled after a failed enrollment, and Esc asks only when a password was typed", async () => {
    commands.enrollSshProfile.mockRejectedValueOnce({ code: "password_helper_name_unsupported", message: "English.", remediation: "Advice." });
    await open();
    await type(field("setupAddress"), "root@vds.example");
    await fingerprintShown();
    await act(async () => button("setupConfirmFingerprint")?.click());
    await act(async () => button("setupAuthPassword")?.click());
    await type(field("setupPassword"), "typed-secret");
    await submit();
    await vi.waitFor(() => expect(container.querySelector('.server-form > [role="alert"]')?.textContent).toContain("failPasswordHelperName"));
    expect(field("setupAddress").value).toBe("root@vds.example");
    const dialog = () => container.querySelector("dialog.drawer");
    await act(async () => { dialog()?.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true })); });
    expect(container.querySelector("dialog.unsaved-question")).not.toBeNull();
    await act(async () => [...container.querySelectorAll("button")].find((item) => item.textContent === "dialog.unsaved.discard")?.click());
    expect(dialog()).toBeNull();
  });
});
