# Releasing and signing

A release is built only by `.github/workflows/release.yml` from a pushed `v*`
tag. It fails closed: no secret, no updater key, no notes or a version that does
not match the tag, and nothing is published.

## Secrets

| Secret | Purpose |
| --- | --- |
| `WINDOWS_SIGNING_CERTIFICATE_BASE64` | Base64 of the Authenticode PFX |
| `WINDOWS_SIGNING_CERTIFICATE_PASSWORD` | Password for that PFX |
| `WINDOWS_TIMESTAMP_URL` | RFC 3161 timestamp service URL |
| `LINUX_GPG_PRIVATE_KEY_BASE64` | Base64 of the armored OpenPGP private key |
| `LINUX_GPG_PASSPHRASE` | Passphrase for the OpenPGP key |
| `TAURI_SIGNING_PRIVATE_KEY` | The minisign private key that signs updates (ADR 0025) |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Its password |
| `PROANIMA_BRAND_TOKEN` | Read-only access to `ProAnima/proanima-brand`, where the Windows installer's code lives (ADR 0027) |

The brand token is a fine-grained personal access token limited to that one
repository with Contents: read only. CI uses it for the Windows installer
smoke test; without it CI builds the app alone and a release fails.

The updater key pair is made once by a maintainer, on their own computer:

```powershell
npx.cmd tauri signer generate -w "$env:USERPROFILE\.tauri\vds-guardian.key"
```

The public key (the `.pub` file's content) goes into `plugins.updater.pubkey`
in `apps/desktop/src-tauri/tauri.conf.json` and is committed; the private key
and its password go only into the two secrets above and a safe offline copy.
Losing the private key means installed copies can no longer update themselves.

Keep the Windows certificate, the OpenPGP key and the updater key in separate
access-controlled stores, readable by the release workflow only.

## Making a release

1. The version is the same in `package.json`, `apps/desktop/package.json`,
   `tauri.conf.json` and the workspace `Cargo.toml`, and `CHANGELOG.md` has its
   section; `npm run verify` checks both.
2. `main` is green in CI, including the package smoke test on both platforms.
3. Push a signed tag: `git tag -s v0.1.0 -m "VDS Guardian 0.1.0"`, then
   `git push origin v0.1.0`.
4. The workflow runs verification and the clean-room drill, builds and signs
   the Windows installer (`VDS-Guardian-Setup-<version>.exe`, its programs
   signed before packing) and the Linux DEB and AppImage, writes
   `latest.json`, an SPDX SBOM, `SHA256SUMS` with its OpenPGP signature and a
   build-provenance attestation, and publishes the GitHub release with the
   changelog section as its notes.
5. In the ProAnima Hub console, promote the version into the `stable` or `beta`
   channel of `vds-guardian`, with a rollout share. Until then the hub offers
   it to nobody; installs that cannot reach the hub fall back to the GitHub
   release's `latest.json` on the stable channel.

## Checking a download

Release assets are flattened before `SHA256SUMS` is made, so their names match
what is downloaded. On Windows, check an installer and its publisher before
running it:

```powershell
.\scripts\verify-release-artifact.ps1 -InstallerPath .\VDS-Guardian-Setup-0.1.0.exe -ChecksumsPath .\SHA256SUMS -ExpectedPublisher "ProAnima"
```

`gh attestation verify <asset> -R ProAnima/VDS-Guardian` shows where a file was
built.

## Before the secrets exist

`npm run tauri:build:windows --workspace @vds-guardian/desktop` (and
`tauri:build:linux`) make unsigned installers under `target/release/bundle` for
local checks; the Windows one needs a `proanima-brand` checkout next to this
repository (or `PROANIMA_BRAND`). They are never published and are no evidence
for the signed smoke test.
