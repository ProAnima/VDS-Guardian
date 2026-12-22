#!/usr/bin/env node
// Packs the built app into the Windows installer with ProAnima Setup, the studio's shared
// installer (brand rule `inst-source`, proanima-brand/setup): one file,
// target/release/bundle/setup/VDS-Guardian-Setup-<version>.exe. What it does for VDS Guardian
// is written in packaging/windows/setup.toml; scripts/test-windows-setup.mjs checks the result.
//
//   node scripts/windows-setup.mjs [--brand <proanima-brand checkout>]
//
// Run after `tauri build --no-bundle`, which leaves both programs in target/release; the
// release workflow signs them before this script packs them, and signs the result after.
// The brand checkout is --brand, else PROANIMA_BRAND, else the folder next to this repository.

import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, statSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const args = process.argv.slice(2);
const flag = args.indexOf("--brand");
const brand = resolve(flag >= 0 ? args[flag + 1] ?? "" : process.env.PROANIMA_BRAND || join(root, "..", "proanima-brand"));
const crate = join(brand, "setup", "Cargo.toml");
if (!existsSync(crate)) {
  throw new Error(`ProAnima Setup was not found at ${crate}: check out ProAnima/proanima-brand next to this repository or pass --brand <path>`);
}

const { version } = JSON.parse(readFileSync(join(root, "apps/desktop/src-tauri/tauri.conf.json"), "utf8"));
// The year of the copyright line: the one About shows.
const about = readFileSync(join(root, "apps/desktop/src/components/settings/AboutSection.tsx"), "utf8");
const year = /© (\d{4}) ProAnima Studio/.exec(about)?.[1];
if (!year) throw new Error("no copyright year in AboutSection.tsx");

const release = join(root, "target", "release");
const stage = join(root, "target", "setup", "stage");
rmSync(stage, { recursive: true, force: true });
mkdirSync(stage, { recursive: true });
for (const [from, to] of [
  [join(release, "vds-guardian-desktop.exe"), "vds-guardian.exe"],
  [join(release, "guardian-mcp.exe"), "guardian-mcp.exe"],
  [join(root, "LICENSE"), "LICENSE.txt"],
]) {
  if (!existsSync(from)) throw new Error(`${from} is missing: run the release build first`);
  copyFileSync(from, join(stage, to));
}

// ProAnima Setup with this product built in: the manifest, its icon, the version and the year.
const target = join(root, "target", "setup");
execFileSync("cargo", ["build", "--release", "--locked", "--manifest-path", crate, "--target-dir", target], {
  stdio: "inherit",
  env: {
    ...process.env,
    PROANIMA_SETUP_MANIFEST: join(root, "packaging", "windows", "setup.toml"),
    PROANIMA_SETUP_VERSION: version,
    PROANIMA_SETUP_YEAR: year,
  },
});

const out = join(release, "bundle", "setup", `VDS-Guardian-Setup-${version}.exe`);
mkdirSync(dirname(out), { recursive: true });
rmSync(out, { force: true });
execFileSync(join(target, "release", "proanima-setup.exe"), ["--pack", out, stage], { stdio: "inherit" });
console.log(`${out} (${(statSync(out).size / 1048576).toFixed(1)} MB)`);
