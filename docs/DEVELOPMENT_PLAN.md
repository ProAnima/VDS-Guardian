# Development plan

Where VDS Guardian stands and what is left before it can be trusted as a
disaster-recovery tool. Decisions live in `docs/adr/`; this page only tracks
state. Updated 2026-12-18.

## Works today

Proven by `npm run verify`, the Docker drill against a real `sshd`, and Linux
and Windows CI:

- **Servers.** Enrollment by key, agent key or password with a confirmed host
  key, from one `user@host[:port]` field or `~/.ssh/config` (ADR 0017, 0018,
  0022); per-server backup status, health report (ADR 0019, 0020).
- **Server page** with Overview, Files, Docker, Backups and History (ADR 0021).
- **Backups.** Explorer selection of files and Docker mounts, optional SQLite
  snapshot, encrypted and signed sealed backups with a portable recovery key;
  no time cap on the stream, partial reads sealed as warnings, interrupted runs
  cleaned up, progress, close guard, run history (ADR 0013, 0015, 0023).
- **Restore.** To a new local or remote place, or a managed in-place
  replacement with a safety backup first (ADR 0007, 0016).
- **Files.** Download, upload, new folder, rename, dry-run-first delete, never
  overwriting (ADR 0024).
- **Recovery on a clean machine** from the offline recovery bundle.
- **Interfaces.** Desktop in eleven languages; read-only and capture tools over
  MCP (ADR 0012), bundled with the installer and connected to Claude Code,
  Claude Desktop, Codex, Cursor or VS Code from Settings (ADR 0026).
- **Settings and About.** Studio section order, signed updates through the hub
  with a stable and a beta channel, opt-in statistics, feedback, About with
  links and "Copy details" (ADR 0025); a first-run tour of the six main parts
  of the window that ends with the statistics question, again from Settings or
  with Ctrl+, to open Settings; the licences of every shipped crate, package,
  font and icon gathered at build time and read in About.

## Before production (1.0)

1. **Signed installers.** Windows Authenticode and Linux OpenPGP signatures on
   a release built locally from its tag, with `SHA256SUMS` (ADR 0014, ADR 0027,
   `RELEASE_SIGNING.md`). Needs the studio's signing certificate; a beta can go
   out without it (`--unsigned-installers`).
2. **Updates.** Built (ADR 0025); needs the studio's updater key pair: the
   public key in `tauri.conf.json`, the private key and its password on the
   owner's computer for `scripts/release-local.mjs` (`RELEASE_SIGNING.md`). A
   release refuses to build without it.
3. **Hub feedback.** The `vds-guardian` project exists in ProAnima Hub
   (created 2026-12-18; events and update checks answer); feedback is off
   until the "ProAnima support" mail template is chosen in the console.
4. **Release-candidate run.** `WINDOWS_DESKTOP_SMOKE_TEST.md` on a real window
   against a disposable server with the signed candidate, and the same on
   Linux.
5. **Docs match the build** (README, this page, the operator runbook).

Production-ready means all five, both platforms green from one commit, and the
drill passing with the compiled adapters.

## After 1.0

- Comparisons: server ↔ local folder, server ↔ backup, backup ↔ backup.
- Software versions across servers (OS, kernel, Docker images).
- Scheduled backups and whole-backup retention with preview.
- Alerts from health reports and failed runs.
- PostgreSQL and MySQL dump adapters; Docker/Compose recreation.
- Replication or S3-compatible storage.

## Stop rules

- No production claim from compilation, unit tests or a successful backup
  alone: restore evidence is required.
- No orchestration duplicated in desktop, CLI, MCP or tests.
