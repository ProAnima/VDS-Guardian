import type { RemoteEntryKind } from "../../shared/commands";
import type { IconName } from "../Icon";

export type EntryTone = "folder" | "file" | "data" | "archive" | "media" | "config" | "code" | "log" | "secret" | "link" | "special";
export interface EntryVisual { icon: IconName; tone: EntryTone }

const byExtension: Record<string, EntryVisual> = {};
const register = (extensions: string, visual: EntryVisual) => extensions.split(" ").forEach((extension) => { byExtension[extension] = visual; });

register("db sqlite sqlite3 sql mdb rdb", { icon: "database", tone: "data" });
register("zip tar gz tgz zst xz bz2 7z rar lz4 deb rpm", { icon: "file-archive", tone: "archive" });
register("png jpg jpeg gif svg webp bmp ico avif", { icon: "file-image", tone: "media" });
register("log out err", { icon: "scroll-text", tone: "log" });
register("json", { icon: "file-braces", tone: "config" });
register("conf cfg ini env yml yaml toml properties service timer", { icon: "file-cog", tone: "config" });
register("sh bash py js mjs ts php rb go rs java c h cpp pl lua", { icon: "file-code", tone: "code" });
register("txt md rst csv tsv", { icon: "file-text", tone: "file" });
register("key pem crt cer p12 pfx pub", { icon: "file-key", tone: "secret" });

const specialNames: Record<string, EntryVisual> = {
  dockerfile: { icon: "file-code", tone: "code" },
  ".env": { icon: "file-cog", tone: "config" },
  "docker-compose.yml": { icon: "file-cog", tone: "config" },
  "docker-compose.yaml": { icon: "file-cog", tone: "config" },
};

/** One visual per remote entry; the same classification drives icon and colour so type is never colour-only. */
export function visualForEntry(entry: { name: string; kind: RemoteEntryKind }, expanded: boolean): EntryVisual {
  if (entry.kind === "directory") return { icon: expanded ? "folder-open" : "folder", tone: "folder" };
  if (entry.kind === "symlink") return { icon: "link-horizontal", tone: "link" };
  if (entry.kind === "other") return { icon: "ban", tone: "special" };
  const name = entry.name.toLowerCase();
  const special = specialNames[name];
  if (special) return special;
  const dot = name.lastIndexOf(".");
  return (dot > 0 ? byExtension[name.slice(dot + 1)] : undefined) ?? { icon: "file", tone: "file" };
}
