# ADR 0019: Run journal, backup catalog and server backup status

Status: accepted and implemented (2026-12).

## Context

The redesigned desktop opens on a fleet view: every enrolled server with its
last backup, its latest failure and when it happened. `guardian-mcp` must answer
the same question for a central assistant. Three engine defects stood in the
way:

1. Every desktop or MCP capture saved a new randomly named capture plan, so
   `plans.json` grew with each run, and server deletion, which was blocked while
   any plan referenced the server, became impossible after the first backup.
2. Capture audit records carried neither the server nor a time, and the audit
   was one small file per run and state (`capture-<run>-<state>.json` and the
   deploy and replacement equivalents): many files, nothing to build a history
   from.
3. Listing a repository's backups took the exclusive repository lock and
   re-hashed every payload of every backup. A list failed while a capture ran,
   grew slower with every backup, and one damaged backup failed the whole list.

## Decision

1. **One plan per server and repository.** The plan ID of a confirmed selection
   is derived from the pair (`selection_plan_id`: SHA-256 of profile ID, a zero
   byte and repository ID). Saving it (`CapturePlanStore::save_selection`)
   replaces any other plan of the same pair, which also removes plans left by
   earlier versions. Deleting a server removes its plans first
   (`remove_for_profile`), then the profile and its secret; sealed backups are
   never touched. Repository removal is still blocked while a plan references
   the repository.
2. **One run journal per repository.** Capture, deploy and replacement runs
   append one JSON line per state to `audit/journal.jsonl` (`RunRecord`: time,
   kind, state, run ID, server, backup IDs, typed failure code). A line is
   written with one append and `fsync` before the run continues. The first
   append after an upgrade folds the old per-state files into the journal,
   marked `legacy` (their time is the file's modification time, their server is
   the deploy or replacement target where one was recorded), and removes them;
   a file that cannot be read stays where it is. Retention keeps its own
   approved/completed records, which its crash recovery depends on. Readers
   take at most the last 8 MiB of the journal and skip a line that does not
   parse.
3. **A cheap catalog for lists and status.** `backup_catalog` lists sealed
   backups without the repository lock: it checks each manifest's canonical
   form and signature and that the payload files exist at their recorded sizes,
   and does not re-hash payloads. A backup that fails is reported by directory
   name as damaged (at most 64) instead of failing the list. Restore, deploy and
   replacement keep their full verification of the backup they use.
4. **Status is derived on demand.** `summarize_server_backups` in
   `guardian-core` turns catalogs and journals into a `ServerBackupStatus` per
   server: backup count and bytes, last backup, latest outcome (a failure newer
   than the last backup shows), and the last 14 outcomes. Sealed outcomes come
   from the catalog, so a deleted backup stops counting; failed and cancelled
   captures come from the journal. Nothing is cached on disk. A repository that
   cannot be read (an unplugged disk, a key that does not load) is reported as
   unavailable rather than failing the status. The desktop command
   `backup_status` and the read-only MCP tool `backup_status` return the same
   `FleetBackupStatus`; neither contacts a server.

## Consequences

- `plans.json` holds at most one plan per server and repository; servers can be
  deleted after they have been backed up.
- The audit directory of a repository holds one journal plus retention's own
  records; the journal grows by about 200 bytes per run state.
- Lists and the status no longer prove payload integrity. The restore picker
  shows signature-checked backups, and a damaged payload is found when the
  backup is inspected, restored or deployed, which verify every digest first.
- The journal is not signed. It is an operator history inside the operator's
  repository, not evidence against the operator; backup truth remains the
  signed manifest and payload digests.

## Rejected alternatives

- **A status cache file per server.** It would go stale against the repository
  and add files to keep consistent; deriving the status reads a few manifests
  and one journal per repository.
- **Keeping one file per run state.** Simple to write, but a history needs the
  server and the time anyway, and thousands of small files are the clutter this
  product should not leave behind.
- **Re-hashing payloads for every list.** Correct but proportional to the whole
  repository size and blocked by any running capture; full verification belongs
  to the operations that use a backup.
