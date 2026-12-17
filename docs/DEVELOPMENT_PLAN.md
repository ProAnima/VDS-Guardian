# Development Plan

VDS Guardian is intentionally a small backup-and-restore application. Its first
release has one job:

```text
add and verify one Linux server
        -> browse filesystem and Docker-backed data
        -> capture an explicit visual selection
        -> store one verified backup on a local/removable disk
        -> restore that backup to a new local or remote destination
```

The roadmap is ordered around proving that path. New discovery, automation, or
platform features do not enter the current release unless they remove a blocker
from this exact flow.

## Product boundary for the first release

Included:

- Windows and Linux desktop application backed by one shared Rust engine, the
  sole first-class human interface;
- a scriptable CLI for enrollment, restore, and deploy (not capture);
- a typed external API (an MCP server) over the same application-service
  boundary, for external tools and AI agents;
- pinned SSH connection to a remote Linux server, initially by key/agent and
  by login password through the memory-only askpass broker of ADR 0017 (implemented
  and drilled against a real `sshd`, including a `root` + password login); the
  desktop server form can fetch the host key and pins it only after the
  operator confirms its fingerprint (ADR 0018);
- bounded read-only remote filesystem browsing and Docker mount/group selection;
- operator-selected data compiled to explicit absolute filesystem paths;
- streaming tar.zst capture into a local or removable repository;
- optional SQLite snapshot stored in the same backup transaction;
- encrypted, versioned, checksum-verified backups;
- explicit verification, listing, local restore, and deploy to a new remote
  destination;
- cancellation, bounded resource use, and actionable failures;
- one automated clean-room backup-and-restore drill.

Not required for the first release:

- automatic Docker/Compose backup, recreation, image export, or quiescing;
- PostgreSQL or MySQL dump/restore adapters;
- arbitrary quiesce hooks;
- unplanned overwrite of an existing live server; the bounded, safety-backup-
  first managed cutover in ADR 0016 is now part of the active restore path;
- automatic retention, replication, cloud/object storage, or deduplication;
- native scheduling, background services, notifications, or auto-update;
- organization policies, approval workflows, Kubernetes, or malware scanning.

Existing implementations outside the first-release boundary may remain in the
repository, but they are frozen except for correctness or security fixes. The
operator contract and DTO shapes are defined in `PRODUCT_REQUIREMENTS.md`.

## Completed foundation

The repository already contains more foundation than the first release needs:

- Rust core shared by Tauri, CLI, and MCP surfaces;
- validated profiles, plans, identifiers, and manifest versions;
- pinned system-OpenSSH transport with timeouts, limits, and cancellation;
- isolated staging, SHA-256 verification, quarantine, and atomic seal;
- Ed25519 manifest signing and OS credential-store integration;
- AES-256-GCM chunked payload encryption;
- safe tar.zst inspection and new-destination extraction;
- local repository locking and interrupted-staging recovery;
- filesystem plus optional SQLite capture;
- local restore and new-host deploy foundations;
- Windows/Linux canonical gates and Linux Docker integration profiles.

These components are implemented or locally tested, but their existence does
not make the product ready. Readiness is decided only by the release path and
exit gate below.

## Release 0.1 — reliable manual backup and restore (P0, current)

Work is completed in this order. Later items do not justify skipping an earlier
gate.

### 1. Repair the current restore/deploy transaction

- Compare pushed plaintext against its authenticated plaintext length, not the
  encrypted payload length stored in the manifest. Closed: the push path now
  measures the actual decrypted byte count instead of trusting the manifest's
  on-disk stored-size field, which is strictly larger whenever a payload is
  encrypted.
- Replace deterministic remote temporary paths and unconditional cleanup with a
  create-new, per-run staging path owned by that operation. Closed: both push
  commands now name and create their sibling temp path via `mktemp`/`mktemp
  -d` in one step instead of unconditionally `rm -rf`/`rm -f`-ing a fixed,
  guessable name before use.
- Enforce an explicit ownership and permission policy during remote extraction;
  never restore setuid/setgid bits or archive-provided owners by default.
  Closed: the remote `tar --extract` invocation now passes `--no-same-owner
  --no-same-permissions` explicitly, matching the policy already stated for
  local restore's extractor.
