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
- The app takes the language picked in the installer and the answer about statistics once
  (`setup-choice.json`, setting `setup.handoff`), before its first event. The studio's shared
  core reads the file (`apps/desktop/src-tauri/client`, a copy from the brand).
- CI and the release check out `proanima-brand/setup` at a pinned commit
  (`.github/actions/proanima-setup`) with a read-only deploy key of that repository,
  `PROANIMA_BRAND_DEPLOY_KEY`.

## Consequences

- No MSI: deployment tools that need one use the silent mode (`/S`, `--dir`).
- The app needs the WebView2 runtime. Since 0.1.2 the installer checks for it first and, on the
  person's click, gets it from Microsoft and runs it only with Microsoft's signature; a silent
  run downloads nothing and exits with code 4.
- Builds before 0.1.0 used Tauri's NSIS installer under the same uninstall key. Such a copy is
  recognised by its program's name, removed by its own uninstaller with data kept, and replaced
  in its folder. The key must therefore stay `VDS Guardian` and the program `vds-guardian.exe`.
- A change to the installer itself is made in the brand first, then the pinned commit moves.
- Without the brand key a fork's pull request builds the app but not the installer.
