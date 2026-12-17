# Architecture

## System context

VDS Guardian runs on an operator-controlled backup node. It owns credential
references, an audit log, and one or more backup repositories. Multiple nodes,
schedules, and synchronization are later operating capabilities and are not
part of the first-release correctness path.

```text
Windows or Linux operator
        |
Desktop UI or headless CLI/service
        |
guardian-core use cases
        |
  +-----+----------+-----------+
  |                |           |
SSH adapter   storage adapter  keyring
  |                |
Remote VDS      local/removable repository
```

## Workspace boundaries

### `guardian-core`

Owns the versioned domain model, backup lifecycle, policies, application ports,
and use cases. It may depend on small cross-platform libraries but not on Tauri,
a particular SSH client, or OS-specific APIs.

Planned modules:

```text
domain/       identifiers, plans, manifests, states, policies
app/          create, verify, list, restore-plan, restore, retain use cases
ports/        remote, storage, secret, clock, audit, scheduler abstractions
events/       bounded job events consumed by GUI and CLI
```

### Infrastructure crates

Adapters will be added by capability, not bundled into the domain crate:

- SSH/SFTP transport with host-key pinning and keepalive/cancellation. A
  read-only `RemoteBrowserPort` provides bounded, paginated directory pages
  without following symlinks or accepting arbitrary commands. The
  `guardian-ssh` adapter uses system OpenSSH through direct argv, temporary
  exact `known_hosts` input, and strict host-key checking; every operation
  takes a typed `SshIdentity` (private key, SSH-agent public key, or login
  password). It now covers read-only archive/database capture, Docker inventory
  inspection, and (ADR 0007) pushing a sealed backup's payloads onto a new
  host, and is wired into the full capture-to-seal use case by
  `guardian-capture`. It also provides the desktop-only host-key lookup
  (ADR 0018, `host_key_scan`): system `ssh` with no credential records the
  presented key into a throw-away `known_hosts`, and the result is shown with
  its standard `SHA256:` fingerprint; nothing is pinned by the lookup.
- Password delivery (ADR 0017, `guardian-askpass`): for a password login
  `guardian-ssh` starts a one-shot broker on `127.0.0.1` that holds the
  password in zeroized memory and serves it once to a request presenting a
  random 256-bit token (per-connection budget 1.5 s, at most 8 connections in
  flight, lifetime = SSH connect timeout + 30 s, closed when the command is
  dropped). `ssh` runs the application's own executable as `SSH_ASKPASS`:
  desktop, `guardian-cli` and `guardian-mcp` call
  `guardian_ssh::init_password_helper()` first in `main`, which answers only the
  `<user>@<host>'s password:` prompt and otherwise registers the executable as
  the helper. The stand-alone `guardian-askpass` binary is for tests only.
- Local repository with staging, atomic seal, read-only best-effort flags, and
  whole-directory retention. Staging can reserve an exclusive payload path for
  a streaming adapter, then registers the regular file and hashes it from disk
  before it can enter a manifest.
- Secret storage backed by Windows Credential Manager and Linux Secret Service,
  with an encrypted local file vault (`guardian-vault`) as an explicit,
  opt-in fallback for headless nodes without a usable OS credential store.
- Tar/Zstandard archive writer and hostile-input-safe reader. The
  `guardian-archive` adapter emits deterministic tar.zst streams, performs
  streaming inspection, and extracts only into a new directory after path,
  type, and resource-limit checks.
- An explicit application-consistent embedded-database snapshot adapter and
  Docker-aware discovery/export. PostgreSQL/MySQL server adapters are deferred
  from the initial product.
- Native schedulers are deferred until the manual Release 0.1 path is proven;
  later adapters may use systemd on Linux and Task Scheduler on Windows.

