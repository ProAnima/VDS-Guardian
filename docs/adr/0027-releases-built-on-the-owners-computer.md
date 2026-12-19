# ADR 0027: Releases built on the owner's computer

Status: accepted (2026-12-19). Changes where ADR 0014 builds releases; its
signing, checksum and SBOM rules stay.

## Context

The studio builds its releases on the owner's Windows computer and never in
GitHub Actions. ADR 0014 had the tag workflow build, sign and publish them.
Updates (ADR 0025) install only what the updater key signed, and that key's
private half must stay out of the repository (`sec-upd-key`).

## Decision

- `scripts/release-local.mjs` builds a release from a clean checkout of its
  `v*` tag: `npm run verify` and the SSH and clean-room drills on Windows, the
  Windows installers natively, the Linux packages and the Linux `verify` in an
  Ubuntu 24.04 container (`scripts/release/linux.Dockerfile`, base images
  pinned by digest, unprivileged user, no secret in a layer). Both platforms
  use the same `tauri:build:*` scripts as CI.
- The owner gives the updater key as a file or an environment variable. It
  reaches the Tauri CLI and the container only through environment variables,
  never argv, a file in the repository or the log. A probe file is signed and
  checked against `plugins.updater.pubkey` before any build. After Authenticode
  and renaming, every installer's update signature is verified as the app will
  verify it (key id, Ed25519 over BLAKE2b-512, trusted comment).
- Authenticode uses a certificate from the Windows certificate store by
  thumbprint; OpenPGP uses a key from the local keyring. A release without
  them needs the explicit `--unsigned-installers`.
- The release folder holds the packages, their signatures, `latest.json`, an
  SPDX SBOM (Syft, pinned image) and `SHA256SUMS`, made last and OpenPGP-signed
  when a key is given. Asset names carry no spaces, so GitHub keeps them as
  `latest.json` and `SHA256SUMS` name them.
- `gh release create` runs only with `--upload` (draft) or `--publish`, and
  refuses a tag that GitHub does not have as it is here or that already has a
  release.
- `.github/workflows/release.yml` stays unchanged; without its GitHub secrets
  it stops before publishing.

## Consequences

- Local releases carry no GitHub build-provenance attestation; trust rests on
  the update signature, Authenticode, OpenPGP and `SHA256SUMS`.
- The owner's computer is part of the supply chain: keep it patched, the
  updater key on an encrypted disk with an offline copy.
- Linux packages and the SBOM need Docker.
- CI `package-smoke` and the release check Linux packages with the same
  `scripts/check-linux-bundles.sh`.
