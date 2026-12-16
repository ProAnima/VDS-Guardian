# ADR 0021: The server page as the workspace

Status: accepted and implemented (2026-12). Changes the desktop navigation of
ADR 0015; its selection contract is unchanged.

## Context

The desktop had separate Servers, Backups and Restore views. Backing up a
server meant choosing it again in the Backups toolbar, its explorer mixed
Docker and files in one tree with checkboxes on every row, and the backups of
one server could only be found by reading a repository's whole list. The
redesigned desktop is an explorer-style console for a few servers, and file
transfer and comparisons (planned) need a place that belongs to one server.

## Decision

1. **Two views and settings.** The sidebar holds Servers and Restore (every
   backup of every repository, for disaster recovery and deleted servers) and,
   at its foot, Settings: the former Backups settings drawer (protection,
   storages, recovery bundle) for all servers.
2. **A page per server.** A server's name opens its page, "Servers ›
   name", with the tabs Overview (the server report, ADR 0020), Files, Docker
   and Backups. The row's Back up action opens the Files tab. Tabs mount on
   first visit and stay mounted, and an opened page stays mounted when the
   operator returns to the list, so a running backup and its Cancel survive.
3. **One explorer, one section per tab.** Files shows a path bar (folders down
   to the current one, a typed absolute path that opens every folder on the
   way) and column titles; Docker shows Compose applications and containers.
   Each tab reads only its own side of the server. Checkboxes appear on hover
   or focus, and on every row once something is chosen or on touch screens.
4. **One basket per server.** Choices from Files and Docker collect in one
   basket beside them, which appears only once something is chosen and holds
   the storage picker; review and run are unchanged (ADR 0015). The tree is
   inert while the backup runs.
5. **Backups of this server.** The Backups tab is the restore workspace
   filtered to backups whose source is this server, with this server as the
   default destination.

## Consequences

- The Backups view, its server picker and the readiness panel inside it are
  gone; open setup steps show only on the Servers list.
- Restore stays a view of its own for backups whose server is no longer saved.

## Rejected alternatives

- **Keeping Backups as a view with a better explorer.** File transfer and
  comparisons would need yet another view, each with its own server picker.
- **A master-detail split (list beside the page).** It halves the width the
  explorer and the basket need on a laptop screen.
