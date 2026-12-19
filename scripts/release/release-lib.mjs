// Pure parts of the local release (scripts/release-local.mjs), kept apart so they are tested:
// options, versions, asset names, checksums and the update signature check (ADR 0025).

import { createHash, createPublicKey, verify } from "node:crypto";

export const usage = `Builds a VDS Guardian release on this computer (docs/RELEASE_SIGNING.md).

  npm run release:local -- [options]          (npm.cmd on Windows)

Options:
  --candidate              Unsigned packages to try the path; needs no key, uploads nothing.
  --key-file <path>        The updater private key file. Otherwise TAURI_SIGNING_PRIVATE_KEY_PATH,
                           otherwise TAURI_SIGNING_PRIVATE_KEY (the key text).
  --key-password-file <path>
                           A file holding the key's password. Otherwise
                           TAURI_SIGNING_PRIVATE_KEY_PASSWORD, otherwise a hidden prompt.
  --platforms <list>       windows,linux (default) or one of them.
  --authenticode <sha1>    Sign the Windows installers with this certificate from the Windows
                           certificate store (needs WINDOWS_TIMESTAMP_URL or --timestamp-url).
  --timestamp-url <url>    RFC 3161 timestamp service for Authenticode.
  --gpg-key <id>           Sign the DEB, the AppImage and SHA256SUMS with this OpenPGP key.
  --unsigned-installers    Release without Authenticode and OpenPGP signatures (an early beta).
  --skip-checks            Skip npm run verify and the drills; not with --upload or --publish.
  --skip-drills            Skip only the Docker SSH and clean-room drills.
  --upload                 Create the GitHub release as a draft with gh.
  --publish                Create the GitHub release published at once with gh.
  --prerelease             Mark the GitHub release as a pre-release.
  --out <folder>           Output folder (default target/release-local/<tag>).
  --help                   This text.
`;

const valueOptions = new Map([
  ["--key-file", "keyFile"], ["--key-password-file", "keyPasswordFile"], ["--platforms", "platforms"],
  ["--authenticode", "authenticode"], ["--timestamp-url", "timestampUrl"], ["--gpg-key", "gpgKey"], ["--out", "out"],
]);
const flagOptions = new Map([
  ["--candidate", "candidate"], ["--unsigned-installers", "unsignedInstallers"], ["--skip-checks", "skipChecks"],
  ["--skip-drills", "skipDrills"], ["--upload", "upload"], ["--publish", "publish"], ["--prerelease", "prerelease"],
  ["--help", "help"],
]);

/** Parses the command line and refuses combinations that would publish less than a release. */
export function parseOptions(argv) {
  const options = { platforms: ["windows", "linux"] };
  for (let index = 0; index < argv.length; index += 1) {
    const argument = argv[index];
    if (flagOptions.has(argument)) {
      options[flagOptions.get(argument)] = true;
    } else if (valueOptions.has(argument)) {
      const value = argv[index + 1];
      if (value === undefined || value.startsWith("--")) throw new Error(`${argument} needs a value`);
      options[valueOptions.get(argument)] = value;
      index += 1;
    } else {
      throw new Error(`unknown option ${argument}`);
    }
  }
  if (typeof options.platforms === "string") {
    options.platforms = [...new Set(options.platforms.split(",").map((item) => item.trim()))];
  }
  const unknown = options.platforms.filter((item) => item !== "windows" && item !== "linux");
  if (unknown.length > 0 || options.platforms.length === 0) throw new Error("--platforms takes windows, linux or both");
  options.release = Boolean(options.upload || options.publish);
  if (options.upload && options.publish) throw new Error("choose --upload (draft) or --publish, not both");
  if (options.release && options.candidate) throw new Error("a candidate is never uploaded");
  if (options.release && options.skipChecks) throw new Error("--skip-checks is not allowed with --upload or --publish");
  if (options.release && options.platforms.length !== 2) throw new Error("an uploaded release carries both platforms");
  if (options.candidate && (options.authenticode || options.gpgKey || options.keyFile)) {
    throw new Error("a candidate is unsigned: drop --authenticode, --gpg-key and --key-file");
  }
  return options;
}