- Assemble filesystem and optional database payloads under one staging root and
  publish them with one final rename. A failed second payload must not leave a
  partial destination. Closed for local restore: both payloads now extract
  into one sibling staging directory and publish with a single rename,
  guarded by a fresh existence check immediately before it. Closed for
  deploy too: a combined deploy now stages both payloads under one shared
  remote directory (neither push renames into place) and publishes with a
  single separate finalize rename; a filesystem-only deploy is unchanged,
  since a single push with an immediate rename was already fully atomic.
- Make attempted/completed/failed audit persistence part of the mutating
  application use case rather than a responsibility duplicated by CLI and
  Tauri callers. Closed: both `DeploymentComposition::execute` and
  `FilesystemCaptureComposition::execute` now write their own audit trail
  unconditionally; every caller (CLI deploy, desktop deploy, desktop
  capture) dropped its own duplicated wrapping.
- Add regression tests for each failure mode above. Covered for all five
  closed items above. Local restore now also has compiled-CLI clean-room proof
  of the exact late-failure sequence: a valid filesystem payload is processed
  first, then a correctly signed and encrypted but semantically invalid
  database payload fails, and no destination is published. Simulating "the
  filesystem push succeeds, the database push then fails" for deploy is still
  not possible at the unit level (the concrete `SystemOpenSsh` a deploy
  composition holds fails every push identically once SSH is unreachable at
  all); the live combined-deploy drill now covers that exact staged-first-
  payload/failed-second-payload sequence instead. The drill's first-ever
  successful run
  (2026-07-16) also surfaced and closed two independent, previously
  undiscovered defects in `guardian-archive`'s path validation — see ADR
  0011 — that had silently rejected real captured directories since this
  validation logic was first written; both `restore_drill` and
  `deploy_drill` now pass end to end for the first time.

Gate: a failed or cancelled restore/deploy leaves no published partial target,
does not delete a path it did not create, and records an accurate terminal
state. Met for both restore and deploy, and for the audit trail on both.

### 2. Make encrypted backups independently recoverable

The OS credential store is useful working storage but cannot be the only copy
of payload keys. Losing the operator machine must not make an intact backup
disk unreadable.

- Decide and document a portable recovery-key model in an ADR that supersedes
  the local-keyring-only consequence of ADR 0004. Closed: ADR 0013.
- Wrap per-backup data keys with a repository recovery key. Closed: every
  payload's data key is additionally wrapped under one repository-wide
  recovery key and the wrapped copy is signed into that payload's own
  manifest entry; live capture fails closed if the target repository has no
  configured recovery key.
- Provide an explicit encrypted recovery bundle and a documented offline-copy
  procedure; ordinary settings export must still contain no plaintext secret.
  Closed at the shared-service/desktop/CLI level: `guardian-local-repository` seals
  the repository recovery key under an Argon2id-derived, passphrase-protected
  bundle bound to the repository id; desktop and `guardian-cli recovery export`
  are adapters, and `docs/OPERATIONS_RUNBOOK.md` documents the offline-copy
  procedure. No settings-export feature exists yet to carry a plaintext secret.
- Prove restore on a clean operator machine that has the repository and recovery
  bundle but no original OS credential-store state. Closed at the CLI/core
  level and exposed through desktop: the bundle authenticates both the recovery key and public manifest
  verification key; `guardian-cli recovery import` installs them for a
  fresh `SecretStore`, proven by
  `init_export_import_recovers_byte_identical_key_material_on_a_fresh_secret_store`,
  which now verifies the sealed manifest and decrypts its real encrypted
  payload without the original signing seed; restore fallback is also proven by
  `restore_falls_back_to_the_recovery_key_when_the_primary_key_is_missing`
  (`crates/guardian-local-repository/tests/restore.rs`). The automated
  clean-room `restore_drill` now also builds the production CLI, removes the
  original vault/signing/registry state, imports the bundle into a new vault
  and registry, and performs the restore through that compiled CLI.
