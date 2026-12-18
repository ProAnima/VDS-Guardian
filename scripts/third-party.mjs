#!/usr/bin/env node
// Gathers the licences of everything the installed app ships (studio standard `about-third`): the
// Rust crates of the desktop app and guardian-mcp for this machine, the npm packages of the
// interface bundle, and the brand's fonts and icons. Writes one text file that the interface
// bundles and opens from Settings > About: apps/desktop/src/generated/third-party-licences.txt.
// Run by the tauri:build scripts. `--check` (part of `npm run verify`) writes nothing and fails when
// a licence does not fit an Apache-2.0 open-source product (`sec-dep-licence`).

import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const roots = ["vds-guardian-desktop", "guardian-mcp"];
const licenceFile = /^(licen[cs]e|copying|notice|copyright|unlicense)([-._ ].*)?$/i;
/** Permissive licences, plus MPL-2.0 (file-level copyleft, used unmodified) and OFL-1.1 (fonts). */
const accepted = new Set(["0BSD", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "BSL-1.0", "CC0-1.0", "ISC", "MIT", "MIT-0", "MPL-2.0", "OFL-1.1", "Unicode-3.0", "Unicode-DFS-2016", "Unlicense", "Zlib"]);

/** Whether an SPDX expression ("MIT OR Apache-2.0", "(A OR B) AND C", old "MIT/Apache-2.0") is acceptable. */
function licenceAccepted(expression) {
  const tokens = expression.replace(/\//g, " OR ").match(/\(|\)|[^\s()]+/g) ?? [];
  let at = 0;
  const factor = () => {
    const token = tokens[at++];
    if (token === "(") { const value = any(); return tokens[at++] === ")" && value; }
    if (tokens[at] === "WITH") at += 2;
    return accepted.has(token ?? "");
  };
  const all = () => { let value = factor(); while (tokens[at] === "AND") { at += 1; value = factor() && value; } return value; };
  const any = () => { let value = all(); while (tokens[at] === "OR") { at += 1; value = all() || value; } return value; };
  return any() && at === tokens.length;
}

function licenceTexts(folder) {
  if (!existsSync(folder)) return [];
  return readdirSync(folder, { withFileTypes: true })
    .filter((entry) => entry.isFile() && licenceFile.test(entry.name))
    .sort((a, b) => a.name.localeCompare(b.name))
    .map((entry) => readFileSync(join(folder, entry.name), "utf8").replace(/\r\n?/g, "\n").trim());
}

/** Crates reached from the two binaries by normal dependencies, on this machine's target. */
function crates() {
  const target = execFileSync("rustc", ["--print", "host-tuple"], { encoding: "utf8" }).trim();
  execFileSync("cargo", ["fetch", "--locked", "--target", target], { cwd: root, stdio: ["ignore", "ignore", "inherit"] });
  const meta = JSON.parse(execFileSync("cargo", ["metadata", "--format-version", "1", "--locked", "--filter-platform", target], { cwd: root, encoding: "utf8", maxBuffer: 256 * 1024 * 1024 }));
  const packages = new Map(meta.packages.map((item) => [item.id, item]));
  const nodes = new Map(meta.resolve.nodes.map((node) => [node.id, node]));
  const members = new Set(meta.workspace_members);
  const queue = meta.packages.filter((item) => roots.includes(item.name) && members.has(item.id)).map((item) => item.id);
  const seen = new Set(queue);
  while (queue.length > 0) {
    for (const dep of nodes.get(queue.pop())?.deps ?? []) {
      if (!dep.dep_kinds.some((kind) => kind.kind === null) || seen.has(dep.pkg)) continue;
      seen.add(dep.pkg); queue.push(dep.pkg);
    }
  }
  return [...seen].filter((id) => !members.has(id)).map((id) => packages.get(id)).map((item) => ({
    name: item.name, version: item.version, licence: item.license ?? item.license_file ?? "unknown",
    source: item.repository ?? "", texts: licenceTexts(dirname(item.manifest_path)),
  }));
}

/** Packages of the interface bundle: everything in the lock that is not a development tool. */
function npmPackages() {
  const lock = JSON.parse(readFileSync(join(root, "package-lock.json"), "utf8"));
  return Object.entries(lock.packages)
    .filter(([path, item]) => path.startsWith("node_modules/") && !item.dev && !item.devOptional && !item.link)
    .map(([path, item]) => {
      const name = path.slice(path.lastIndexOf("node_modules/") + "node_modules/".length);
      const manifest = JSON.parse(readFileSync(join(root, path, "package.json"), "utf8"));
      const source = typeof manifest.repository === "string" ? manifest.repository : manifest.repository?.url ?? "";
      return { name, version: item.version, licence: item.license ?? manifest.license ?? "unknown", source, texts: licenceTexts(join(root, path)) };
    });
}

function brandWorks() {
  const brand = join(root, "apps", "desktop", "src", "brand");
  const text = (file) => [readFileSync(join(brand, file), "utf8").replace(/\r\n?/g, "\n").trim()];
  return [
    { name: "Inter", version: "", licence: "OFL-1.1", source: "https://github.com/rsms/inter", texts: text("fonts/OFL-Inter.txt") },
    { name: "JetBrains Mono", version: "", licence: "OFL-1.1", source: "https://github.com/JetBrains/JetBrainsMono", texts: text("fonts/OFL-JetBrainsMono.txt") },
    { name: "Lucide icons", version: "", licence: "ISC AND MIT", source: "https://github.com/lucide-icons/lucide", texts: text("LICENSE-Lucide.txt") },
  ];
}

/** The list first, then each distinct licence text once, with the packages that carry it. */
function render(groups) {
  const texts = new Map();
  const label = (item) => `${item.name}${item.version ? ` ${item.version}` : ""}`;
  const sorted = groups.map((group) => ({ ...group, items: [...group.items].sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version)) }));
  for (const item of sorted.flatMap((group) => group.items)) {
    for (const text of item.texts) texts.set(text, [...(texts.get(text) ?? []), label(item)]);
  }
  const numbers = new Map([...texts.keys()].map((text, index) => [text, index + 1]));
  const lines = ["VDS Guardian: third-party licences", "Generated at build time from Cargo.lock and package-lock.json.", ""];
  for (const group of sorted) {
    lines.push(`== ${group.title} (${group.items.length}) ==`, "");
    for (const item of group.items) {
      const refs = item.texts.map((text) => `[${numbers.get(text)}]`).join(" ") || "no licence file in the package";
      lines.push(`${label(item)} | ${item.licence} | ${refs}${item.source ? ` | ${item.source}` : ""}`);
    }
    lines.push("");
  }
  lines.push("== Licence texts ==", "");
  for (const [text, users] of texts) lines.push(`--- [${numbers.get(text)}] ${users.join(", ")} ---`, "", text, "");
  return `${lines.join("\n").trimEnd()}\n`;
}

const groups = [
  { title: "Rust crates", items: crates() },
  { title: "npm packages", items: npmPackages() },
  { title: "Fonts and icons", items: brandWorks() },
];
const output = render(groups);
const counts = groups.map((group) => `${group.items.length} ${group.title.toLowerCase()}`).join(", ");
if (process.argv.includes("--check")) {
  const refused = groups.flatMap((group) => group.items).filter((item) => !licenceAccepted(item.licence));
  for (const item of refused) console.error(`Licence not accepted: ${item.name} ${item.version} (${item.licence})`);
  if (refused.length > 0) process.exit(1);
  console.log(`${counts}: every licence fits`);
} else {
  const folder = join(root, "apps", "desktop", "src", "generated");
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, "third-party-licences.txt"), output);
  console.log(`third-party licences: ${counts}`);
}
