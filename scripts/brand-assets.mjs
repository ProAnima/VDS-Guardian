#!/usr/bin/env node
// Takes the desktop interface's brand files from a checkout of ProAnima Brand and records the copy.
//
//   node scripts/brand-assets.mjs <path to proanima-brand>   copy and record
//   node scripts/brand-assets.mjs --check                    compare the copy with its record
//
// Copies into apps/desktop/src/brand/, unchanged apart from line endings (LF, as .gitattributes sets):
//   proanima.css          tokens: surfaces, text, state colours, the product accent, tempo
//   proanima-motion.css   curves, the core and its states, reduced motion
//   fonts/                Inter and JetBrains Mono with their licences
//   brand.json            the record: brand version and the SHA-256 of every file
//
// The copy is never edited by hand: a colour, font or duration changes in the brand first.
// No third-party packages, no network.
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const target = join(root, "apps", "desktop", "src", "brand");
const recordPath = join(target, "brand.json");

const STYLES = ["proanima.css", "proanima-motion.css"];
// file in the brand, file here, the copyright line of its licence
const FONTS = [
  ["Inter-opsz-wght.ttf", "Inter", "Copyright 2016 The Inter Project Authors (https://github.com/rsms/inter)"],
  ["JetBrainsMono-wght.ttf", "JetBrainsMono", "Copyright 2020 The JetBrains Mono Project Authors (https://github.com/JetBrains/JetBrainsMono)"],
];

const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const unixText = (path) => readFileSync(path, "utf8").replace(/\r\n/g, "\n");

function fail(message) {
  console.error(message);
  process.exit(1);
}

function brandVersion(styles) {
  const versions = styles.map((text) => /^\/\* ProAnima [^\n]*? (\d+\.\d+\.\d+) /.exec(text)?.[1]);
  if (!versions[0] || versions.some((version) => version !== versions[0])) {
    fail(`The brand's dist/css files carry different versions (${versions.join(", ")}): rebuild the brand first.`);
  }
  return versions[0];
}

function collect(brand) {
  const files = new Map();
  for (const name of STYLES) files.set(name, Buffer.from(unixText(join(brand, "dist", "css", name)), "utf8"));
  // The SIL Open Font License 1.1 itself: the brand's copy without its first (copyright) line.
  const ofl = unixText(join(brand, "fonts", "OFL-CormorantGaramond.txt")).split("\n").slice(1).join("\n");
  for (const [source, name, copyright] of FONTS) {
    files.set(`fonts/${name}.ttf`, readFileSync(join(brand, "fonts", source)));
    files.set(`fonts/OFL-${name}.txt`, Buffer.from(`${copyright}\n${ofl}`, "utf8"));
  }
  return files;
}

function copy(brand) {
  const files = collect(brand);
  const version = brandVersion(STYLES.map((name) => files.get(name).toString("utf8")));
  mkdirSync(join(target, "fonts"), { recursive: true });
  const record = { source: "ProAnima Brand", version, product: "vds-guardian", files: {} };
  for (const [name, bytes] of files) {
    writeFileSync(join(target, name), bytes);
    record.files[name] = sha256(bytes);
  }
  writeFileSync(recordPath, `${JSON.stringify(record, null, 2)}\n`);
  console.log(`ProAnima Brand ${version}: ${files.size} files written to apps/desktop/src/brand`);
}

function check() {
  const record = JSON.parse(readFileSync(recordPath, "utf8"));
  const changed = Object.entries(record.files).filter(([name, hash]) => {
    const text = !name.endsWith(".ttf");
    const bytes = text ? Buffer.from(unixText(join(target, name)), "utf8") : readFileSync(join(target, name));
    return sha256(bytes) !== hash;
  });
  if (changed.length > 0) fail(`The brand copy differs from its record: ${changed.map(([name]) => name).join(", ")}`);
  console.log(`ProAnima Brand ${record.version}: the copy matches its record (${Object.keys(record.files).length} files)`);
}

const argument = process.argv[2];
if (!argument) fail("Usage: node scripts/brand-assets.mjs <path to proanima-brand> | --check");
if (argument === "--check") check();
else copy(resolve(argument));