- Keep key import/export explicit, confirmation-gated, and testable from CLI.
  Closed: `recovery export`/`recovery import` both require a typed
  confirmation phrase computed from the repository id, matching the
  restore/deploy confirmation-gate convention; neither is exposed through
  `guardian-mcp`.

  The CLI is the clean-machine/headless adapter, not the owner of this use
  case. Section 4 must move bundle export/import through one shared Rust
  service and expose it from desktop; MCP remains deliberately excluded.

Gate: a clean machine can verify and decrypt an existing backup using only the
documented recovery material, while a missing or incorrect recovery key fails
closed. Met both by the continuous CLI/core test and by the compiled-CLI
clean-room restore drill described above.

### 3. Finish one shared application workflow

- Expose capture, verify, list, restore, deploy, and cancel through one
  application-service boundary shared by every surface. Closed for the
  layer that determines a sealed backup's actual bytes/manifest (`guardian-
  capture`/`guardian-deploy`/`guardian-local-repository`, already shared by
  all three surfaces); each surface's own DTO/directory-resolution glue
  still differs, deliberately, matching this project's own thin-adapter
  discipline rather than one literal shared crate.
- The desktop app is the sole first-class human interface. Headless and
  programmatic access — including AI agents — is served by a typed
  external API (an MCP server), not by a CLI capture command; `guardian-cli`
  keeps its existing enrollment/restore/deploy scope and does not grow one.
  Closed: `guardian-mcp` (ADR 0012, stdio transport only) exposes discovery,
  capture, restore, deploy, and cancel as MCP tools, mirroring the exact
  confirmation-phrase gates CLI and desktop already enforce.
- Keep Tauri commands, CLI parsing, and the API layer thin: each validates
  DTOs, invokes one operation, and maps one typed result. Closed for all
  three surfaces.
- Return bounded progress states and stable error/remediation codes. Tool
  calls stay synchronous (matching CLI/desktop precedent); no progress-
  notification streaming yet.
- Keep filesystem paths explicit at the core boundary. The operator may select
  filesystem or Docker nodes visually, but preview must resolve every selection
  to those validated paths; Docker labels never replace capture correctness.

Gate: the same fixture plan produces the same sealed backup and restore result
when triggered through the desktop app and the API layer. Met at the
composition-root level (see above). The request a capture executes
(manifest, source identity, plan reference, roots, payload names, optional
SQLite request) is now assembled in one function,
`guardian_capture::build_capture_requests`, which desktop and `guardian-mcp`
both call instead of carrying duplicate copies; it is pure, so its
determinism, plan/profile mismatch rejection, and timestamp formatting (leap
days included) are unit-tested. A live side-by-side drill through both
adapters remains open; `guardian-mcp`'s own tests cover its tool surface and
a real (in-memory transport) MCP protocol round trip independently.

### 4. Complete the operator path

- The desktop setup flow covers repository, server profile, selected paths, and
  recovery-key readiness without exposing internal architecture. Partially
  closed: desktop exports and imports an offline recovery bundle through the
  shared service; import authenticates the bundle before registering a new
  repository. Dependent selectors now refresh after each completed setup step,
  recovery readiness is visible, and an unprepared repository cannot be
  selected for capture or export. The consolidated readiness view now also
  refreshes immediately after signing-identity enrollment and capture-plan
  creation instead of retaining stale prerequisite state. SSH profiles now
  enter that readiness view only after a successful pinned capability preflight;
  a failed probe or profile commit removes its staged credential and publishes
  no selectable profile. Saved profiles are now presented as server cards and
  can be removed with an explicit confirmation; deletion removes the server's
  saved selections (one per server and repository, ADR 0019) and cleans up its
  OS-stored key as one compensated operation. Server management is now its own concise desktop view;
  backup preparation lives on the server's page (ADR 0021). Export requires two
  matching passphrase entries at both the UI and native-command boundary.
- Backups must replace raw path entry as the primary interaction with a bounded
  filesystem/Docker explorer, shared selection preview, and one Create backup
  action. Partially closed: core owns the bounded page contract and use case;
  pinned SSH, desktop, and MCP expose the same read-only directory browser.
  The pinned-SSH adapter now populates the explorer's modification-time column,
  and size/time metadata participates in stale-cursor detection instead of the
  UI advertising a field that the production adapter leaves empty.
  Core now also owns the logical filesystem/Docker selection DTO and preview
  policy: Docker references are checked against current inventory, nested roots
  are normalized, and consistency warnings plus a deterministic confirmation
  identity are returned. Desktop now provides the production interaction shell:
  breadcrumb filesystem navigation, metadata columns, safe unavailable-item
  explanations, retained-page retry/loading states, Compose groups, individual
  persistent mounts, and a logical-item selection summary. It renders the
  shared preview before creating the normalized internal plan. The desktop now
  collapses preview/save/run into one Create backup action; MCP exposes the
  corresponding preview/execute-selection pair. Both execution paths re-resolve
  the current Docker inventory and reject a changed or unconfirmed selection
  before any capture is started. Open: validate this shell in the
  release-candidate desktop usability drill.
- Restore picker exposes only sealed, freshly signature-verified backups;
  failed and cancelled runs are never offered as restore candidates. Since ADR
  0019 the list comes from the lock-free catalog (signature and payload sizes,
  no re-hash); inspection, restore and deploy verify every digest first.
- Server backup status (fleet view, pulled into 0.1 for the redesigned desktop):
  every server's last backup, latest failure and recent outcomes, derived on
  demand from repository catalogs and the run journal and served identically by
  the desktop and the read-only MCP tool `backup_status`. Engine side closed
  (ADR 0019). The Servers view now shows it per server (health dot, last
  backup and size, recent outcomes, a Back up action). The on-demand server
  report (ADR 0020) is implemented in core, the SSH adapter, the desktop
  server card and the MCP tool `server_report`; its script ran on Debian
  and Alpine containers and against a real `docker ps`, but not yet over a
  real `sshd` in the drill. Background polling and alerts stay out of 0.1.
- Restore preview states the source backup, destination, expected workloads,
  and rollback posture before confirmation. Closed: core owns the shared
  `adds`/`replaces`/`conflicts` impact DTO serialized by desktop and MCP.
  Existing destinations are returned as blocking conflicts instead of an
  opaque preview failure, while exact-confirmation execution still rejects
  every conflict. ADR 0016's managed replacement now fills `replaces` from the
  signed source layout, rechecks the live root and Docker identity/mount state,
  binds confirmation to that inspection, takes a safety backup, and preserves
  the prior tree under a run-specific rollback path. The Docker/SSH drill proves
  successful cutover plus automatic rollback after a simulated restart failure.
  Multi-root and database-aware managed cutover remain gated follow-up work.
- A running desktop restore can be cancelled by the operator. Closed: the
  desktop supplies a UUIDv7 run id to the shared `JobRegistry`; decryption,
  tar extraction, and SQLite decompression poll its cancellation handle, remove
  partial staging, and do not publish the destination.
- Failures tell the operator what is safe, what may have changed, and what to do
  next. Partially closed for capture, restore, and deploy: their desktop
  failure notices preserve the typed error/remediation and add the operation's
  published-target and temporary-staging posture. Closed for setup too: one
  dashboard status view reports the signing identity, recovery-key readiness,
  SSH profile, and capture-plan prerequisites; it surfaces resource-read
  failures without hiding their safe remediation text. Every desktop operation
  now uses one bounded failure decoder: valid typed errors retain both message
  and remediation, while malformed or unknown rejection payloads fall back to
  a redacted operator-safe message.
- Produce signed Windows and Linux installer artifacts with published
  checksums; automatic updates remain deferred. The tag-only, fail-closed
  workflow and signing-material contract are now documented in ADR 0014 and
  `docs/RELEASE_SIGNING.md`. The unsigned Windows packaging preflight now
  produces both MSI and NSIS bundles locally (2026-07-17); it exposed and
  closed a missing explicit icon-manifest entry before signing. CI and release
  packaging now share exact platform allowlists (MSI/NSIS and DEB/AppImage),
  so an unexpected or missing format fails before any upload. The first
  packaging-smoke matrix passed on Windows and Linux for commit `43661a7` in CI
  run `29591493609` (2026-07-17); actual signed release evidence remains open.
- Documentation and UI use the same release status and terminology.
- Desktop UI density and accessibility pass. Closed: the shell is an icon rail
  with localized tooltips that double as accessible names, so explanatory
  captions no longer sit beside controls; Backups is one workspace whose tree
  has Docker (Compose projects, containers, mounts) and Files as roots with
  type-coloured icons, plus a selection basket and in-place review; Restore,
  Servers and the setup panels follow the same pattern. Servers is the home
  view and shows only the setup steps still open; light/dark tokens meet WCAG AA
  contrast, and touch targets enlarge on coarse pointers. This changes
  presentation only; the operator contracts above are unchanged. Open: confirm
  it in the release-candidate desktop usability drill on a real window.
- A repository disk shortage is a typed capture failure
  (`repository_disk_space_low`) that reports free and required bytes and
  states that nothing was written, instead of a generic storage failure.

Gate: a non-technical operator can configure one server, create one backup,
verify it, and restore it to a new destination without editing JSON or reading
an ADR.

- Trustworthy capture runs (ADR 0023, 2026-12-16). Closed in code: no 15-minute
  cap on the archive stream; remote `tar` diagnostics become typed warnings and a
  backup with them is sealed and marked, not failed; a capture that reads none of
  its roots fails as `nothing_readable`; interrupted runs lose their partial data
  and payload keys and are journaled as `interrupted` at app start and before
  every capture; progress, a close guard, localized failure reasons, the History
  tab, and the read-only MCP tools `run_history` and `capture_warnings`. The
  drill adds an unreadable file and an unreadable root against a real `sshd`.
  Open: an end-to-end check that killing the desktop mid-capture is recovered
  on the next start (covered by unit tests, not by the drill).

- Remote file manager (ADR 0024, 2026-12-16): download, upload, new folder,
  rename and dry-run-first delete on the Files tab, never overwriting on
  either side, recorded locally, not exposed through MCP. Deploy and restore
  push streams lost the same 15-minute cap. The drill exercises every
  operation and its conflicts against a real `sshd`.

### 5. Prove the release in a clean room

- Run the compiled SSH, repository, encryption, capture, and restore/deploy
  adapters against disposable source and destination hosts. Closed for the
  basic case: the clean-room drill's first-ever successful run (2026-07-16,
  ADR 0011) proved this for a filesystem-plus-SQLite backup, both restored
  locally and deployed to a second disposable host, over a real SSH round
  trip — the first time any test has connected the compiled adapters to a
  live network round trip end to end.
- Import the offline recovery bundle on a clean operator machine before
  restore. Closed locally: `restore_drill` removes the original vault,
  signing configuration, and repository registry, initializes clean state,
  imports through the compiled `guardian-cli`, and executes restore through
  that same binary. Closed on Linux CI too: workflow run `29518019511` passed
  this path for commit `3912a90`.
- Test filesystem-only and filesystem-plus-SQLite backups. Closed: the
  filesystem-only drill captures `/srv/app` over pinned SSH, seals one
  encrypted filesystem payload, restores it through the production repository
  path, and byte-compares the captured configuration; the existing combined
  drill covers filesystem plus SQLite.
- Cover cancellation, corrupted payload, missing recovery key, disk exhaustion,
  changed host key, hostile archive metadata, and failure of the second payload.
  Closed for this scoped matrix: the compiled-CLI restore drill proves that a corrupted
  encrypted filesystem payload and a missing recovery key both fail without
  publishing the destination. It also proves that a wrong recovery-bundle
  passphrase leaves no repository registration. It also proves local restore's
  late second-payload failure cleanup with a valid filesystem payload followed
  by an invalid SQLite zstd stream. Focused adversarial tests cancel local tar
  extraction and SQLite decompression mid-stream and prove cleanup, while a
  repository-level test proves a cancelled restore never publishes its target.
  Separate live capture and deploy drills
  wait until the real stream has transferred its first byte, then cancel
  through `JobRegistry`. They prove `cancelled` (not `failed`) audit state;
  capture leaves neither local staging nor a sealed backup, and deploy leaves
  neither target nor remote staging published. A live capture drill also
  connects to a working source with another freshly generated, valid host key
  pinned in its profile; strict host-key checking rejects it before staging and
  sealing. A real SSH preflight plus a deterministic zero-free-space repository
  boundary also proves disk exhaustion fails before staging and sealing, without
  filling an operator disk. A combined deploy drill then succeeds at staging
  the filesystem payload before an invalid database zstd stream fails; it
  proves that the second push removes the entire remote staging tree and never
  publishes the target. The real clean-room restore drill also seals a validly
  signed and encrypted payload containing hostile `../` tar metadata, then
  restores through the compiled CLI on the clean machine; archive inspection
  rejects it and leaves neither a destination nor restore staging behind.
- Record byte/data integrity, elapsed time, and cleanup state. Closed for the
  basic case: the restore, filesystem-only restore, and deploy reports record
  phase timings, an RTO, and per-check pass/fail state
  (`target/drill-reports/*.json`).
- Run the drill from the same commit on Linux CI; keep Windows canonical gates
  green and perform a documented Windows desktop smoke test. Closed for CI:
  workflow run `29518019511` passed both the Ubuntu `verify → SSH integration
  → clean-room drill` chain and the Windows canonical gate for commit
  `3912a90`. A subsequent docs-only run exposed that Rust's default parallel
  test execution could race three live SSH containers on a small runner; the
  drill is now serialized with bounded fixture-readiness deadlines. The
  interactive Windows desktop smoke-test procedure is documented in
  `docs/WINDOWS_DESKTOP_SMOKE_TEST.md`; execution against a signed candidate
  remains release evidence still to be collected.

Exit gate for 0.1: a clean machine with documented recovery material restores a
backup to a clean destination, verifies the expected filesystem and SQLite
data, and proves that every exercised failure leaves no published partial
target. Until this gate passes, the project is not a disaster-recovery system.

## Release 0.2 — routine operation (P1)

Only after 0.1 is proven:

- native scheduling through the existing CLI;
- simple whole-backup retention with preview and confirmation;
- job history, diagnostics export, and local notifications;
- signed updater metadata, SBOM, provenance, and upgrade documentation;
- key rotation and recovery-bundle replacement;
- accessibility and long-running desktop polish.

Exit gate: scheduled backups and retention cannot bypass the same application
use cases or weaken the manual 0.1 restore proof.

## Release 0.3 — additional workloads (P2)

Candidates, selected by real operator demand:

- automatic Docker/Compose recreation, image metadata recovery, and quiesce adapters;
- PostgreSQL and MySQL dump/restore adapters;
- versioned application quiesce adapters;
- richer health checks and restore reports;
- repository replication or S3-compatible storage.

Each workload adapter needs its own capture-consistency contract and clean-room
restore fixture. Discovery metadata alone never counts as recoverability.

## Development stop rules

- No new first-release feature while an earlier 0.1 gate is red.
- No new crate solely to hold one adapter or one DTO group; prefer a module
  until an independently versioned security boundary is demonstrated.
- No duplicate orchestration in CLI, Tauri, tests, or schedulers.
- No production-readiness claim based only on compilation, unit tests, or a
  successful backup. Restore evidence is mandatory.
- Documentation drift is a failed gate: README, this plan, architecture, and
  UI status must describe the same implemented state.
- Module and function budgets remain split signals. Security-sensitive modules
  over budget are decomposed while related behavior is being changed, without a
  separate big-bang rewrite.

## Definition of production-ready

For the scoped release, production-ready means:

- all Release 0.1 gates pass;
- payloads are encrypted and independently recoverable;
- SSH identity, command, path, archive, and filesystem boundaries fail closed;
- Windows and Linux canonical verification pass from the same commit;
- the clean-room drill passes with the compiled production adapters;
- installer artifacts are signed and accompanied by checksums;
- limitations and recovery-key handling are documented for an operator.

Features deferred to 0.2 or 0.3 are not hidden production blockers. They remain
out of scope until deliberately promoted into a release.
