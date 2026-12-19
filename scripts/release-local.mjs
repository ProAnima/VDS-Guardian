#!/usr/bin/env node
// Builds a release on this computer (docs/RELEASE_SIGNING.md). The studio builds releases on the
// owner's Windows machine, never in GitHub Actions. This does for Windows and Linux what
// .github/workflows/release.yml describes: the same gate and platform scripts, update signatures
// (ADR 0025), optional Authenticode and OpenPGP signatures, latest.json, an SPDX SBOM and
// SHA256SUMS; with --upload or --publish, and only then, the GitHub release through gh. Linux
// packages are built in Docker (scripts/release/linux.Dockerfile).
//
// The updater key comes from a file or the environment, reaches the builds only through their
// environment and is never printed.
//
//   npm run release:local -- --help          (npm.cmd on Windows)

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import {
  assetName, cargoWorkspaceVersion, checksumLines, parseOptions, parsePublicKey, sharedVersion, signatureProblem, usage,
} from "./release/release-lib.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const repository = "ProAnima/VDS-Guardian";
const linuxImage = "vds-guardian-linux-release";
const syftImage = "anchore/syft:v1.58.0@sha256:1be4f32a53fdf0e20751603b88a26853044648089a017cc5cad7f5778a9fda03";
const bundles = join(root, "target", "release", "bundle");
const desktop = join(root, "apps", "desktop");
const npmCli = process.env.npm_execpath ?? join(dirname(process.execPath), "node_modules", "npm", "bin", "npm-cli.js");
const tauriCli = join(root, "node_modules", "@tauri-apps", "cli", "tauri.js");
const gpgProgram = process.env.GPG_PROGRAM || "gpg";
const installerPattern = /\.(msi|exe|deb|AppImage)$/;

class Stop extends Error {}

const step = (title) => console.log(`\n==> ${title}`);

/** Runs a program with direct argv. Output is shown unless captured; the environment never is. */
function run(command, args, { env = process.env, cwd = root, input, capture = false, label = basename(command) } = {}) {
  const result = spawnSync(command, args, {
    cwd, env, input, shell: false, maxBuffer: 256 * 1024 * 1024,
    stdio: [input === undefined ? "inherit" : "pipe", capture ? "pipe" : "inherit", capture ? "pipe" : "inherit"],
  });
  if (result.error) throw new Stop(`${label} could not start: ${result.error.message}`);
  if (result.status !== 0) {
    if (capture) process.stderr.write(result.stderr ?? "");
    throw new Stop(`${label} failed (exit ${result.status ?? result.signal})`);
  }
  return capture ? result.stdout.toString("utf8").trim() : "";
}

const git = (args) => run("git", args, { capture: true, label: `git ${args[0]}` });
const npm = (args, env) => run(process.execPath, [npmCli, ...args], { env, label: `npm ${args.slice(0, 2).join(" ")}` });
const tauri = (args, env, options = {}) => run(process.execPath, [tauriCli, ...args], { env, cwd: desktop, label: `tauri ${args.slice(0, 2).join(" ")}`, ...options });

function readVersion() {
  const json = (path) => JSON.parse(readFileSync(join(root, path), "utf8"));
  return sharedVersion({
    "apps/desktop/src-tauri/tauri.conf.json": json("apps/desktop/src-tauri/tauri.conf.json").version,
    "Cargo.toml": cargoWorkspaceVersion(readFileSync(join(root, "Cargo.toml"), "utf8")),
    "package.json": json("package.json").version,
    "apps/desktop/package.json": json("apps/desktop/package.json").version,
  });
}

