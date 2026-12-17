#!/usr/bin/env node
// Builds guardian-mcp for this machine and puts it where the installer takes it from (ADR 0026):
// apps/desktop/src-tauri/binaries/guardian-mcp-<target triple>[.exe].

import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const triple = execFileSync("rustc", ["--print", "host-tuple"], { encoding: "utf8" }).trim();
const exe = process.platform === "win32" ? ".exe" : "";

execFileSync("cargo", ["build", "--release", "--locked", "-p", "guardian-mcp"], { cwd: root, stdio: "inherit" });
const folder = join(root, "apps", "desktop", "src-tauri", "binaries");
mkdirSync(folder, { recursive: true });
copyFileSync(join(root, "target", "release", `guardian-mcp${exe}`), join(folder, `guardian-mcp-${triple}${exe}`));
console.log(`guardian-mcp ready for ${triple}`);
