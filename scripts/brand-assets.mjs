#!/usr/bin/env node
// Takes the desktop app's brand files from a checkout of ProAnima Brand and records the copy.
//
//   node scripts/brand-assets.mjs <path to proanima-brand>   copy and record
//   node scripts/brand-assets.mjs --check                    compare the copy with its record
//
// Writes into apps/desktop, text with LF line endings (as .gitattributes sets), binaries as they are:
//   src/brand/proanima.css            tokens: surfaces, text, state and data colours, the product accent, tempo
//   src/brand/proanima-motion.css     curves, the core and its states, reduced motion
//   src/brand/pa-icons.js, .d.ts      the brand's UI icons (Lucide), used by components/Icon.tsx
//   src/brand/pa-lang.js, .d.ts       the set of languages and the language choice, used by i18n/
//   src/brand/l10n/<code>.json        the studio's shared strings in every language of the set
//   src/brand/LICENSE-Lucide.txt      the licence of those icons (ISC, Feather icons MIT)
//   src/brand/vds-guardian-small.svg  the product tile, the mark in the sidebar
//   src/brand/fonts/                  Inter and JetBrains Mono with their licences
//   src-tauri/icons/                  the app icon of the bundle: the files tauri.conf.json names, plus 64x64 and icon.png
//   src/brand/brand.json              the record: brand version and the SHA-256 of every file above
//
// The copy is never edited by hand: a colour, icon, font or duration changes in the brand first.
// No third-party packages, no network.
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, extname, join, resolve } from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const desktop = join(root, "apps", "desktop");
const recordPath = join(desktop, "src", "brand", "brand.json");

// file in the brand -> file in apps/desktop. Files that carry the brand version are checked for it.
const VERSIONED = [
  ["dist/css/proanima.css", "src/brand/proanima.css"],
  ["dist/css/proanima-motion.css", "src/brand/proanima-motion.css"],
  ["dist/web/pa-icons.js", "src/brand/pa-icons.js"],
  ["dist/web/pa-icons.d.ts", "src/brand/pa-icons.d.ts"],
  ["dist/web/pa-lang.js", "src/brand/pa-lang.js"],
];
const LANGUAGES = ["ru", "en", "de", "fr", "es", "pt-BR", "zh-Hans", "ja", "ko", "hi", "ar"];
const PLAIN = [
  ["dist/web/pa-lang.d.ts", "src/brand/pa-lang.d.ts"],
  ...LANGUAGES.map((code) => [`dist/l10n/proanima-common.${code}.json`, `src/brand/l10n/${code}.json`]),
  ["vendor/lucide/LICENSE", "src/brand/LICENSE-Lucide.txt"],
  ["icons/products/vds-guardian-small.svg", "src/brand/vds-guardian-small.svg"],
  ["icons/platform/vds-guardian/png/vds-guardian-32.png", "src-tauri/icons/32x32.png"],
  ["icons/platform/vds-guardian/png/vds-guardian-64.png", "src-tauri/icons/64x64.png"],
  ["icons/platform/vds-guardian/png/vds-guardian-128.png", "src-tauri/icons/128x128.png"],
  ["icons/platform/vds-guardian/png/vds-guardian-256.png", "src-tauri/icons/128x128@2x.png"],
  ["icons/platform/vds-guardian/png/vds-guardian-512.png", "src-tauri/icons/icon.png"],
  ["icons/platform/vds-guardian/vds-guardian.ico", "src-tauri/icons/icon.ico"],
  ["icons/platform/vds-guardian/vds-guardian.icns", "src-tauri/icons/icon.icns"],
];
// file in the brand, file here, the copyright line of its licence
const FONTS = [
  ["Inter-opsz-wght.ttf", "Inter", "Copyright 2016 The Inter Project Authors (https://github.com/rsms/inter)"],
  ["JetBrainsMono-wght.ttf", "JetBrainsMono", "Copyright 2020 The JetBrains Mono Project Authors (https://github.com/JetBrains/JetBrainsMono)"],
];

const TEXT = new Set([".css", ".js", ".ts", ".txt", ".svg", ".json", ".md", ""]);
const isText = (path) => TEXT.has(extname(path));
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const unixText = (path) => readFileSync(path, "utf8").replace(/\r\n/g, "\n");
const read = (path) => (isText(path) ? Buffer.from(unixText(path), "utf8") : readFileSync(path));

function fail(message) {
  console.error(message);
  process.exit(1);
}

function brandVersion(files) {
  const found = VERSIONED.map(([, here]) => /^(?:\/\*|\/\/) ProAnima [^\n]*? (\d+\.\d+\.\d+) /.exec(files.get(here).toString("utf8"))?.[1]);
  if (!found[0] || found.some((version) => version !== found[0])) {
    fail(`The brand's generated files carry different versions (${found.join(", ")}): rebuild the brand first.`);
  }
  return found[0];
}

function collect(brand) {
  const files = new Map();
  for (const [source, here] of [...VERSIONED, ...PLAIN]) files.set(here, read(join(brand, source)));
  // The SIL Open Font License 1.1 itself: the brand's copy without its first (copyright) line.
  const ofl = unixText(join(brand, "fonts", "OFL-CormorantGaramond.txt")).split("\n").slice(1).join("\n");
  for (const [source, name, copyright] of FONTS) {
    files.set(`src/brand/fonts/${name}.ttf`, readFileSync(join(brand, "fonts", source)));
    files.set(`src/brand/fonts/OFL-${name}.txt`, Buffer.from(`${copyright}\n${ofl}`, "utf8"));
  }
  return files;
}

function copy(brand) {
  const files = collect(brand);
  const version = brandVersion(files);
  const record = { source: "ProAnima Brand", version, product: "vds-guardian", files: {} };
  for (const [here, bytes] of files) {
    mkdirSync(dirname(join(desktop, here)), { recursive: true });
    writeFileSync(join(desktop, here), bytes);
    record.files[here] = sha256(bytes);
  }
  writeFileSync(recordPath, `${JSON.stringify(record, null, 2)}\n`);
  console.log(`ProAnima Brand ${version}: ${files.size} files written to apps/desktop`);
}

function check() {
  const record = JSON.parse(readFileSync(recordPath, "utf8"));
  const changed = Object.entries(record.files).filter(([here, hash]) => sha256(read(join(desktop, here))) !== hash);
  if (changed.length > 0) fail(`The brand copy differs from its record: ${changed.map(([here]) => here).join(", ")}`);
  console.log(`ProAnima Brand ${record.version}: the copy matches its record (${Object.keys(record.files).length} files)`);
}

const argument = process.argv[2];
if (!argument) fail("Usage: node scripts/brand-assets.mjs <path to proanima-brand> | --check");
if (argument === "--check") check();
else copy(resolve(argument));