/** Everything a release needs is checked before the long builds start. */
function preflight(options, tag) {
  step(`Preflight for ${tag}${options.candidate ? " (unsigned candidate)" : ""}`);
  if (options.platforms.includes("windows") && process.platform !== "win32") throw new Stop("Windows installers are built on Windows.");
  run("docker", ["version", "--format", "{{.Server.Version}}"], { capture: true, label: "docker (the Linux packages and the SBOM need it)" });
  if (options.authenticode && !/^[0-9A-Fa-f]{40}$/.test(options.authenticode)) {
    throw new Stop("--authenticode takes the certificate's SHA-1 thumbprint: 40 hexadecimal characters.");
  }
  if (!options.candidate) {
    if (git(["status", "--porcelain"])) throw new Stop("The working tree has changes: a release is built from its committed tag.");
    if (!git(["tag", "--points-at", "HEAD"]).split(/\r?\n/).includes(tag)) {
      throw new Stop(`HEAD is not tagged ${tag}. Tag the release commit, or check the tag out: git switch --detach ${tag}`);
    }
    const unsigned = !options.authenticode || !options.gpgKey;
    if (unsigned && !options.unsignedInstallers) {
      throw new Stop("Installers would go out without Authenticode or OpenPGP signatures: give --authenticode and --gpg-key, or say --unsigned-installers.");
    }
    if (options.authenticode) {
      if (!(options.timestampUrl ?? process.env.WINDOWS_TIMESTAMP_URL)) throw new Stop("Authenticode needs a timestamp service: --timestamp-url or WINDOWS_TIMESTAMP_URL.");
      findSigntool();
    }
    if (options.gpgKey) run(gpgProgram, ["--batch", "--list-secret-keys", options.gpgKey], { capture: true, label: "gpg (the OpenPGP key)" });
  }
  if (options.release) preflightGitHub(tag);
}

function preflightGitHub(tag) {
  run("gh", ["auth", "status", "--hostname", "github.com"], { capture: true, label: "gh auth status" });
  const local = git(["rev-parse", `refs/tags/${tag}`]);
  const remote = git(["ls-remote", "origin", `refs/tags/${tag}`]).split(/\s+/)[0];
  if (remote !== local) throw new Stop(`The tag ${tag} is not on GitHub as it is here: git push origin ${tag}`);
  const existing = spawnSync("gh", ["release", "view", tag, "--repo", repository, "--json", "tagName"], { stdio: "ignore", shell: false });
  if (existing.status === 0) throw new Stop(`GitHub already has a release ${tag}. Files of a release are never replaced: release a new version.`);
}

function findSigntool() {
  const where = spawnSync("where.exe", ["signtool"], { encoding: "utf8", shell: false });
  if (where.status === 0) return where.stdout.split(/\r?\n/)[0].trim();
  const kits = "C:\\Program Files (x86)\\Windows Kits\\10\\bin";
  const versions = existsSync(kits) ? readdirSync(kits).filter((name) => /^10\.[\d.]+$/.test(name)) : [];
  versions.sort((a, b) => b.localeCompare(a, undefined, { numeric: true }));
  const found = versions.map((version) => join(kits, version, "x64", "signtool.exe")).find((path) => existsSync(path));
  if (!found) throw new Stop("signtool.exe was not found: install the signing tools of the Windows SDK.");
  return found;
}

/** Asks for the key's password without echoing it. */
function promptHidden(question) {
  return new Promise((resolvePassword, reject) => {
    const input = process.stdin;
    let value = "";
    const done = (error) => {
      input.setRawMode(false);
      input.pause();
      input.off("data", onData);
      process.stdout.write("\n");
      if (error) reject(error); else resolvePassword(value);
    };
    const onData = (chunk) => {
      for (const character of chunk) {
        if (character === "\r" || character === "\n") return done();
        if (character === "\u0003") return done(new Stop("Cancelled."));
        value = character === "\u007f" || character === "\b" ? value.slice(0, -1) : value + character;
      }
      return undefined;
    };
    process.stdout.write(question);
    input.setEncoding("utf8");
    input.setRawMode(true);
    input.resume();
    input.on("data", onData);
  });
}