Implemented adapters are split by capability across `guardian-local-repository`
(staging/seal/retention), `guardian-signing` (Ed25519 node identity),
`guardian-os-keyring` (OS credential store) with `guardian-vault` as its
encrypted-file fallback, `guardian-archive` (tar.zst read/write), `guardian-ssh`
(pinned OpenSSH transport, above), `guardian-askpass` (password broker and
askpass helper, above), `guardian-encryption` (the format-v2
payload envelope, ADR 0004), `guardian-database` (PostgreSQL/MySQL capability
discovery only — no dump/restore adapter yet), and `guardian-docker` (Docker
inventory inspection and mount-to-path resolution, ADR 0008).
`guardian-configuration` and `guardian-profile-store` hold the local,
non-secret configuration documents (repositories, capture plans, profiles).
Composition-root crates wire these adapters into full use cases:
`guardian-capture` (capture-to-seal, including the embedded-database
snapshot adapter, ADR 0005, and `build_capture_requests`, the one builder
desktop and `guardian-mcp` both use to turn a saved plan into capture
requests and a manifest) and `guardian-deploy` (remote deploy to a new
host, ADR 0007). `guardian-cli`, the desktop's `src-tauri` crate, and
`guardian-mcp` (ADR 0012) are the three surfaces that call these composition
roots. `guardian-capture` reads repository free space through a small local
infrastructure port; production supplies the filesystem implementation and
the composition can deterministically prove its fail-closed disk budget.
The signing crate depends
only on the core secret-store port; platform credential APIs remain
isolated from domain and repository code. Its application service
serializes enrollment with a cross-process lock and uses a durable intent
to reconcile a keyring write that completed before its public credential
reference was committed.

### Desktop

React presents profiles, plans, job state, verification, and restore/deploy
previews. It calls typed Tauri commands through one bridge module (`shared/
commands.ts`). Tauri owns window and OS integration only; every blocking
command (enrollment, capture, restore, deploy, Docker inventory) runs on a
`spawn_blocking` worker outside the UI thread as a single request/response
call. A capture also emits `capture-progress` events (phase, bytes, elapsed,
at most four a second; ADR 0023); restore and deploy still show a single
loading state until they resolve. Closing the window while a job runs is
held back (`close-while-running`) until the operator keeps the run or cancels
it (`cancel_all_and_exit`), and interrupted runs are cleaned up when the app
starts and before every capture.
Signing status and explicit enrollment were the first infrastructure
commands: the protection section of the Settings drawer reads
status, and only calls enrollment after an explicit acknowledgement and final
confirmation. Their Tauri functions
only resolve the app config path and dispatch the shared signing service to a
blocking worker. SSH profile enrollment, repository registration, recovery-bundle
export/import, confirmed capture-selection execution, Docker inventory browsing, and
restore/deploy preview-and-execute now follow the same shape. Recovery-bundle
commands call the shared `guardian-local-repository` service; desktop keeps an
entered passphrase in memory, requires it twice for export, and bundle import
authenticates before registering an unknown repository. Guided setup refreshes
dependent selectors after each completed step and excludes repositories whose
recovery key is unavailable from capture. SSH enrollment happens in the
Servers view's "Add server" drawer (ADR 0022): the operator types
`user@host[:port]` or picks a `~/.ssh/config` host (`ssh_config_hosts`), the
host key is fetched by itself once the address parses (`scan_host_key`, ADR
0018), and its `SHA256:` fingerprint (or a key pasted by hand) must be
confirmed explicitly. Login is a key, preselected from `~/.ssh`
(`local_ssh_keys`: a private key or the `.pub` of an SSH-agent key), or a
password. `enroll_ssh_profile` itself refuses an unconfirmed key and a
confirmed fingerprint that is not the submitted key's
(`require_host_key_confirmation`), encodes a password as a `PASSWORD-V1`
credential (wiping its own copy when dropped), and records the profile's
`auth_kind`. Enrollment is then one shared-core
transaction: it stages the credential, runs the pinned capture-capability
probe, commits the profile only on success, and removes the staged credential
after any failed probe or profile commit. The desktop server manager also owns
the explicit deletion adapter: it blocks profiles referenced by capture plans,
atomically removes an unused profile, deletes its OS-stored credential, and
compensates by restoring the profile if credential cleanup fails.
`guardian-mcp` remains excluded.
The desktop navigation is a sidebar rail with two views and Settings (ADR
0021). Servers is the home view: every saved server with its login method, its
backup status from `backup_status` (a health dot, last backup and size, the
last 14 outcomes; ADR 0019), a per-row Back up action, enrollment and
deletion; only the setup steps still open appear above the list. A server's
name opens its page with the tabs Overview (the on-demand `server_report`,
ADR 0020), Files, Docker, Backups (the restore workspace filtered to this
server) and History (`run_history`: every capture run with its outcome,
duration, failure reason and capture warnings; ADR 0023); Back up opens Files.
The Files tab is also a file manager (ADR 0024): download and upload as
cancellable `transfer-progress` jobs, new folder, rename, and a
dry-run-first delete, each through fixed remote commands in `guardian-ssh`
(`remote_files`, `transfer`), the hardened extractor and the local packer in
`guardian-archive`, and recorded in `audit/file-operations.jsonl`. Restore is the second view, for every backup.
The Settings drawer holds signing ("protection"), repository storage, and the
recovery bundle export/import. This keeps
infrastructure prerequisites out of the routine server management path without
duplicating their application services. A profile saved before `auth_kind`
existed is shown as "login method not recorded", never as a particular kind.
The server page's Files and Docker tabs compose `RemoteBrowserPort` and Docker inventory. The shared
`preview_capture_selection` policy owns the serialized logical-item contract,
re-resolves Docker mounts/groups against current inventory, removes duplicate
or nested roots, and returns warnings plus a deterministic preview identity.
The preview is an execution precondition on both surfaces: desktop
`run_capture_selection` and MCP `execute_capture_selection` re-preview the
current selection, reject a confirmation that no longer matches, and only then
persist the internal capture plan and run it.
The desktop explorer is one keyboard-navigable tree shown one section per
tab: Docker (Compose applications, containers and their persistent mounts) and
Files (a lazily expanded, paginated remote directory tree with a path bar,
column titles, metadata, non-selectable reasons, and retry/loading/empty
states). Selections from both tabs collect in one basket beside the tree, and "Review backup" shows the shared preview
before "Create backup". The basket preserves the logical item identity rather
than flattening Docker choices into UI-only path strings. This is presentation
state only; core preview remains authoritative.
The Restore view lists a repository's verified backups and their contents,
then offers two destinations: a separate new path on a saved server (the
deploy composition, ADR 0007) or replacing the original data in place (managed
source replacement, ADR 0016, only for backups that carry source-layout
metadata whose server is still saved). Either previews a plan whose facts are
shown as visible label/value pairs, and executes only after the operator types
the exact confirmation phrase. Restoring into a new local directory is not a
desktop action; it remains available through the CLI and MCP `restore`
operations.
The pinned-SSH filesystem adapter supplies entry type, size, second-precision
UTC modification time, and basename through one reviewed read-only `find`
command. Modification time participates in the listing digest used by bounded
page cursors, so a metadata-only directory change invalidates a stale page.

