# Releases

Releases are built on the owner's Windows computer with
`scripts/release-local.mjs` (ADR 0027). GitHub Actions never build or publish
them. The script runs the same gate and platform build scripts as CI, signs
every installer for updates (ADR 0025), adds Authenticode and OpenPGP
signatures when it is given them (ADR 0014), writes `latest.json`, an SPDX
SBOM and `SHA256SUMS`, and talks to GitHub only when asked to with `--upload`
or `--publish`.

```powershell
npm.cmd run release:local -- --help
```

## Once: what the computer needs

- Node.js 22 or newer, Git, Rust through rustup (the repository pins 1.96.0),
  the Visual Studio C++ build tools that Tauri needs on Windows.
- Docker Desktop, running: the Linux packages are built in a container
  (`scripts/release/linux.Dockerfile`) and the SBOM comes from a pinned Syft
  image. The first Linux build takes a while; later ones reuse the Docker
  volumes `vds-guardian-release-cargo`, `vds-guardian-release-target` and
  `vds-guardian-release-npm`.
- `gh` signed in to the ProAnima account (or `GH_TOKEN` set to its token), for
  `--upload` and `--publish` only.
- For Authenticode: the code-signing certificate in the Windows certificate
  store (or on its hardware token) and `signtool.exe` from the Windows SDK.
- For OpenPGP: the release key in the keyring of the `gpg` on `PATH`
  (`GPG_PROGRAM` names another one).

## Once: the updater key pair

`plugins.updater.pubkey` in `apps/desktop/src-tauri/tauri.conf.json` is empty
today, so an installed app never updates, and the release script refuses to
build a signed release. The owner makes the key pair once, on their own
computer:

1. In the repository, after `npm.cmd ci`, generate it with the repository's
   pinned Tauri CLI:

   ```powershell
   New-Item -ItemType Directory -Force "$HOME\.tauri" | Out-Null
   npx.cmd tauri signer generate -w "$HOME\.tauri\vds-guardian-updater.key"
   ```

   It asks for a password: choose a strong one and keep it in the password
   manager. It writes the private key `vds-guardian-updater.key` and the public
   key `vds-guardian-updater.key.pub`. Both are text files, already base64.
2. Put the public key into the app: the whole content of the `.pub` file, as
   one line, becomes the value of `plugins.updater.pubkey` in
   `apps/desktop/src-tauri/tauri.conf.json`. Read it with
   `(Get-Content "$HOME\.tauri\vds-guardian-updater.key.pub" -Raw).Trim()`.
   Commit only that change and merge it to `main` before the release is
   tagged: the key is built into the app, and an app trusts only the key it
   was built with.
3. Keep the private key out of the repository (`*.key` is ignored, and the
   file stays in `$HOME\.tauri`). Keep an offline copy of the key and its
   password, and note who holds them (`sec-upd-key`). Without the key no
   installed app can be updated again; a new key reaches people only through
   a version they install by hand.
