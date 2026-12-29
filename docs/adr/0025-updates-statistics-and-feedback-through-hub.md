# ADR 0025: Updates, statistics and feedback through ProAnima Hub

Status: accepted (2026-12-17). Replaces the 0.1 rule "no telemetry, no
auto-update" with the studio standard's opt-in rules.

## Decision

- **One endpoint.** The desktop talks only to `https://hub.proanima.net`
  (project `vds-guardian`, the brand's hub id) over TLS with the platform's
  certificate checks, a 10-second limit and the user agent
  `VDS-Guardian/<version>`. A failure is silent and nothing waits on it.
- **Settings** live in `<app config>/settings.json` under the studio's keys:
  `statistics.enabled` (default off), `statistics.asked` (when the person
  answered), `updates.auto` (default on), `updates.channel` (`stable`/`beta`),
  `install_id` (a random UUID made on this computer), `tours` (whether tours
  open by themselves, default on). Language and theme stay in the webview's
  storage under the shared `language` and `theme.mode`.
- **Statistics** (`stat-*`): nothing is sent before the person's answer. Since
  Brand 2.19.0 the Windows installer asks first, with a tick that is on by
  default (`inst-statistics`, ADR 0027): left on, it is the yes and the app
  does not ask; taken off, or when nobody saw it, the app asks once, in the
  last step of the first-run tour, with two equal buttons and the list of
  what goes. A no given in the app stays; a tick taken off turns an earlier
  yes off. A yes sends `launch`, a `heartbeat` every 5 minutes,
  `session` with its seconds on exit and `updated` after an update; each
  carries only install id, version, OS, architecture, channel and the
  event's time. Never a server, path, address, file name or backup. Events
  the hub could not take wait in `<app config>/statistics-queue.json` (at
  most 600, none older than 7 days) and go in batches of 50 with the next
  event (`stat-queue`); the file exists only while something waits.
  Turning statistics off erases the queue and makes a new install id
  (`stat-switch`); a first no leaves the id as it is, since only update checks
  have used it. The switch is in Settings → Privacy, with the id under it
  (`stat-number`): the studio finds an install's data only by it. When turning
  statistics off, there or by the installer's tick, replaces the id, Privacy
  shows the previous one until the person closes it or the app ends
  (`stat-number-old`). It is kept in memory only, never in a file or a log.
- **Updates** (`upd-*`): the Tauri updater checks the hub first and
  `latest.json` of the GitHub releases second, once a day when
  `updates.auto` is on and on request, with the install id and channel. The
  id goes whether or not statistics are on (`upd-rollout`, `stat-updates`,
  said on the consent step and in Privacy): it keeps the install's place in a
  partial rollout, which the hub gives an install without one only at 100 %.
  A release is installed only if its signature matches the minisign public
  key built into the app (`plugins.updater.pubkey` in `tauri.conf.json`);
  while it is empty, updates are off. Installing is refused while a backup or transfer
  runs; the app restarts only when the person presses the button.
- **Feedback** (`fb-*`): Settings → About → Feedback sends the text, an
  optional reply address and version, OS, architecture, language and screen
  to the hub's feedback endpoint, only when the person presses Send. No logs
  or screenshots are attached yet.

## Consequences

- With no answer, no project in the hub or no network, the app behaves as
  before. Updates still need the studio's signing key pair; the private key
  never enters the repository.