### CLI/service

The CLI (`guardian-cli`) exposes some of the same use cases for automation
today: `profile`, `credential`, `restore`, `vault`, `deploy`, and `signing`
subcommands, each requiring JSON mode and an explicit absolute configuration
path, returning meaningful exit codes. There is no `capture`/`plan`/`job`
subcommand and none is planned — the desktop app is the sole first-class
human interface, and `guardian-cli` deliberately keeps its
enrollment/restore/deploy scope rather than growing one. Native scheduler
(systemd timer/Task Scheduler) integration and a service-install command are
both still design intent, not implemented; when added, service installation
should remain an explicit command, never an implicit side effect of
launching the desktop app.

### MCP server

`guardian-mcp` (ADR 0012) exposes discovery (profiles, repositories, capture
plans, Docker inventory, sealed backups), capture, restore, and deploy —
including the one operation `guardian-cli` deliberately excludes,
capture — as MCP tools for external tools and AI agents. Stdio transport
only: it runs as a local subprocess an MCP client launches directly, so it
inherits the same OS-process trust boundary every other surface already has
rather than creating a new, network-reachable one. `preview_restore`/
`preview_deploy` return the same confirmation phrase `RestorePlan`/
`DeploymentPlan::approve` already require; `execute_restore`/`execute_deploy`
require it back unchanged — the calling agent supplies it explicitly, the
same as a human copying it from a CLI or desktop preview. Enrollment,
host-key lookup (ADR 0018), credential import, repository registration, vault init, signing enrollment,
recovery-key init/export/import (ADR 0013) are deliberately not exposed: each
either mints new local trust/config state or carries the single highest-blast-
radius secret in the system. ADR 0015 permits only confirmed explicit capture
selection: MCP preview returns a selection-bound confirmation, execute
re-resolves Docker inventory, and only then persists the internal capture plan.

## Backup lifecycle