/** The one version of the app, which tauri.conf.json, Cargo.toml and both package.json must share. */
export function sharedVersion(sources) {
  const versions = new Set(Object.values(sources));
  if (versions.size !== 1) {
    const listed = Object.entries(sources).map(([file, version]) => `${file} ${version}`).join(", ");
    throw new Error(`the versions differ: ${listed}`);
  }
  const [version] = versions;
  if (!/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(version ?? "")) throw new Error(`not a release version: ${version}`);
  return version;
}

/** The workspace version from the root Cargo.toml's [workspace.package] table. */
export function cargoWorkspaceVersion(text) {
  const table = /^\[workspace\.package\]\s*$([\s\S]*?)(?=^\[|(?![\s\S]))/m.exec(text)?.[1] ?? "";
  const version = /^version\s*=\s*"([^"]+)"/m.exec(table)?.[1];
  if (!version) throw new Error("Cargo.toml has no [workspace.package] version");
  return version;
}

/** GitHub turns spaces in asset names into dots; the release names its files itself instead. */
export function assetName(fileName) {
  return fileName.replace(/\s+/g, "-");
}

/** `sha256sum` lines for `{ name, digest }`, sorted by name, as `sha256sum -c` reads them. */
export function checksumLines(entries) {
  return [...entries]
    .sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0))
    .map(({ name, digest }) => `${digest}  ${name}\n`)
    .join("");
}

function minisignLines(base64Text) {
  const text = Buffer.from(base64Text.trim(), "base64").toString("utf8");
  // Only line ends are cut: the trusted comment is signed as written, tabs and spaces included.
  return text.split("\n").map((line) => line.replace(/\r$/, ""));
}

/** A minisign public key as Tauri stores it (base64 of the key file): its 8-byte id and Ed25519 key. */
export function parsePublicKey(base64Text) {
  const bytes = Buffer.from(minisignLines(base64Text)[1] ?? "", "base64");
  if (bytes.length !== 42 || bytes.subarray(0, 2).toString("latin1") !== "Ed") throw new Error("not a minisign public key");
  return { keyId: keyIdHex(bytes.subarray(2, 10)), key: bytes.subarray(10) };
}

/** A minisign signature as Tauri writes it to `.sig` (base64 of the signature file). */
export function parseSignature(base64Text) {
  const lines = minisignLines(base64Text);
  const bytes = Buffer.from(lines[1] ?? "", "base64");
  const algorithm = bytes.subarray(0, 2).toString("latin1");
  const trusted = lines[2]?.startsWith("trusted comment: ") ? lines[2].slice("trusted comment: ".length) : null;
  const global = Buffer.from(lines[3] ?? "", "base64");
  if (bytes.length !== 74 || (algorithm !== "Ed" && algorithm !== "ED") || trusted === null || global.length !== 64) {
    throw new Error("not a minisign signature");
  }
  return { algorithm, keyId: keyIdHex(bytes.subarray(2, 10)), signature: bytes.subarray(10), trusted, global };
}

/** minisign prints key ids as the little-endian 8 bytes in upper-case hex. */
function keyIdHex(bytes) {
  return Buffer.from(bytes).reverse().toString("hex").toUpperCase();
}

function ed25519(key) {
  return createPublicKey({ key: { kty: "OKP", crv: "Ed25519", x: key.toString("base64url") }, format: "jwk" });
}

/**
 * Checks an update signature the way the installed app will: same key id as the built-in public
 * key, the Ed25519 signature over the file (BLAKE2b-512 first for "ED"), and the trusted comment.
 * Returns null when it holds, otherwise the reason.
 */
export function signatureProblem(fileBytes, signatureText, publicKeyText) {
  let signature;
  let publicKey;
  try {
    signature = parseSignature(signatureText);
    publicKey = parsePublicKey(publicKeyText);
  } catch (error) {
    return error.message;
  }
  if (signature.keyId !== publicKey.keyId) return `signed by key ${signature.keyId}, the app trusts ${publicKey.keyId}`;
  const key = ed25519(publicKey.key);
  const message = signature.algorithm === "ED" ? createHash("blake2b512").update(fileBytes).digest() : fileBytes;
  if (!verify(null, message, key, signature.signature)) return "the signature does not match the file";
  const comment = Buffer.concat([signature.signature, Buffer.from(signature.trusted, "utf8")]);
  if (!verify(null, comment, key, signature.global)) return "the trusted comment is not signed";
  return null;
}
