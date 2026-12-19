#!/usr/bin/env bash
# The Linux bundle contract, checked by CI (package-smoke) and by the local release
# (scripts/release-local.mjs) on the output of `tauri:build:linux`:
# exactly one DEB and one AppImage, no RPM, both binaries installed by each package (the
# assistant server beside the app, ADR 0026), the third-party licences in the interface.
#
#   bash scripts/check-linux-bundles.sh [--updater]
#
# --updater also requires each package's update signature (`.sig`, ADR 0025).
set -euo pipefail

updater=false
case "${1:-}" in
  "") ;;
  --updater) updater=true ;;
  *) echo "usage: check-linux-bundles.sh [--updater]" >&2; exit 2 ;;
esac

fail() { echo "Linux bundle contract: $*" >&2; exit 1; }

bundle=target/release/bundle
mapfile -t debs < <(find "$bundle/deb" -maxdepth 1 -type f -name '*.deb' 2>/dev/null)
mapfile -t appimages < <(find "$bundle/appimage" -maxdepth 1 -type f -name '*.AppImage' 2>/dev/null)
[[ ${#debs[@]} -eq 1 && ${#appimages[@]} -eq 1 ]] \
  || fail "expected one DEB and one AppImage, found ${#debs[@]} and ${#appimages[@]}"
deb="${debs[0]}"
appimage="${appimages[0]}"
[[ -x $appimage ]] || fail "the AppImage is not executable"
[[ ! -d $bundle/rpm ]] || fail "an RPM was built"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

has_binaries() { # <label> <unpacked root>
  for binary in vds-guardian-desktop guardian-mcp; do
    [[ -f $2/usr/bin/$binary && -x $2/usr/bin/$binary ]] || fail "$1 has no executable /usr/bin/$binary"
  done
}

# Unpack the packages and look at the files themselves. Tauri writes DEB entries as `usr/bin/...`
# with no leading `./`, so a `dpkg-deb -c` listing matched against `/usr/bin/...` never matched.
dpkg-deb -x "$deb" "$work/deb"
has_binaries "the DEB" "$work/deb"
appimage_path="$(realpath "$appimage")"
(cd "$work" && "$appimage_path" --appimage-extract > /dev/null)
has_binaries "the AppImage" "$work/squashfs-root"

compgen -G 'apps/desktop/dist/assets/third-party-licences-*.js' > /dev/null \
  || fail "the interface does not carry the third-party licences"

if $updater; then
  for package in "$deb" "$appimage"; do
    [[ -s $package.sig ]] || fail "$(basename "$package") has no update signature"
  done
fi

echo "Linux bundle contract holds: $(basename "$deb"), $(basename "$appimage")"