```text
planned -> staging -> captured -> verifying -> sealed
               |          |           |
               +----------+-----------+-> failed/quarantined
```

1. Resolve a versioned backup plan and create a fresh staging directory.
2. Record pinned server identity, tool versions, plan digest, and start time.
3. Run preflight and capability probes with no mutation.
4. Resolve the operator's visual filesystem/Docker selection to explicit,
   normalized capture roots.
5. Capture database-consistent dumps and selected filesystem streams.
6. Record logical Docker selection metadata without assuming images are
   sufficient to recover persistent data.
7. Finalize manifest and checksums; optionally scan under a strict resource cap.
8. Verify every payload and required plan item.
9. Sign manifest metadata using the backup node identity.
10. Atomically rename staging to its final backup ID and apply best-effort
   read-only attributes. Only then is state `sealed`.

An interrupted staging directory is never resumed as a trusted backup. It may
be inspected or deleted after a grace period.

## Restore lifecycle

Restore is a separate use case, not "backup in reverse":

1. Verify format support, signature, all checksums, and required payloads.
2. Produce a deterministic dry-run plan with target, deletions, writes, service
   stops/starts, database operations, and expected downtime.
3. Require target identity verification and typed operator confirmation.
4. Create a fresh safety backup unless a break-glass waiver is recorded.
5. Restore into new paths/volumes where possible, validate, then switch over.
6. Run health probes and emit a signed restore report.
7. Preserve the previous deployment until rollback expiry.

The initial restore slice accepts only a sealed manifest and an absolute new
target path. Its shared impact DTO reports additions, replacements, blocking
conflicts, and workload labels; replacements are empty in Release 0.1, while
an existing target is a non-overridable conflict. It produces an exact
confirmation phrase, re-verifies signature
and payload digest at execution, and then stages every present payload (the
required filesystem archive and, when the manifest carries one, the database
snapshot) into a fresh sibling directory, publishing all of it to the
destination with a single atomic rename only after every payload has
extracted successfully. Encrypted format-v2 payloads resolve their key
through the secret-store port and are authenticated before extraction;
since ADR 0013, if the primary secret-store entry is unavailable, restore
falls back to unwrapping the manifest's own recovery-wrapped copy of the
same key using the repository's recovery key, when one has been imported
into that secret store. Safety backup, switch-over, rollback, health
probes, and signed restore reports remain separate gates.

The local-repository adapter reloads and verifies the manifest signature and
every payload checksum immediately before it produces this plan. It rejects an
already existing target path, so a plan cannot be used to merge into live data.

## Configuration model

Configuration contains public profile data and secret references only:

```text
profile ID, display name, host, port, user
pinned host key (algorithm and public key)
credential reference (never secret bytes) and optional login kind
  (auth_kind: ssh_key | ssh_agent | password)
backup plan ID and schedule
repository ID and local path
retention and verification policies
```

Config updates use atomic write-and-rename and a schema version. Public
configuration documents preserve unknown future top-level fields where safe;
their validated security-bearing entries remain strict. Absolute local paths
stay in ignored runtime configuration, not committed fixtures.

Signing identity metadata is stricter than general profile configuration:
unknown fields fail closed. `signing.json` stores only a credential reference,
algorithm, and public key ID; an interrupted `signing-enrollment.json` is a
recovery journal, never private key material.

## Concurrency and cancellation

- One mutating job per server profile.
- Repository-level locks prevent two processes from sealing or retaining at the
  same time.
- Repository and signing locks combine an in-process path registry with an OS
  file lock because same-process file-lock semantics differ across platforms.
- Retention writes a durable non-secret intent outside its temporary quarantine
  directory. Opening a repository reconciles interrupted moves by rollback or
  resumes a durably marked cleanup; contradictory state fails closed.
- Operator-triggered cancellation (ADR 0010) covers SSH-backed capture,
  deploy, and managed source replacement. The CLI installs a Ctrl+C handler
  for deploy, the desktop app tracks capture, deploy, and source replacement
  in a per-run registry with a Cancel affordance, and `guardian-mcp` (ADR 0012)
  exposes the same registry for capture and deploy through a `cancel_job`
  tool. SSH transports poll the cross-thread handle between reads. The
  local-restore code path checks a handle while decrypting, decompressing, and
  extracting each payload and again before the final atomic publish, but no
  current surface lets an operator cancel it: the desktop no longer restores
  locally, and CLI/MCP local restore is not cancellable.
  The `JobRegistry` desktop and `guardian-mcp` share lives in `guardian-core`,
  not duplicated per surface. The spawned child is isolated into its own
  process group so only that cooperative signal, never a raw OS interrupt
  racing it, ends the process. A cancelled local restore removes its fresh
  staging tree and never publishes the destination. The clean-room drill
  exercises capture and deploy cancellation after each stream transfers data;
  focused archive/repository tests cover local restore cancellation and cleanup.
