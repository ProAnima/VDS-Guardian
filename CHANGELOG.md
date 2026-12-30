# Changelog

What changed in each release of VDS Guardian. The release workflow publishes
the section of the tagged version as its notes, and "What's new" in the app
opens them.

## Unreleased

- **Statistics.** The Windows installer asks about usage statistics with a tick
  above Install. Leave it on and VDS Guardian does not ask again; take it off and
  nothing is sent, the app asks once in its tour. An answer given in the app
  before stays, and Settings → Privacy changes it at any time.
- **Install number.** Settings → Privacy shows the random number of this install,
  with Copy: the studio finds your data by it if you ask for it to be deleted.
  When turning statistics off replaces the number, the previous one stays there
  until you close it. Saying no in the tour no longer replaces it.
- **What is sent.** The texts about statistics, update checks and feedback now also
  name the architecture, and the update channel and install number where they go.
- **Links to the site.** The product page opens in the language of the app in all
  eleven languages.
- **Removing VDS Guardian.** The uninstaller moves itself out of the way before it
  quits, so an installation started right after it in the same folder stays whole.
  A folder that held other files before the installation keeps them.

## 0.1.2

- **Windows installer.** It checks for the Microsoft Edge WebView2 Runtime,
  which the app's window needs, and offers to install it from Microsoft where
  an older Windows 10 lacks it.
- **Earlier test builds.** A copy installed before 0.1.0 is replaced in its
  folder; settings and data stay.
- **Installer window.** One narrow column with one button; the language changes in
  its title bar.

## 0.1.1

- **Linux downloads check out.** `SHA256SUMS` and the update manifest now name
  the Linux files as GitHub serves them (`VDS.Guardian_…`), so
  `sha256sum -c SHA256SUMS` covers the `.deb` and the AppImage, and Linux
  installs can update themselves.
- **Checking a download.** `SHA256SUMS` is signed with the release key in
  `docs/release-signing-key.asc`; `docs/RELEASE_SIGNING.md` says how to check
  it.

## 0.1.0

The first public release: one manual path from a Linux server to a verified
backup on your own disk, and back. Windows and Linux.

- **Servers.** Add one from a single `user@host[:port]` field or from
  `~/.ssh/config`, with a key, an agent key or a password. The host key is
  pinned only after you confirm its fingerprint, and a change stops the
  connection.
- **Server page.** Overview with an on-demand health report, Files, Docker,
  Backups and History.
- **Files.** Browse, download, upload, create a folder, rename, and delete
  after the server has counted what would go. Nothing is overwritten.
- **Backups.** Pick files and Docker volumes in the explorer, with an optional
  SQLite snapshot. Every backup is encrypted, signed, verified and sealed once;
  unreadable files are sealed as warnings, and interrupted runs are cleaned up
  and never restorable.
- **Restore.** To a new local or remote folder, or in place with a safety
  backup taken first; always previewed and confirmed.
- **Recovery** on a clean computer from the offline recovery bundle.
- **AI assistants.** `guardian-mcp` ships with the app; Settings connects it to
  Claude Code, Claude Desktop, Codex, Cursor or VS Code.
- **App.** Eleven languages, light and dark themes, a first-run tour, signed
  updates on a stable and a beta channel, opt-in usage statistics, and
  feedback from About.
- **Install.** On Windows one installer for the current user, no administrator
  rights, in the app's eleven languages; the language picked there carries
  over. On Linux an AppImage or a `.deb`. The Windows installer is not
  code-signed yet, so SmartScreen names no publisher: check it against the
  signed `SHA256SUMS` first (`docs/RELEASE_SIGNING.md`).

Not in this release: scheduled backups, alerts, comparisons, PostgreSQL and
MySQL dumps.
