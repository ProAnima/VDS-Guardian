// Whether this copy of the client core is the brand's, byte for byte (line endings aside).
//   node <the copy's folder>/check.mjs
// A copy is never edited in a product: a change is made in the brand's client/ and copied again.
import { createHash } from 'node:crypto';
import { existsSync, readdirSync, readFileSync, realpathSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

export const STAMP = 'BRAND.json';
const SKIP = new Set([STAMP, 'target', '.gitignore', 'Cargo.lock']);

/** Every file of the core: its path with `/` and the hash of its text. */
export function hashes(root, at = '') {
  const found = {};
  for (const entry of readdirSync(join(root, at), { withFileTypes: true })) {
    if (at === '' && SKIP.has(entry.name)) continue;
    const path = at ? `${at}/${entry.name}` : entry.name;
    if (entry.isDirectory()) Object.assign(found, hashes(root, path));
    else found[path] = createHash('sha256').update(readFileSync(join(root, path), 'utf8').replaceAll('\r\n', '\n')).digest('hex');
  }
  return found;
}

/** What differs from the stamp; an empty list when nothing does. */
export function differences(root) {
  if (!existsSync(join(root, STAMP))) return [`${STAMP} is missing`];
  const { files } = JSON.parse(readFileSync(join(root, STAMP), 'utf8'));
  const here = hashes(root);
  return [...new Set([...Object.keys(files), ...Object.keys(here)])].filter((path) => files[path] !== here[path]).sort();
}

// Node gives this file's real path and the one that was typed: through a link they differ, and the
// check would pass without running.
if (process.argv[1] && realpathSync(process.argv[1]) === realpathSync(fileURLToPath(import.meta.url))) {
  const root = dirname(fileURLToPath(import.meta.url));
  const changed = differences(root);
  if (changed.length) {
    console.error(`The client core differs from ProAnima Brand's:\n  ${changed.join('\n  ')}\nChange it in the brand (client/) and copy it again: node scripts/client-copy.mjs <folder>`);
    process.exit(1);
  }
  console.log(`Client core of ProAnima Brand ${JSON.parse(readFileSync(join(root, STAMP), 'utf8')).brand}: unchanged`);
}
