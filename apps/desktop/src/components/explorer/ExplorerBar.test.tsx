import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ExplorerTree } from "./ExplorerTree";
import { ancestors, typedRemotePath } from "./format";

(globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const commands = vi.hoisted(() => ({ browseRemoteDirectory: vi.fn(), listDockerContainers: vi.fn() }));
vi.mock("../../shared/commands", async (importOriginal) => ({ ...await importOriginal<typeof import("../../shared/commands")>(), ...commands, hasTauriRuntime: () => true }));

const folder = (path: string, names: string[]) => ({
  directory: path, truncated: false,
  entries: names.map((name) => ({ name, absolutePath: `${path === "/" ? "" : path}/${name}`, kind: "directory", selectable: true })),
});
const pages: Record<string, ReturnType<typeof folder>> = {
  "/": folder("/", ["etc", "srv"]), "/srv": folder("/srv", ["app"]), "/srv/app": folder("/srv/app", ["releases"]), "/srv/app/releases": folder("/srv/app/releases", []),
};

describe("explorer path bar", () => {
  let container: HTMLDivElement; let root: Root;
  beforeEach(() => {
    container = document.createElement("div"); document.body.append(container); root = createRoot(container);
    commands.browseRemoteDirectory.mockImplementation(async (_profile: string, path: string) => pages[path]);
  });
  afterEach(async () => { await act(async () => root.unmount()); container.remove(); vi.clearAllMocks(); });

  const crumbs = () => [...container.querySelectorAll(".explorer-bar__crumb button")].map((item) => item.textContent || item.querySelector("[aria-label]")?.getAttribute("aria-label"));

  it("goes to a typed folder by opening every folder on the way, and climbs back by a crumb", async () => {
    await act(async () => root.render(<ExplorerTree profileId="server-1" section="files" items={[]} onTogglePath={vi.fn()} onSetDocker={vi.fn()} t={(key) => key} />));
    await vi.waitFor(() => expect(container.textContent).toContain("srv"));
    expect(commands.listDockerContainers).not.toHaveBeenCalled();
    await act(async () => container.querySelector<HTMLButtonElement>('[aria-label="explorerGoTo"]')?.click());
    const input = container.querySelector<HTMLInputElement>(".explorer-bar__path input");
    if (!input) throw new Error("path field missing");
    await act(async () => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(input, "/srv//app/releases/");
      input.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await act(async () => input.form?.requestSubmit());
    await vi.waitFor(() => expect(container.textContent).toContain("releases"));
    expect(commands.browseRemoteDirectory.mock.calls.map((call) => call[1])).toEqual(["/", "/srv", "/srv/app", "/srv/app/releases"]);
    expect(crumbs()).toEqual(["/", "srv", "app", "releases"]);
    await act(async () => [...container.querySelectorAll<HTMLButtonElement>(".explorer-bar__crumb button")][1]?.click());
    expect(crumbs()).toEqual(["/", "srv"]);
  });

  it("opens every Compose application in the Docker tab and reads no files there", async () => {
    commands.listDockerContainers.mockResolvedValue([
      { id: "a", name: "shop-api", composeProject: "shop", state: "running", mounts: [{ kind: "bind", destination: "/data", capturablePath: "/srv/shop/data" }] },
      { id: "b", name: "shop-db", composeProject: "shop", state: "running", mounts: [{ kind: "volume", destination: "/db", capturablePath: "/v/db" }] },
    ]);
    await act(async () => root.render(<ExplorerTree profileId="server-1" section="docker" items={[]} onTogglePath={vi.fn()} onSetDocker={vi.fn()} t={(key) => key} />));
    await vi.waitFor(() => expect(container.textContent).toContain("shop-db"));
    expect(container.textContent).toContain("shop-api");
    expect(commands.browseRemoteDirectory).not.toHaveBeenCalled();
    expect(container.querySelector(".explorer-columns")).toBeNull();
  });

  it("accepts only absolute paths without dot segments or control characters", () => {
    expect(typedRemotePath(" /srv//app/ ")).toBe("/srv/app");
    expect(typedRemotePath("/")).toBe("/");
    for (const bad of ["srv/app", "/srv/../etc", "/srv/./app", "/srv/\u0007bell", ""]) expect(typedRemotePath(bad)).toBeUndefined();
    expect(ancestors("/srv/app")).toEqual(["/", "/srv", "/srv/app"]);
  });
});
