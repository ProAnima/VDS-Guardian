#!/usr/bin/env node
// Prints the release notes of a tag from CHANGELOG.md, after checking that the tag names the
// version every package is built with. The release workflow fails here before building anything.
//
//   node scripts/release-notes.mjs <tag like v1.2.3>
//   node scripts/release-notes.mjs --check     (verify: the current version has its notes)

import { readFileSync } from "node:fs";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");
const check = process.argv[2] === "--check";
const tag = check ? `v${JSON.parse(read("package.json")).version}` : (process.argv[2] ?? "");
if (!/^v\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(tag)) throw new Error("usage: release-notes.mjs <tag like v1.2.3> | --check");
const version = tag.slice(1);

const built = {
  "package.json": JSON.parse(read("package.json")).version,
  "apps/desktop/package.json": JSON.parse(read("apps/desktop/package.json")).version,
  "apps/desktop/src-tauri/tauri.conf.json": JSON.parse(read("apps/desktop/src-tauri/tauri.conf.json")).version,
  "Cargo.toml": /\[workspace\.package\][^[]*?\nversion = "([^"]+)"/.exec(read("Cargo.toml"))?.[1],
};
const wrong = Object.entries(built).filter(([, value]) => value !== version);
if (wrong.length > 0) {
  throw new Error(`${tag} does not match ${wrong.map(([file, value]) => `${file} (${value ?? "no version"})`).join(", ")}`);
}

const lines = read("CHANGELOG.md").split(/\r?\n/);
const start = lines.findIndex((line) => line.trim() === `## ${version}`);
if (start < 0) throw new Error(`CHANGELOG.md has no "## ${version}" section`);
const end = lines.findIndex((line, index) => index > start && line.startsWith("## "));
const notes = lines.slice(start + 1, end < 0 ? undefined : end).join("\n").trim();
if (!notes) throw new Error(`the "## ${version}" section of CHANGELOG.md is empty`);
process.stdout.write(check ? `${tag}: versions match, CHANGELOG.md has its notes\n` : `${notes}\n`);
