export function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes / 1024;
  let unit = units[0];
  for (let index = 1; value >= 1024 && index < units.length; index += 1) { value /= 1024; unit = units[index]; }
  return `${value.toFixed(value >= 10 ? 0 : 1)} ${unit}`;
}

export function formatDate(value: string | undefined): string {
  if (!value) return "";
  const date = new Date(value);
  return Number.isNaN(date.valueOf()) ? "" : date.toLocaleDateString(undefined, { day: "2-digit", month: "short", year: "numeric" });
}

export function formatDateTime(value: string | undefined): string {
  if (!value) return "";
  const date = new Date(value);
  return Number.isNaN(date.valueOf()) ? "" : date.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
}

export function leafName(path: string): string {
  return path === "/" ? "/" : path.split("/").filter(Boolean).at(-1) ?? path;
}

/** "/", "/srv", "/srv/app" for "/srv/app": every folder from the root down to the path itself. */
export function ancestors(path: string): string[] {
  const parts = path.split("/").filter(Boolean);
  return ["/", ...parts.map((_, index) => `/${parts.slice(0, index + 1).join("/")}`)];
}

/**
 * A typed folder as an absolute path ("/srv//app/" → "/srv/app"), or nothing when it is not one:
 * relative, with "." or "..", or with control characters. The server side validates it again.
 */
export function typedRemotePath(input: string): string | undefined {
  const value = input.trim();
  if (!value.startsWith("/") || [...value].some((char) => char < " " || char === "\u007f")) return undefined;
  const parts = value.split("/").filter(Boolean);
  if (parts.some((part) => part === "." || part === "..")) return undefined;
  return `/${parts.join("/")}`;
}
