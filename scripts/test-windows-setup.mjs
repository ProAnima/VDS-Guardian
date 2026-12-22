#!/usr/bin/env node
// Runs the packed Windows installer in ProAnima Setup's sandbox: folders go under a temporary
// folder, the registry under HKCU\Software\ProAnimaSetupTest, commands are written down and not
// run (proanima-brand/setup/README.md). Nothing is installed on this computer.
//
//   node scripts/test-windows-setup.mjs     (after scripts/windows-setup.mjs)

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const { version } = JSON.parse(readFileSync(join(root, "apps/desktop/src-tauri/tauri.conf.json"), "utf8"));
const setup = join(root, "target", "release", "bundle", "setup", `VDS-Guardian-Setup-${version}.exe`);
if (!existsSync(setup)) throw new Error(`${setup} is missing: run scripts/windows-setup.mjs first`);

const ENTRY = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\VDS Guardian";
const WEBVIEW2 = "SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
const work = mkdtempSync(join(tmpdir(), "vds-guardian-setup-"));
const computers = [];

function powershell(script) {
  const run = spawnSync("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", `[Console]::OutputEncoding = [Text.Encoding]::UTF8; ${script}`], { encoding: "utf8" });
  assert.equal(run.status, 0, run.stderr);
  return run.stdout.trim();
}

/** The sandbox's registry key: its folder's name and FNV-1a of the whole path (setup/src/sys.rs). */
function sandboxKey(folder) {
  let hash = 0xcbf29ce484222325n;
  for (const byte of Buffer.from(folder.toLowerCase(), "utf8")) hash = BigInt.asUintN(64, (hash ^ BigInt(byte)) * 0x100000001b3n);
  return `Software\\ProAnimaSetupTest\\${basename(folder)}-${(hash & 0xffffffffn).toString(16).padStart(8, "0")}`;
}

const quoted = (text) => `'${text.replaceAll("'", "''")}'`;

/** A computer of its own, with the registry values it starts with: [hive\key, name, data]. */
function computer(name, values) {
  const folder = join(work, name);
  const base = sandboxKey(folder);
  computers.push(base);
  const user = "[Microsoft.Win32.Registry]::CurrentUser";
  const write = values.map(([key, value, data]) => `${user}.CreateSubKey(${quoted(`${base}\\${key}`)}).SetValue(${quoted(value)}, ${quoted(data)})`);
  if (write.length > 0) powershell(write.join("; "));
  return {
    folder,
    read: (key, value) => powershell(`$k = ${user}.OpenSubKey(${quoted(`${base}\\${key}`)}); if ($k) { $k.GetValue(${quoted(value)}) }`),
    has: (key) => powershell(`$null -ne ${user}.OpenSubKey(${quoted(`${base}\\${key}`)})`) === "True",
    /** Runs a program of the installer there and returns what it would have done outside. */
    run(program, args, status = 0) {
      const run = spawnSync(program, args, { encoding: "utf8", env: { ...process.env, PROANIMA_SETUP_SANDBOX: folder }, timeout: 120_000 });
      assert.equal(run.status, status, `${basename(program)} ${args.join(" ")}: ${run.stderr}${run.stdout}`);
      const log = join(folder, "commands.log");
      const text = existsSync(log) ? readFileSync(log, "utf8") : "";
      rmSync(log, { force: true });
      return text;
    },
  };
}

const withWebView = [`HKLM\\${WEBVIEW2}`, "pv", "131.0.2903.70"];
const UPDATER = ["/S", "/UPDATE", "/R", "/ARGS"]; // what tauri-plugin-updater starts (installMode quiet)

function withoutWebView() {
  const pc = computer("bare", []);
  const log = pc.run(setup, ["/S"], 4);
  assert.ok(!existsSync(join(pc.folder, "LocalAppData", "Programs", "VDS Guardian")), "nothing is installed");
  assert.doesNotMatch(log, /^component /m, "a silent run downloads nothing");
}

