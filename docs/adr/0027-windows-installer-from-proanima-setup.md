# ADR 0027: The Windows installer is ProAnima Setup

- Status: Accepted
- Date: 2026-12-20
- Amends: ADR 0014 (the Windows packages)

## Context

The studio standard builds every Windows installer from ProAnima Setup, the shared Rust
installer in `proanima-brand/setup` (rule `inst-source`): one per-user file, the product's
look and languages, update over an existing copy, the language handed to the app, a silent
mode for updates, an uninstaller that keeps data unless asked. Tauri's MSI and NSIS bundles
follow none of the studio's rules and speak none of its languages but English.

## Decision

Windows ships one file, `VDS-Guardian-Setup-<version>.exe`, built by
`scripts/windows-setup.mjs` from `tauri build --no-bundle` and the product manifest
`packaging/windows/setup.toml`: per user in `%LOCALAPPDATA%\Programs\VDS Guardian`, no
administrator rights, all eleven languages of the app, `guardian-mcp.exe` beside the app.

- The release workflow packs both programs (Authenticode on them and on the installer
  when it is on, ADR 0014), then makes the installer's updater signature; `latest.json`
  points the updater at it.
- The updater starts it with Tauri's switches (`/S /UPDATE /R /ARGS …`); the installer
  updates silently and starts the app again.
- The app takes the language picked in the installer once (`setup-choice.json`, setting
  `setup.handoff`).
- CI and the release check out `proanima-brand/setup` at a pinned commit
  (`.github/actions/proanima-setup`) with a read-only deploy key of that repository,
  `PROANIMA_BRAND_DEPLOY_KEY`.

## Consequences

- No MSI: deployment tools that need one use the silent mode (`/S`, `--dir`).
- The installer does not install the WebView2 runtime; Windows 11 has it, and so does an
  updated Windows 10.
- A change to the installer itself is made in the brand first, then the pinned commit moves.
- Without the brand key a fork's pull request builds the app but not the installer.
