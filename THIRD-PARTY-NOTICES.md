# Third-party notices

VDS Guardian is licensed under the Apache License 2.0 (`LICENSE`). The desktop interface ships the
following third-party works, which come with ProAnima Brand and are copied into
`apps/desktop/src/brand/` by `scripts/brand-assets.mjs`. Their licences travel with them in the
same folder.

| Work | Used for | Licence | Licence text |
| --- | --- | --- | --- |
| Inter (The Inter Project Authors) | interface font | SIL Open Font License 1.1 | `apps/desktop/src/brand/fonts/OFL-Inter.txt` |
| JetBrains Mono (The JetBrains Mono Project Authors) | monospace font for paths and values | SIL Open Font License 1.1 | `apps/desktop/src/brand/fonts/OFL-JetBrainsMono.txt` |
| Lucide icons, 1.88.0 (Lucide Icons and Contributors; parts from Feather, Cole Bemis) | interface icons, `apps/desktop/src/brand/pa-icons.js` | ISC; the Feather part under MIT | `apps/desktop/src/brand/LICENSE-Lucide.txt` |

The Rust crates and npm packages built into the application are listed with their licence texts
in Settings > About > Third-party licences. `scripts/third-party.mjs` gathers them from
`Cargo.lock` and `package-lock.json` for the machine that builds the installer; the `tauri:build`
scripts run it before every installer build.

The Windows installer is ProAnima Setup, the studio's installer (ADR 0027). It is built from
`eframe`, `png`, `serde`, `toml` and `windows` (MIT OR Apache-2.0), `zstd` (BSD-3-Clause) and
`winresource` (MIT, at build time), and draws with Inter (SIL Open Font License 1.1) and Lucide
icons (ISC).
