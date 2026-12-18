#!/usr/bin/env node
// Writes latest.json, the updater's manifest, from a release's installers and their minisign
// signatures (ADR 0025). The hub reads it from the release; the app checks every signature.
//
//   node scripts/latest-json.mjs <assets folder> <tag>

import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [folder, tag] = process.argv.slice(2);
if (!folder || !/^v\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(tag ?? "")) {
  throw new Error("usage: latest-json.mjs <assets folder> <tag like v1.2.3>");
}
const base = `https://github.com/ProAnima/VDS-Guardian/releases/download/${tag}`;
const files = readdirSync(folder);
const kinds = [
  ["windows-x86_64", /_x64-setup\.exe$/],
  ["windows-x86_64-msi", /_x64_en-US\.msi$/],
  ["linux-x86_64", /_amd64\.AppImage$/],
  ["linux-x86_64-deb", /_amd64\.deb$/],
];
const platforms = {};
for (const [platform, pattern] of kinds) {
  const matches = files.filter((name) => pattern.test(name));
  if (matches.length !== 1) throw new Error(`expected one installer for ${platform}, found ${matches.length}`);
  const [file] = matches;
  if (!files.includes(`${file}.sig`)) throw new Error(`${file} has no signature`);
  const signature = readFileSync(join(folder, `${file}.sig`), "utf8").trim();
  platforms[platform] = { signature, url: `${base}/${encodeURIComponent(file)}` };
}
const manifest = { version: tag.slice(1), notes: `${base.replace("/download/", "/tag/")}`, pub_date: new Date().toISOString(), platforms };
writeFileSync(join(folder, "latest.json"), `${JSON.stringify(manifest, null, 2)}\n`);
console.log(`latest.json: ${Object.keys(platforms).join(", ")}`);
