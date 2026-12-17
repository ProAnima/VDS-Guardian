# ADR 0025: Updates, statistics and feedback through ProAnima Hub

Status: accepted (2026-12-17). Replaces the 0.1 rule "no telemetry, no
auto-update" with the studio standard's opt-in rules.

## Decision

- **One endpoint.** The desktop talks only to `https://hub.proanima.net`
  (project `vds-guardian`, the brand's hub id) over TLS with the platform's
  certificate checks, a 10-second limit and the user agent
  `VDS-Guardian/<version>`. A `404 project.unknown` or any failure is silent:
  nothing is retried in a loop and nothing waits on it.
- **Settings** live in `<app config>/settings.json` under the studio's keys:
  `statistics.enabled` (default off), `statistics.asked` (when the person
  answered), `updates.auto` (default on), `updates.channel` (`stable`/`beta`),
  `install_id` (a random UUID made on this computer).
- **Statistics** (`stat-*`): nothing is sent before the person answers the
  question, the last step of the first-run tour, with two equal buttons and
  the list of what goes. A yes sends `launch`, a `heartbeat` every 5 minutes,
  `session` with its seconds on exit and `updated` after an update; each
  carries only install id, version, OS, architecture and channel. Never a
  server, path, address, file name or backup. Turning it off drops the queue
  and the install id. The switch is in Settings → Privacy.
- **Updates** (`upd-*`): the Tauri updater checks the hub first and
  `latest.json` of the GitHub releases second, once a day when
  `updates.auto` is on and on request, with the install id and channel. A
  release is installed only if its signature matches the minisign public key
  built into the app (`src-tauri/updater-pubkey.txt`); while that file is
  empty, updates are off. Installing is refused while a backup or transfer
  runs; the app restarts only when the person presses the button.
- **Feedback** (`fb-*`): Settings → About → Feedback sends the text, an
  optional reply address and version, OS, architecture, language and screen
  to the hub's feedback endpoint, only when the person presses Send. No logs
  or screenshots are attached yet.

## Consequences

- With no answer, no project in the hub or no network, the app behaves as
  before. Updates still need the studio's signing key pair; the private key
  never enters the repository.
