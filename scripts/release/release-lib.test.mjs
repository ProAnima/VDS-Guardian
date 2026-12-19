// Tests of the local release's pure parts: `node --test scripts/release/release-lib.test.mjs`
// (a step of `npm run verify`). No key is made here: the Ed25519 values are the public test
// vector "TEST 2" of RFC 8032, section 7.1.

import assert from "node:assert/strict";
import { test } from "node:test";
import {
  assetName, cargoWorkspaceVersion, checksumLines, parseOptions, parsePublicKey, parseSignature, sharedVersion,
  signatureProblem,
} from "./release-lib.mjs";

const rfcPublicKey = Buffer.from("3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c", "hex");
const rfcSignature = Buffer.from(
  "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00",
  "hex",
);
const rfcMessage = Buffer.from([0x72]);
const keyId = Buffer.from("0123456789abcdef", "hex");

/** Tauri keeps minisign files base64-encoded once more: the config's pubkey and every `.sig`. */
const wrap = (lines) => Buffer.from(`${lines.join("\n")}\n`, "utf8").toString("base64");
const publicKeyText = (id = keyId) => wrap([
  "untrusted comment: minisign public key",
  Buffer.concat([Buffer.from("Ed"), id, rfcPublicKey]).toString("base64"),
]);
const signatureText = (id = keyId) => wrap([
  "untrusted comment: signature from tauri secret key",
  Buffer.concat([Buffer.from("Ed"), id, rfcSignature]).toString("base64"),
  "trusted comment: timestamp:1\tfile:probe",
  Buffer.alloc(64).toString("base64"),
]);

test("key ids read as minisign prints them", () => {
  assert.equal(parsePublicKey(publicKeyText()).keyId, "EFCDAB8967452301");
  assert.equal(parseSignature(signatureText()).keyId, "EFCDAB8967452301");
  assert.equal(parseSignature(signatureText()).trusted, "timestamp:1\tfile:probe");
});

test("a file signature is checked against the built-in key before the trusted comment", () => {
  // The file signature holds (RFC 8032 vector), so the check reaches the trusted comment, whose
  // signature here is zeros: refused there, never accepted.
  assert.equal(signatureProblem(rfcMessage, signatureText(), publicKeyText()), "the trusted comment is not signed");
  assert.equal(signatureProblem(Buffer.from([0x73]), signatureText(), publicKeyText()), "the signature does not match the file");
});

test("a signature by another key is refused by its key id", () => {
  const other = Buffer.from("fedcba9876543210", "hex");
  assert.match(signatureProblem(rfcMessage, signatureText(other), publicKeyText()), /^signed by key 1032547698BADCFE, the app trusts EFCDAB8967452301$/);
});

test("an empty or malformed key or signature is refused", () => {
  assert.equal(signatureProblem(rfcMessage, signatureText(), ""), "not a minisign public key");
  assert.equal(signatureProblem(rfcMessage, "bm90IGEgc2lnbmF0dXJl", publicKeyText()), "not a minisign signature");
});

test("asset names carry no spaces, which GitHub would turn into dots", () => {
  assert.equal(assetName("VDS Guardian_0.1.0_x64-setup.exe.sig"), "VDS-Guardian_0.1.0_x64-setup.exe.sig");
  assert.equal(assetName("VDS Guardian_0.1.0_amd64.AppImage"), "VDS-Guardian_0.1.0_amd64.AppImage");
});

test("checksums are sorted sha256sum lines", () => {
  const lines = checksumLines([{ name: "b.deb", digest: "22" }, { name: "a.msi", digest: "11" }]);
  assert.equal(lines, "11  a.msi\n22  b.deb\n");
});

test("one version across the manifests, or none", () => {
  assert.equal(sharedVersion({ "tauri.conf.json": "0.1.0", "Cargo.toml": "0.1.0" }), "0.1.0");
  assert.throws(() => sharedVersion({ "tauri.conf.json": "0.1.0", "Cargo.toml": "0.2.0" }), /versions differ/);
  assert.throws(() => sharedVersion({ "tauri.conf.json": "latest" }), /not a release version/);
  const cargo = "[workspace]\nmembers = []\n\n[workspace.package]\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace.dependencies]\nversion = \"9\"\n";
  assert.equal(cargoWorkspaceVersion(cargo), "0.1.0");
});

test("options refuse anything that would publish less than a release", () => {
  assert.deepEqual(parseOptions([]).platforms, ["windows", "linux"]);
  assert.equal(parseOptions(["--upload"]).release, true);
  assert.deepEqual(parseOptions(["--candidate", "--platforms", "linux"]).platforms, ["linux"]);
  assert.throws(() => parseOptions(["--candidate", "--publish"]), /never uploaded/);
  assert.throws(() => parseOptions(["--skip-checks", "--upload"]), /not allowed/);
  assert.throws(() => parseOptions(["--upload", "--publish"]), /not both/);
  assert.throws(() => parseOptions(["--publish", "--platforms", "windows"]), /both platforms/);
  assert.throws(() => parseOptions(["--candidate", "--key-file", "x"]), /unsigned/);
  assert.throws(() => parseOptions(["--platforms", "macos"]), /windows, linux/);
  assert.throws(() => parseOptions(["--key-file"]), /needs a value/);
  assert.throws(() => parseOptions(["--sign"]), /unknown option/);
});