4. Give the private key to the release in one of these ways, checked in this
   order:
   - `--key-file "$HOME\.tauri\vds-guardian-updater.key"`;
   - `$env:TAURI_SIGNING_PRIVATE_KEY_PATH` set to that path;
   - `$env:TAURI_SIGNING_PRIVATE_KEY` set to the key file's text.

   The password comes from `$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, from a
   file given with `--key-password-file`, or else from a prompt that does not
   echo it.

The script signs a probe file first and checks it against the public key in
`tauri.conf.json`, so a wrong key or password stops it before the long builds.
The key reaches the Tauri CLI and the Linux container only through environment
variables (`docker run -e NAME` passes the value without putting it on the
command line); installs and tests run without it. It is never printed, never
written to the repository and never part of a command line.

## Making a release

1. Raise the version in `apps/desktop/src-tauri/tauri.conf.json`,
   `Cargo.toml` (`[workspace.package]`), `package.json` and
   `apps/desktop/package.json`, then refresh the lock files with
   `cargo update --workspace` and `npm.cmd install --package-lock-only`.
   Merge that to `main`. The script refuses versions that differ.
2. Tag the merged commit and push the tag:

   ```powershell
   git tag -a v0.1.0 -m "VDS Guardian 0.1.0"
   git push origin v0.1.0
   ```

3. Check the tag out with a clean tree and run the release:

   ```powershell
   git switch --detach v0.1.0
   npm.cmd run release:local -- --key-file "$HOME\.tauri\vds-guardian-updater.key" --upload --prerelease --unsigned-installers
   ```

   `--upload` creates a draft GitHub release; look it over and publish it on
   GitHub. `--publish` publishes at once. `--prerelease` marks it as a
   pre-release, as the first betas are. `--unsigned-installers` is needed while
   there is no Authenticode certificate or OpenPGP key (see below); with them,
   pass `--authenticode <thumbprint> --timestamp-url <url> --gpg-key <id>`
   instead.
4. ProAnima Hub reads the project's GitHub releases every hour; "Sync" on the
   project's Releases page reads them at once. Promote the version to the
   `beta` channel in the hub console (later `stable`). Installed apps on that
   channel then offer the update.

The MSI format takes only numbers in a pre-release part of the version
(`0.1.0-1`, never `0.1.0-beta.1`), so a beta keeps a plain version and is
marked with `--prerelease` and the hub's `beta` channel.

### What the script does

1. Preflight: one version across the four manifests; a clean tree whose HEAD
   carries the tag `v<version>`; Docker; the updater key against the public key
   (probe signature); the Authenticode and OpenPGP tools when asked for; for
   `--upload` and `--publish`, `gh` signed in, the tag on GitHub exactly as it
   is here and no release with that tag yet. Files of a published release are
   never replaced: a fix is a new version.
2. Gate on Windows: `npm ci`, `npm run verify`,
   `npm run test:integration:ssh`, `npm run test:integration:drill` (the drills
   use Docker). `--skip-drills` leaves the drills out; `--skip-checks` leaves
   the whole gate out and cannot be combined with an upload.
3. Windows: `tauri:build:windows` with `src-tauri/tauri.updater.json`, which
   writes the MSI, the NSIS setup and their `.sig` update signatures. With
   `--authenticode`, `signtool` signs and verifies both installers, and their
   update signatures are made again, because Authenticode changed the files.
4. Linux: the committed tree goes into the container as a `git archive`; it
   runs `npm ci`, `npm run verify`, `tauri:build:linux` with the updater
   configuration and `scripts/check-linux-bundles.sh --updater` (the CI check
   plus the update signatures), then hands out the DEB, the AppImage and their
   `.sig`.
5. Release files in `target/release-local/<tag>`: every package under a name
   without spaces (GitHub would turn spaces into dots), each update signature
   verified against the app's public key, `.asc` OpenPGP signatures of the DEB
   and AppImage with `--gpg-key`, `latest.json` (`scripts/latest-json.mjs`),
   `VDS-Guardian-<tag>.spdx.json`, and last `SHA256SUMS` (with
   `SHA256SUMS.asc` under `--gpg-key`).
6. With `--upload` or `--publish`: `gh release create <tag> ... --verify-tag
   --generate-notes`, as a draft unless `--publish`.

## Before the keys exist: a candidate

```powershell
npm.cmd run release:local -- --candidate
```

builds the same packages unsigned into `target/release-local/<tag>-candidate`,
with checksums and an SBOM but no `latest.json`. It needs no key and no tag,
takes uncommitted changes to tracked files, and can never upload. Candidates
are for trying the path and for smoke tests; they are never published and are
no signed-release evidence. `--platforms linux --skip-checks` gives the Linux
build and bundle check of the CI `package-smoke` job on this computer.

## Authenticode and OpenPGP

- `--authenticode <thumbprint>` names the certificate by its SHA-1 thumbprint
  in the Windows certificate store; a hardware token asks for its PIN itself,
  and no password reaches a command line. The timestamp service comes from
  `--timestamp-url` or `WINDOWS_TIMESTAMP_URL`.
- `--gpg-key <id>` signs with that key; `gpg-agent` asks for the passphrase.
  Every signature is verified at once.
- `--unsigned-installers` releases without them. Windows SmartScreen then
  warns before the installer runs, and people can only compare the file with
  `SHA256SUMS`. Updates are still signed and checked by the app.

On Windows, verify a signed installer and its publisher before running it:

```powershell
.\scripts\verify-release-artifact.ps1 -InstallerPath .\VDS-Guardian_0.1.0_x64-setup.exe -ChecksumsPath .\SHA256SUMS -ExpectedPublisher "ProAnima"
```

For an unsigned beta, compare `(Get-FileHash .\VDS-Guardian_0.1.0_x64-setup.exe).Hash`
with its line in `SHA256SUMS`.

## The tag workflow

`.github/workflows/release.yml` is still in the repository and unchanged.
Pushing a `v*` tag starts it whenever Actions run on the account. It needs the
GitHub secrets `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`,
`WINDOWS_SIGNING_CERTIFICATE_BASE64`, `WINDOWS_SIGNING_CERTIFICATE_PASSWORD`,
`WINDOWS_TIMESTAMP_URL`, `LINUX_GPG_PRIVATE_KEY_BASE64` and
`LINUX_GPG_PASSPHRASE`, and stops before publishing while they are missing.
With local releases, leave those secrets unset. It also differs from the local
path: it attests build provenance with GitHub, and it uploads package names
with spaces, which GitHub renames, so its `latest.json` links would not match
the uploaded files.

## CI packaging smoke

Ordinary CI still builds unsigned packages in the `package-smoke` job and never
uploads them. Windows checks one MSI and one NSIS setup, both unsigned, with
`guardian-mcp.exe` inside the MSI. Linux runs `scripts/check-linux-bundles.sh`:
one DEB and one AppImage, no RPM, `vds-guardian-desktop` and `guardian-mcp`
installed as executables in `/usr/bin` of both packages (they are unpacked and
looked at), and the third-party licences in the interface.