async function updaterPassword(options) {
  if (process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD !== undefined) return process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD;
  if (options.keyPasswordFile) return readFileSync(resolve(options.keyPasswordFile), "utf8").replace(/\r?\n$/, "");
  if (!process.stdin.isTTY) return "";
  return promptHidden("Password of the updater key (Enter if it has none): ");
}

/**
 * The environment of the builds, holding the updater key. A probe file is signed first and checked
 * against the public key built into the app, so a wrong key or password stops the release here.
 */
async function updaterEnvironment(options, publicKey) {
  const env = { ...process.env };
  delete env.TAURI_SIGNING_PRIVATE_KEY_PATH;
  const keyPath = options.keyFile ?? process.env.TAURI_SIGNING_PRIVATE_KEY_PATH;
  let key = keyPath ? readFileSync(resolve(keyPath), "utf8") : process.env.TAURI_SIGNING_PRIVATE_KEY ?? "";
  if (!keyPath && key.trim() && existsSync(key.trim())) key = readFileSync(key.trim(), "utf8");
  if (!key.trim()) {
    throw new Stop("No updater key: give --key-file <path>, or set TAURI_SIGNING_PRIVATE_KEY_PATH or TAURI_SIGNING_PRIVATE_KEY (docs/RELEASE_SIGNING.md).");
  }
  env.TAURI_SIGNING_PRIVATE_KEY = key.trim();
  env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD = await updaterPassword(options);
  const folder = mkdtempSync(join(tmpdir(), "vds-guardian-key-check-"));
  try {
    const probe = join(folder, "probe.txt");
    writeFileSync(probe, "VDS Guardian updater key check\n");
    tauri(["signer", "sign", probe], env, { capture: true, label: "tauri signer sign (probe)" });
    const problem = signatureProblem(readFileSync(probe), readFileSync(`${probe}.sig`, "utf8"), publicKey);
    if (problem) throw new Stop(`The updater key does not fit plugins.updater.pubkey: ${problem}.`);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
  console.log(`Updater key ${parsePublicKey(publicKey).keyId} matches the public key built into the app.`);
  return env;
}

function gates(options) {
  if (options.skipChecks) return console.log("\nChecks skipped (--skip-checks): this build is not a release.");
  if (!options.platforms.includes("windows")) return undefined;
  step("Release gate on Windows");
  npm(["ci", "--no-audit", "--no-fund"]);
  npm(["run", "verify"]);
  if (options.skipDrills) return console.log("Drills skipped (--skip-drills).");
  npm(["run", "test:integration:ssh"]);
  npm(["run", "test:integration:drill"]);
  return undefined;
}

function onlyFile(folder, suffix) {
  const found = existsSync(folder) ? readdirSync(folder).filter((name) => name.endsWith(suffix)) : [];
  if (found.length !== 1) throw new Stop(`Expected one ${suffix} in ${folder}, found ${found.length}.`);
  return join(folder, found[0]);
}

function authenticode(files, options) {
  const signtool = findSigntool();
  const timestamp = options.timestampUrl ?? process.env.WINDOWS_TIMESTAMP_URL;
  for (const file of files) {
    run(signtool, ["sign", "/fd", "SHA256", "/sha1", options.authenticode, "/tr", timestamp, "/td", "SHA256", file], { label: "signtool sign" });
    run(signtool, ["verify", "/pa", "/all", file], { label: "signtool verify" });
  }
}

function buildWindows(options, env) {
  step("Windows installers");
  for (const kind of ["msi", "nsis"]) rmSync(join(bundles, kind), { recursive: true, force: true });
  if (options.skipChecks) npm(["ci", "--no-audit", "--no-fund"]);
  const updater = options.candidate ? [] : ["--", "--config", "src-tauri/tauri.updater.json"];
  npm(["run", "tauri:build:windows", "--workspace", "@vds-guardian/desktop", ...updater], env);
  const installers = [onlyFile(join(bundles, "msi"), ".msi"), onlyFile(join(bundles, "nsis"), "-setup.exe")];
  if (options.authenticode) {
    authenticode(installers, options);
    // Authenticode changed the installers, so their update signatures are made again.
    for (const file of installers) tauri(["signer", "sign", file], env, { capture: true });
  }
  return installers.flatMap((file) => (options.candidate ? [file] : [file, `${file}.sig`]));
}

/** The source for Docker: the release's commit, or for a candidate also changes to tracked files. */
function sourceArchive(options) {
  const tree = options.candidate ? git(["stash", "create"]) || "HEAD" : "HEAD";
  if (options.candidate && git(["ls-files", "--others", "--exclude-standard"])) {
    console.log("Note: untracked files are left out of the Linux packages.");
  }
  const archive = spawnSync("git", ["archive", "--format=tar", tree], { cwd: root, maxBuffer: 1024 * 1024 * 1024, shell: false });
  if (archive.status !== 0) throw new Stop("git archive failed.");
  return archive.stdout;
}

function buildLinux(options, env, out) {
  step("Linux packages (Docker)");
  run("docker", ["build", "-t", linuxImage, "-f", "scripts/release/linux.Dockerfile", "scripts/release"], { label: "docker build" });
  const staging = join(out, ".linux");
  mkdirSync(staging, { recursive: true });
  const flags = [...(options.skipChecks ? [] : ["--verify"]), ...(options.candidate ? [] : ["--updater"])];
  // `-e NAME` hands the variable over from this process's environment, so the key is never in argv.
  const key = options.candidate ? [] : ["-e", "TAURI_SIGNING_PRIVATE_KEY", "-e", "TAURI_SIGNING_PRIVATE_KEY_PASSWORD"];
  run("docker", [
    "run", "--rm", "-i", ...key,
    "--mount", "type=volume,source=vds-guardian-release-cargo,target=/usr/local/cargo/registry",
    "--mount", "type=volume,source=vds-guardian-release-target,target=/work/target",
    "--mount", "type=volume,source=vds-guardian-release-npm,target=/home/builder/.npm",
    "--mount", `type=bind,source=${staging},target=/out`,
    linuxImage, "bash", "-c", 'tar -x -C /work && exec bash scripts/release/linux-bundles.sh "$@"', "linux-bundles", ...flags,
  ], { env: options.candidate ? process.env : env, input: sourceArchive(options), label: "Linux build in Docker" });
  return readdirSync(staging).map((name) => join(staging, name));
}

function gpgSign(file, key) {
  run(gpgProgram, ["--batch", "--yes", "--local-user", key, "--armor", "--detach-sign", "--output", `${file}.asc`, file], { label: "gpg sign" });
  run(gpgProgram, ["--batch", "--verify", `${file}.asc`, file], { label: "gpg verify" });
}

/** Every installer carries an update signature that the installed app will accept. */
function checkUpdateSignatures(out, publicKey) {
  const installers = readdirSync(out).filter((name) => installerPattern.test(name));
  for (const name of installers) {
    const signature = join(out, `${name}.sig`);
    if (!existsSync(signature)) throw new Stop(`${name} has no update signature.`);
    const problem = signatureProblem(readFileSync(join(out, name)), readFileSync(signature, "utf8"), publicKey);
    if (problem) throw new Stop(`The update signature of ${name} would be refused: ${problem}.`);
  }
  console.log(`Update signatures verified against the app's public key: ${installers.length} installers.`);
}

function sha256(path) {
  return createHash("sha256").update(readFileSync(path)).digest("hex");
}

function assemble(files, out, options, tag, version, publicKey) {
  step("Release files");
  for (const file of files) copyFileSync(file, join(out, assetName(basename(file))));
  rmSync(join(out, ".linux"), { recursive: true, force: true });
  if (!options.candidate) checkUpdateSignatures(out, publicKey);
  if (options.gpgKey) {
    for (const name of readdirSync(out).filter((item) => /\.(deb|AppImage)$/.test(item))) gpgSign(join(out, name), options.gpgKey);
  }
  if (!options.candidate && options.platforms.length === 2) {
    run(process.execPath, [join(root, "scripts", "latest-json.mjs"), out, tag], { label: "latest.json" });
  }
  const sbom = run("docker", [
    "run", "--rm", "--mount", `type=bind,source=${out},target=/release,readonly`, syftImage,
    "scan", "dir:/release", "--source-name", "VDS-Guardian", "--source-version", version, "--output", "spdx-json", "--quiet",
  ], { capture: true, label: "SBOM (syft)" });
  writeFileSync(join(out, `VDS-Guardian-${tag}.spdx.json`), `${sbom}\n`);
  const names = readdirSync(out).filter((name) => name !== "SHA256SUMS" && name !== "SHA256SUMS.asc");
  writeFileSync(join(out, "SHA256SUMS"), checksumLines(names.map((name) => ({ name, digest: sha256(join(out, name)) }))));
  if (options.gpgKey) gpgSign(join(out, "SHA256SUMS"), options.gpgKey);
}

function upload(out, options, tag) {
  step(options.publish ? `GitHub release ${tag}, published` : `GitHub release ${tag}, draft`);
  const files = readdirSync(out).map((name) => join(out, name));
  run("gh", [
    "release", "create", tag, ...files, "--repo", repository, "--title", `VDS Guardian ${tag}`, "--generate-notes", "--verify-tag",
    ...(options.publish ? [] : ["--draft"]), ...(options.prerelease ? ["--prerelease"] : []),
  ], { label: "gh release create" });
}

/** The default folder under target/ is the script's own and is made afresh; one given by --out must be empty. */
function outputFolder(options, tag) {
  if (options.out) {
    const out = resolve(options.out);
    if (existsSync(out) && readdirSync(out).length > 0) throw new Stop(`--out ${out} is not empty.`);
    mkdirSync(out, { recursive: true });
    return out;
  }
  const out = join(root, "target", "release-local", options.candidate ? `${tag}-candidate` : tag);
  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  return out;
}

async function main() {
  let options;
  try {
    options = parseOptions(process.argv.slice(2));
  } catch (error) {
    throw new Stop(`${error.message}\n\n${usage}`);
  }
  if (options.help) return console.log(usage);
  const version = readVersion();
  const tag = `v${version}`;
  const publicKey = JSON.parse(readFileSync(join(desktop, "src-tauri", "tauri.conf.json"), "utf8")).plugins?.updater?.pubkey?.trim() ?? "";
  if (!options.candidate && !publicKey) {
    throw new Stop("plugins.updater.pubkey in apps/desktop/src-tauri/tauri.conf.json is empty: installed apps could never update (docs/RELEASE_SIGNING.md).");
  }
  preflight(options, tag);
  const env = options.candidate ? process.env : await updaterEnvironment(options, publicKey);
  const out = outputFolder(options, tag);
  gates(options);
  const files = [];
  if (options.platforms.includes("windows")) files.push(...buildWindows(options, env));
  if (options.platforms.includes("linux")) files.push(...buildLinux(options, env, out));
  assemble(files, out, options, tag, version, publicKey);
  if (options.release) upload(out, options, tag);
  console.log(`\n${options.candidate ? "Unsigned candidate, never to be published" : `Release ${tag}`}: ${out}`);
  for (const name of readdirSync(out)) console.log(`  ${name}`);
  if (!options.candidate) {
    if (!options.authenticode) console.log("The Windows installers carry no Authenticode signature (--unsigned-installers).");
    if (!options.gpgKey) console.log("The Linux packages and SHA256SUMS carry no OpenPGP signature (--unsigned-installers).");
  }
  return undefined;
}

main().catch((error) => {
  console.error(`\nRelease stopped: ${error instanceof Error ? error.message : error}`);
  process.exit(1);
});
