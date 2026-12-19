#!/usr/bin/env bash
# The Linux half of a local release, run inside the image of scripts/release/linux.Dockerfile by
# scripts/release-local.mjs once the source is unpacked in /work. Builds the DEB and AppImage
# with the same script as CI, checks the bundle contract and copies the packages to /out.
#
#   linux-bundles.sh [--verify] [--updater]
#
# --verify   runs `npm run verify` on Linux first (the Linux half of the release gate).
# --updater  builds with src-tauri/tauri.updater.json, so each package gets its update signature;
#            needs TAURI_SIGNING_PRIVATE_KEY (and TAURI_SIGNING_PRIVATE_KEY_PASSWORD) set.
set -euo pipefail

verify=false
updater=false
for argument in "$@"; do
  case "$argument" in
    --verify) verify=true ;;
    --updater) updater=true ;;
    *) echo "usage: linux-bundles.sh [--verify] [--updater]" >&2; exit 2 ;;
  esac
done

cd /work
# The key is handed only to the build step, as in release.yml: installs and tests never see it.
key="${TAURI_SIGNING_PRIVATE_KEY:-}"
password="${TAURI_SIGNING_PRIVATE_KEY_PASSWORD:-}"
unset TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD

# The target folder is a cache kept between releases; packages of an earlier build must not count.
rm -rf target/release/bundle
npm ci --no-audit --no-fund
if $verify; then
  npm run verify
fi

if $updater; then
  [[ -n $key ]] || { echo "TAURI_SIGNING_PRIVATE_KEY is not set." >&2; exit 1; }
  TAURI_SIGNING_PRIVATE_KEY="$key" TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$password" \
    npm run tauri:build:linux --workspace @vds-guardian/desktop -- --config src-tauri/tauri.updater.json
  bash scripts/check-linux-bundles.sh --updater
else
  npm run tauri:build:linux --workspace @vds-guardian/desktop
  bash scripts/check-linux-bundles.sh
fi

find target/release/bundle/deb target/release/bundle/appimage -maxdepth 1 -type f \
  \( -name '*.deb' -o -name '*.deb.sig' -o -name '*.AppImage' -o -name '*.AppImage.sig' \) \
  -exec cp -t /out {} +
echo "Linux packages copied out:"
ls -l /out