function installUpdateRemove() {
  const pc = computer("fresh", [withWebView]);
  const dir = join(pc.folder, "LocalAppData", "Programs", "VDS Guardian");
  const link = (place) => join(pc.folder, place, "VDS Guardian.lnk");
  let log = pc.run(setup, ["--silent"]);
  // The assistant server travels beside the app (ADR 0026).
  assert.deepEqual(readdirSync(dir).sort(), ["LICENSE.txt", "guardian-mcp.exe", "setup-files.txt", "uninstall.exe", "vds-guardian.exe"]);
  assert.ok(existsSync(link("StartMenu")) && existsSync(link("Desktop")), "both shortcuts");
  assert.deepEqual(["DisplayName", "DisplayVersion", "Publisher", "InstallLocation"].map((name) => pc.read(`HKCU\\${ENTRY}`, name)), ["VDS Guardian", version, "ProAnima Studio", dir]);
  assert.doesNotMatch(log, /^launch /m, "a silent install starts nothing");

  // The app's updater over our own copy: not taken for an NSIS one, a removed shortcut stays removed.
  rmSync(link("Desktop"));
  log = pc.run(setup, UPDATER);
  assert.doesNotMatch(log, /^run .*uninstall\.exe/m, `our own copy is updated, not removed: ${log}`);
  assert.ok(!existsSync(link("Desktop")), "the desktop shortcut stays removed");
  assert.ok(log.trimEnd().endsWith(`launch ${join(dir, "vds-guardian.exe")}`), `the app starts again: ${log}`);

  const settings = join(pc.folder, "AppData", "net.proanima.vdsguardian", "settings.json");
  mkdirSync(dirname(settings), { recursive: true });
  writeFileSync(settings, "{}");
  pc.run(join(dir, "uninstall.exe"), ["--uninstall", "--silent"]);
  assert.ok(!existsSync(join(dir, "vds-guardian.exe")) && !existsSync(link("StartMenu")) && !pc.has(`HKCU\\${ENTRY}`), "removed");
  assert.ok(existsSync(settings), "settings and data stay unless asked");
}

function takeOverNsis() {
  const name = "nsis";
  const dir = join(work, name, "LocalAppData", "VDS Guardian");
  const uninstaller = join(dir, "uninstall.exe");
  const pc = computer(name, [
    withWebView,
    [`HKCU\\${ENTRY}`, "UninstallString", `"${uninstaller}"`],
    [`HKCU\\${ENTRY}`, "InstallLocation", `"${dir}"`],
    [`HKCU\\${ENTRY}`, "MainBinaryName", "vds-guardian-desktop.exe"],
    ["HKCU\\Software\\proanima\\VDS Guardian", "", dir],
    ["HKCU\\Software\\proanima\\AnimaDrop", "AppTheme", "system"],
  ]);
  mkdirSync(dir, { recursive: true });
  for (const file of ["vds-guardian-desktop.exe", "uninstall.exe"]) writeFileSync(join(dir, file), "nsis");
  const log = pc.run(setup, ["/S"]);
  assert.ok(log.includes(`run "${uninstaller}" /S "_?=${dir}"`), `removed by its own uninstaller: ${log}`);
  assert.ok(existsSync(join(dir, "vds-guardian.exe")), "the app is in the same folder");
  assert.ok(!existsSync(join(work, name, "LocalAppData", "Programs", "VDS Guardian")), "not a second copy");
  assert.deepEqual(["Publisher", "InstallLocation", "MainBinaryName"].map((value) => pc.read(`HKCU\\${ENTRY}`, value)), ["ProAnima Studio", dir, ""], "the entry is ours");
  assert.ok(!pc.has("HKCU\\Software\\proanima\\VDS Guardian"), "its own key is gone");
  assert.ok(pc.has("HKCU\\Software\\proanima\\AnimaDrop"), "another product's stays");
  assert.ok(!existsSync(join(work, name, "Desktop", "VDS Guardian.lnk")), "no desktop shortcut it never had");
}

try {
  for (const check of [withoutWebView, installUpdateRemove, takeOverNsis]) {
    check();
    console.log(`ok ${check.name}`);
  }
} finally {
  if (computers.length > 0) powershell(computers.map((base) => `Remove-Item -LiteralPath ${quoted(`HKCU:\\${base}`)} -Recurse -ErrorAction SilentlyContinue`).join("; ") + "; exit 0");
  rmSync(work, { recursive: true, force: true });
}
