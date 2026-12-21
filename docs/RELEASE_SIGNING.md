# Releasing and signing

A release is built only by `.github/workflows/release.yml` from a pushed `v*`
tag. It fails closed: no secret, no updater key, no notes or a version that does
not match the tag, and nothing is published.

## Secrets

| Secret | Purpose |
| --- | --- |
| `WINDOWS_SIGNING_CERTIFICATE_BASE64` | Base64 of the Authenticode PFX (only with `WINDOWS_AUTHENTICODE=on`) |
| `WINDOWS_SIGNING_CERTIFICATE_PASSWORD` | Password for that PFX (the same) |
| `WINDOWS_TIMESTAMP_URL` | RFC 3161 timestamp service URL (the same) |
| `LINUX_GPG_PRIVATE_KEY_BASE64` | Base64 of the armored OpenPGP private key |
| `LINUX_GPG_PASSPHRASE` | Passphrase for the OpenPGP key |
| `TAURI_SIGNING_PRIVATE_KEY` | The minisign private key that signs updates (ADR 0025) |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Its password |
| `PROANIMA_BRAND_DEPLOY_KEY` | Private half of a read-only deploy key of `ProAnima/proanima-brand`, where the Windows installer's code lives (ADR 0027) |

Authenticode runs only when the repository variable `WINDOWS_AUTHENTICODE` is
`on`. The project has no code-signing certificate yet, so 0.1.0 is released
without it (ADR 0014): Windows SmartScreen names no publisher, and the
installer is covered by its update signature and the signed `SHA256SUMS`.

The OpenPGP release key signs the Linux bundles and `SHA256SUMS`. Its public
half is [`release-signing-key.asc`](release-signing-key.asc), fingerprint
`10E5 F2DA 25D7 30F6 77BA  CC72 D1CD 552E 7DFD 514A`, made on 21 December 2026 and valid until
20 December 2029. The secret key (passphrase-protected) and its passphrase are
in `%USERPROFILE%\.tauri` on the maintainer's computer as
`vds-guardian-release-gpg.asc` and `.password`, beside the updater key. The
workflow checks every signature it makes against the committed public key. To
extend the key, import it, `gpg --quick-set-expire <fingerprint> 3y`, then
commit the exported public key and update the secret.

The brand deploy key (titled "VDS-Guardian CI (read-only)" on
`proanima-brand`) reads that one repository and nothing else. CI uses it for
the Windows installer smoke test; without it CI builds the app alone and a
release fails. A new pair replaces it: `ssh-keygen -t ed25519`, the public half
as a read-only deploy key there, the private half into the secret.

The updater key pair was made on 21 December 2026 on the maintainer's computer,
in `%USERPROFILE%\.tauri` as `vds-guardian-updater.key`, its `.pub` and its
`.password`, the way the studio keeps its other update keys:

```powershell
npx.cmd tauri signer generate -w "$env:USERPROFILE\.tauri\vds-guardian-updater.key"
```

The public key (the `.pub` file's content) is `plugins.updater.pubkey` in
`apps/desktop/src-tauri/tauri.conf.json`; the private key and its password are
only in the two secrets above, that folder and a safe offline copy. Losing the
private key means installed copies can no longer update themselves.

Keep the Windows certificate, the OpenPGP key and the updater key in separate
access-controlled stores, readable by the release workflow only.

## Making a release

1. The version is the same in `package.json`, `apps/desktop/package.json`,
   `tauri.conf.json` and the workspace `Cargo.toml`, and `CHANGELOG.md` has its
   section; `npm run verify` checks both.
2. `main` is green in CI, including the package smoke test on both platforms.
3. Push an annotated tag, signed when the maintainer has a signing key:
   `git tag -a v0.1.0 -m "VDS Guardian 0.1.0"` (or `-s`), then
   `git push origin v0.1.0`.
4. The workflow runs verification and the clean-room drill, builds the
   Windows installer (`VDS-Guardian-Setup-<version>.exe`, Authenticode on its
   programs and on it when that is on) with its update signature, and the
   Linux DEB and AppImage with OpenPGP signatures, writes
   `latest.json`, an SPDX SBOM, `SHA256SUMS` with its OpenPGP signature and a
   build-provenance attestation, and publishes the GitHub release with the
   changelog section as its notes.
5. In the ProAnima Hub console, promote the version into the `stable` or `beta`
   channel of `vds-guardian`, with a rollout share. Until then the hub offers
   it to nobody; installs that cannot reach the hub fall back to the GitHub
   release's `latest.json` on the stable channel.

## Checking a download

Release assets are flattened before `SHA256SUMS` is made, and named as GitHub
serves them (a space becomes a dot, as in `VDS.Guardian_0.1.1_amd64.deb`), so
their names match what is downloaded. First check `SHA256SUMS` with the release key (its
fingerprint is above):

```powershell
gpg --import release-signing-key.asc
gpg --verify SHA256SUMS.asc SHA256SUMS
```

Then, on Windows, check the installer against it before running it; add
`-ExpectedPublisher "ProAnima"` once releases carry Authenticode:

```powershell
.\scripts\verify-release-artifact.ps1 -InstallerPath .\VDS-Guardian-Setup-0.1.0.exe -ChecksumsPath .\SHA256SUMS
```

On Linux, `sha256sum -c --ignore-missing SHA256SUMS`, and
`gpg --verify <bundle>.asc <bundle>` for the DEB or AppImage.

`gh attestation verify <asset> -R ProAnima/VDS-Guardian` shows where a file was
built.

## Before the secrets exist

`npm run tauri:build:windows --workspace @vds-guardian/desktop` (and
`tauri:build:linux`) make unsigned installers under `target/release/bundle` for
local checks; the Windows one needs a `proanima-brand` checkout next to this
repository (or `PROANIMA_BRAND`). They are never published and are no evidence
for the signed smoke test.
