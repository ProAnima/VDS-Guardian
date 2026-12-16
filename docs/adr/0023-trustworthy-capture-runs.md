# ADR 0023: Trustworthy capture runs

Status: accepted and implemented (2026-12).

## Context

An audit of the capture lifecycle on 2026-12-16 found that a backup could fail,
vanish or mislead without the operator being able to tell:

1. The archive stream ran under the SSH adapter's default 15-minute total
   timeout, so any capture longer than that was killed and journaled as a
   transport failure.
2. Remote `tar` stderr was discarded and any non-zero exit failed the run. On a
   live server a file that changes while it is read (a log, a database) makes
   GNU `tar` exit 1, and one unreadable file exits 2, so such servers could
   never be backed up, and the failure said only "server unreachable".
3. A run cut short by closing the app, a crash or power loss left its staging
   directory (possibly gigabytes) and the OS-keyring entries of its payload
   keys behind for good: abandoned-staging recovery existed but was never
   called, and the pending key ids lived only in memory. Its journal kept a
   `started` line with no end, which the status ignores, so the server still
   looked healthy.
4. Closing the window during a backup did not ask.
5. A running backup showed no progress, and a finished one only its ID; failed
   and cancelled runs were visible only as coloured bars.

## Decision

1. **No total limit on the archive stream.** Capture streams run until done,
   cancelled, or silent for the idle timeout (5 minutes without a byte). Probes
   and listings keep their short limits.
2. **Partial reads are warnings, never silent.** The remote command is
   `LC_ALL=C tar --create --file=- --zstd --numeric-owner --one-file-system
   --ignore-failed-read -- <roots>`. Its stderr is kept up to 64 KiB. Exit 0
   and exit 1 (files changed while read) complete the archive; any other exit
   fails the run. Each `tar:` line is classified as *changed*, *unreadable*,
   *vanished* or *other*; at most 200 are kept and the total is counted. When
   every selected root is unreadable or vanished the run fails as
   `nothing_readable`. Otherwise the backup is sealed and verified as usual and
   marked *sealed with warnings*: the list is written to `reports/capture.json`
   in the backup (outside the signed manifest, like `reports/verification.json`),
   the journal's `sealed` line carries the warning count, and every surface
   shows it.
3. **Interrupted runs are cleaned up and reported.** As a staging run creates a
   payload key, its id is appended to `staging/<run>/credentials.json`.
   Holding the repository lock, before every capture and once when the desktop
   starts, each staging run left behind loses its partial payload, its keys are
   deleted from the OS store, the run is quarantined as `abandoned`, and the
   journal gets an `interrupted` line naming the server of its `started` line.
   Status and history count `interrupted` like a failure.
4. **Progress.** The archive stream reports its byte count; the desktop emits
   `capture-progress` (run, phase, bytes, elapsed) at most four times a second
   for the phases connect, read, verify and seal.
5. **Closing asks.** Closing the window while a capture runs asks whether to
   cancel it; on yes the run is cancelled, journaled as `cancelled`, and the
   window closes when it has ended.
6. **History and reports.** The read-only `run_history` (desktop and MCP)
   returns one server's capture runs from the journals: start, end, outcome,
   failure code, backup and warning count. A run's report adds the backup's
   `reports/capture.json`. The server page has a History tab.

## Consequences

- Live servers back up with an honest list of what changed or could not be
  read, instead of failing; a backup is never presented as clean when it is not.
- Long captures complete; a stalled connection still ends after 5 minutes.
- No orphaned staging data or payload keys survive a restart.
- Journal lines gain `warnings` and the state `interrupted`; older readers skip
  lines they cannot parse, as the journal already allows.

## Rejected alternatives

- **Failing on any warning.** Most production servers write logs constantly;
  the operator chose sealed-with-warnings (2026-12-16).
- **A total timeout scaled by size.** The size is unknown before reading;
  the idle timeout already catches a dead connection.
- **Keeping interrupted partial payloads.** Their keys are gone and they can
  never be restored; they only take disk space.
