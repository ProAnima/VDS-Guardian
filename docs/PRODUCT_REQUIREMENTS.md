# Product requirements

What the operator sees and can rely on. State of the work: `DEVELOPMENT_PLAN.md`.

## Promise

A small manual backup tool for remote Linux servers. Someone who is not a
backup specialist can add a server, look through it, choose files or Docker
data, create an encrypted backup, and understand a restore before anything is
written. Signing identities, payload envelopes, plan hashes and other
internals never appear on the normal path.

- Backups live in local or removable folders ("storages"). A storage can be
  re-pointed after a drive-letter change; removing one never deletes backups
  and is blocked while a saved backup plan uses it.
- Backups and restores start by hand, from the desktop or through MCP.
- SQLite is the only database captured specially.

## Desktop

- **Servers** (home): every server with health, last backup, size, recent runs
  and a Back up action; only open setup steps are shown above. A server's name
  opens its page.
- **Server page**: Overview (health report on request), Files (explorer, file
  manager, backup selection), Docker (applications and their data), Backups
  (this server's backups and restore), History (every run and why it ended).
- **Restore**: every backup of every storage, for servers no longer saved.
- **Settings**: backup protection, storages, recovery bundle.
- Every failure says, in the interface language, what happened and what to do.
  Destructive actions are never the default button and show their scope.

## Contract rules

Rust domain types own validation; desktop DTOs and MCP schemas carry the same
fields and never add rules of their own.

- Lists and strings are bounded; directory listings are paginated with opaque
  cursors that cannot carry a path or a command.
- Remote names and metadata are untrusted text. Browsing never follows
  symlinks or turns them into backup roots.
- Docker choices compile into the same validated filesystem roots as files.
- A preview's checks run again at execution; the confirmation must match it.
- MCP never fills in a confirmation, never enrolls server trust and never
  changes files on a server.
- Errors are typed codes with a safe message.

## Acceptance path

A new operator can, without editing any file:

1. add a server;
2. open it, look through `/srv` and Docker data, and choose what to back up;
3. create a backup (with an optional SQLite snapshot) and see that it is
   verified, or exactly which files could not be read;
4. preview a restore and tell what will and will not change;
5. restore to a new place, or replace the original after a safety backup;
6. download, upload, rename and delete files on the server;
7. remove a server;
8. do the browse, preview, capture and restore steps through MCP with explicit
   confirmations, without exposing a secret or a shell.
