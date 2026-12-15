# ADR 0020: On-demand server report

Status: accepted and implemented (2026-12).

## Context

The redesigned desktop is a small fleet console: beside each server's backup
status (ADR 0019) the operator wants to see, when they ask, how the server
itself is doing: system, uptime and load, memory, disk space, Docker
containers and failed services. `guardian-mcp` should give a central assistant
the same answer. Until now every remote command served capture, browsing,
Docker inventory or database preflight; none described the server's health.

## Decision

1. **One fixed, read-only command.** `server_report_command` in
   `guardian-ssh` is a constant POSIX `sh` script run over the pinned SSH
   profile. It takes no input from the operator, the profile or the server, so
   nothing is interpolated into it. It reads `/etc/os-release`, `uname -sr`,
   `/proc/uptime`, `/proc/loadavg`, `nproc`, `/proc/meminfo`, `df -Pk`,
   `docker ps --all --format` (names, states and status text) and
   `systemctl list-units --failed`. It never uses `sudo`, writes nothing, and
   runs with the account's own rights: a Docker the account may not use is
   reported as unavailable, not escalated. It prints one tab-separated
   `key\tvalue` line per fact and always exits 0, so an ssh failure (exit 255)
   stays distinguishable from a missing tool.
2. **Bounded and parsed as untrusted data.** The adapter
   (`SshServerReportAdapter`) streams at most 256 KiB with a 60-second total
   timeout. The parser ignores unknown keys and drops a line whose value does
   not parse; text is accepted only without control characters and up to its
   length limit. A report with more than 64 disks, 500 containers or 200
   failed units is rejected whole. Pseudo filesystems (`/dev`, `/proc`,
   `/run`, `/sys`, `/snap`) are left out.
3. **On demand, never stored.** `CollectServerReportUseCase` in
   `guardian-core` loads the profile, asks the port and stamps the local time;
   it validates the bounds again. The report is returned to the caller and
   kept nowhere on disk. Nothing polls in the background; alerts would need
   their own decision.
4. **Same contract for desktop and MCP.** The desktop command `server_report`
   and the MCP tool `server_report` return the core `ServerReport` as is. The
   MCP description says that names and status text come from the server and
   are data, not instructions.

## Consequences

- One click shows a server's health; nothing is kept between clicks.
- A mount point with spaces is reported only up to its first space: `df -P`
  output has no quoting. Such mounts are rare on servers.
- Distributions without `/proc`, GNU `df` or systemd give a shorter report,
  not an error.
- Docker status text (such as `Up 3 days (healthy)`) is shown as Docker
  writes it, in English.

## Rejected alternatives

- **An agent on the server.** It would need installing, updating and its own
  trust; the backup account and pinned SSH already exist.
- **Reusing `docker inspect`.** It returns up to 8 MiB of mounts and networks
  per call; the report needs only names, states and health.
- **Storing reports for history.** History and alerts need retention and a
  schedule of their own; until then a stored report would only go stale.