- Every external call has connect, idle, and total timeouts.
- Capture and push streams enforce a maximum byte ceiling so a runaway or
  hostile remote command cannot exhaust local disk or memory.

## Compatibility

The manifest has independent format and producer versions. Readers support a
documented range and never "best effort" restore an unknown major format. Any
format migration produces a new sealed backup; it does not mutate the original.

## Brand and themes

Colours, palettes and themes, fonts, motion and icons of VDS Guardian are defined in ProAnima Brand: https://github.com/ProAnima/proanima-brand (local checkout `../proanima-brand`; the repository is private).

- Product in the brand: `vds-guardian` (VDS Guardian), line Systems, accent `#D3EF1C`.
- Palettes from the brand catalogue (`palettes` in `tokens/tokens.json`): **proanima**; the default is in bold. Modes: system, light, dark.
- In the code on 15 December 2026: colours, fonts (Inter, JetBrains Mono), icons, the product mark, the indicator of work, the set of languages and the studio's shared strings come from the brand. `apps/desktop/src/brand/` is a recorded copy of its `dist/` and product icons (ProAnima Brand 2.13.12; `brand.json` holds the version and the hashes), taken with `node scripts/brand-assets.mjs ../proanima-brand` and never edited by hand; `node scripts/brand-assets.mjs --check` compares the copy with its record. `apps/desktop/src/styles/tokens.css` only maps the brand tokens `--pa-*` to the names the interface uses; `<html>` carries `data-product="vds-guardian"` and `data-theme`. Work in progress is shown by `components/WorkCore.tsx` (the brand's core), not by a spinner. Icons come from the brand set (`brand/pa-icons.js`, Lucide 1.88.0) through `components/Icon.tsx` (`<Icon name="server" size={16} />`; sizes 16, 20 or 24; an icon without a word gets `label`); there is no lucide-react. Tone colours of the data palette paint icons only, never text. The sidebar mark is the brand tile `brand/vds-guardian-small.svg`, and the bundle icons in `src-tauri/icons` are copied from the brand by the same script. Languages: the brand's eleven (`ru en de fr es pt-BR zh-Hans ja ko hi ar`) in its order, chosen by `brand/pa-lang.js` (the `language` setting: `system` or a code; saved, else system language, else English); product strings live in `src/i18n/messages-*.ts` with camelCase keys, the brand's shared strings (`brand/l10n/<code>.json`) are read by their dotted keys through the same `t()` and are never copied into the product files. Licences of the fonts and icons: `THIRD-PARTY-NOTICES.md`.
- Rule: a colour, palette, font, duration or icon changes in the brand first; this repository then takes the generated files from `dist/`. Do not add a palette or a theme here.

## Product standard

Language, statistics and consent, feedback, recommendations of neighbouring products, purchase and licence, updates, About and settings work the same way in every product of the studio: this is the `standard` group of ProAnima Brand (https://github.com/ProAnima/proanima-brand). The checklist of this product is `../proanima-brand/dist/standard/vds-guardian.md`: the rules by area and the state of the code. Shared setting keys, events and ProAnima Hub routes are in `dist/json/standard.json`, shared strings in `dist/l10n/`. More in `AGENTS.md`, section "Product standard".

## Security and stack

Security requirements and the rules for choosing a stack are the same for every product of the studio: the `engineering` group of ProAnima Brand (https://github.com/ProAnima/proanima-brand). Full text: `../proanima-brand/dist/engineering/security.md` and `../proanima-brand/dist/engineering/stack.md`; what applies to this product and which stack is recorded for it is in the sections "Стек" and "Безопасность" of the checklist `../proanima-brand/dist/standard/vds-guardian.md`. Another stack or a new technology is recorded in the brand first. More in `AGENTS.md`, section "Security and stack".
