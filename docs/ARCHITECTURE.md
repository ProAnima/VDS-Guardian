# Architecture

## Overview

VDS Guardian runs on the operator's Windows or Linux machine and backs up,
restores and inspects Linux servers over pinned SSH. One Rust engine
(`guardian-core`, composed by `guardian-capture` and `guardian-deploy`) serves
three surfaces with shared DTOs:

- **Desktop app** (`apps/desktop`, Tauri + React): the only human interface.
- **`guardian-cli`**: JSON-only automation for `profile`, `credential`,
  `restore`, `deploy`, `vault`, `recovery` and `signing`. No capture command,
  by design.
- **`guardian-mcp`** (ADR 0012): stdio-only MCP server for tools and AI agents:
  discovery, status, report, history, capture, restore, deploy, `cancel_job`.
  Nothing that mints trust or touches top secrets (enrollment, host-key
  lookup, credentials, vault, signing, recovery key), and no file manager.
  Ships beside the desktop executable; with no arguments it uses the desktop's
  data folder. Every tool carries MCP read-only/destructive hints (ADR 0026).
- **Network.** The desktop talks only to ProAnima Hub (opt-in statistics,
  feedback, update checks) and GitHub release files (updates); everything else
  stays on the machine (ADR 0025).

## Crates

| Crate | Responsibility |
| --- | --- |
| `guardian-core` | Domain model, ports and use cases |
| `guardian-capture` | Composition root: capture to a sealed backup, SQLite snapshot (ADR 0005), `build_capture_requests`, disk budget |
| `guardian-deploy` | Composition root for remote mutation: deploy (ADR 0007), source replacement (ADR 0016) |
| `guardian-ssh` | System-OpenSSH adapter: capture, probes, browser, Docker inventory, push, file operations, report, host-key lookup |
| `guardian-askpass` | One-shot loopback password broker and `SSH_ASKPASS` helper (ADR 0017) |
| `guardian-archive` | Deterministic tar.zst writer, hostile-input-safe reader and extractor, upload packer |
| `guardian-encryption` | Streaming AES-256-GCM payload envelope (ADR 0004), recovery bundle crypto (ADR 0013) |
| `guardian-local-repository` | Staging, atomic seal, verification, catalog, retention, recovery bundles, locks |
| `guardian-signing` | Ed25519 node identity: enrollment, status, signing, verification |
| `guardian-os-keyring` | Secrets in Windows Credential Manager or Linux Secret Service |
| `guardian-vault` | Encrypted file vault, explicit fallback for headless hosts (ADR 0006) |
| `guardian-configuration` | Repository and capture-plan stores, file-operation log |
| `guardian-profile-store` | SSH profiles: public data and credential references only |
| `guardian-docker` | Bounded `docker inspect` parser, mount-to-path resolution (ADR 0008) |
| `guardian-database` | PostgreSQL/MySQL dump-tool discovery only; no dump or restore |

## Boundaries

- React components never import Tauri APIs; only `src/shared/commands.ts` does.
- Tauri commands are thin: resolve paths, run a shared service on a
  `spawn_blocking` worker, map errors. No business logic.
- `guardian-core` has no Tauri, React, SSH, keyring or archive dependency.
  Infrastructure plugs in through ports (`SecretStore`, `RemoteBrowserPort`,
  `ProfileStorePort`, storage, clock, audit); adapters live in their own crates
  and use cases do not branch on platform.
- Infrastructure errors become typed errors before reaching any surface.
  Local metadata is versioned and written atomically; configuration holds
  credential references, never secret bytes.

## Desktop UI

- **Servers** (home): saved servers with login method and backup status
  (`backup_status`: health dot, last backup and size, last 14 outcomes; ADR
  0019), Back up, enrollment and deletion; open setup steps sit above the list.
- **Server page** (ADR 0021), tabs: Overview (`server_report`, ADR 0020), Files
  (explorer and file manager, ADR 0015, 0024), Docker (Compose apps,
  containers, mounts), Backups (restore workspace for this server), History
  (`run_history`, ADR 0023). Files and Docker selections share one basket;
  "Review backup" shows the shared preview before "Create backup".
- **Restore** view: every backup, restored to a new path or over the original.
- **Settings drawer**: signing ("protection"), storage, recovery bundle.

Views stay mounted, so a running job survives switching. Captures emit
`capture-progress` (phase, bytes, elapsed; at most 4/s; ADR 0023), transfers
`transfer-progress`. Closing during a job emits `close-while-running`; the
close guard keeps the run or calls `cancel_all_and_exit`. Cancellable runs
live in the shared `JobRegistry` in `guardian-core` (ADR 0010).

## Main flows

- **Enroll** (ADR 0022, 0018, 0017, 0009). Address `user@host[:port]` or a
  `~/.ssh/config` host; the host key is fetched without credentials and pinned
  only after the operator confirms its `SHA256:` fingerprint. Login: a key from
  `~/.ssh` (a lone `.pub` means an agent key) or a password.
  `EnrollVerifiedProfileUseCase` stages the credential, probes, and commits the
  profile only on success. Deleting a server removes its plans, profile and
  secret, never its backups.
- **Capture** (ADR 0015, 0019, 0023). `preview_capture_selection` resolves the
  basket to normalized roots and returns a preview identity; execution
  re-previews, rejects a stale confirmation, saves one plan per server and
  repository, then `guardian-capture` streams tar.zst, encrypts (ADR 0004),
  wraps each data key under the recovery key (ADR 0013), signs and seals
  atomically. Interrupted runs are closed at app start and before each capture.
- **Restore, deploy, replacement** (ADR 0007, 0016). Local restore (CLI, MCP)
  extracts all payloads into fresh staging and publishes with one atomic
  rename; an existing target is a conflict. Deploy pushes a verified backup to
  a new path on a saved server. Replacement takes a safety backup, stages,
  stops previewed containers, renames into place, runs health checks and rolls
  back on failure. All of them preview first and need the exact confirmation.
- **File operations** (ADR 0024, desktop only). Cancellable download and upload
  (never overwrites), new folder, rename, dry-run-first delete via
  `guardian-ssh` (`remote_files`, `transfer`); logged to
  `<app config>/audit/file-operations.jsonl`.
- **Server report** (ADR 0020). `CollectServerReportUseCase`: one fixed
  read-only script (60 s, 256 KiB cap), same for desktop and MCP, never stored.
- **Status and history** (ADR 0019, 0023). Runs append each state to the
  repository's `audit/journal.jsonl` (`fsync` per line); `backup_status` and
  `run_history` read it and `backup_catalog` (no re-hashing).

## SSH

`guardian-ssh` runs the system `ssh` with direct argv, never a shell string.

- **Pinned host.** Ed25519 and ECDSA host keys only. The enrolled key goes into
  a temporary `known_hosts`; every call uses `-F none`,
  `StrictHostKeyChecking=yes`, `GlobalKnownHostsFile=none`. Host-key lookup
  (ADR 0018) uses a throw-away `known_hosts`, no credential, and pins nothing.
- **Identities** (`auth_kind`: `ssh_key`, `ssh_agent`, `password`). Keys use
  `BatchMode=yes`, publickey only, `IdentitiesOnly=yes` and a temporary
  identity file (owner-only ACL on Windows) deleted after the call. A
  passphrase-protected key works only through a running agent; only its `.pub`
  is written (ADR 0009). A password gets one attempt, after host-key checks.
- **Askpass** (ADR 0017). The password never enters argv, environment, a file
  or a log. `ssh` runs the app's own executable as `SSH_ASKPASS`, which takes
  the password once from a `127.0.0.1` broker by a 256-bit one-time token; the
  broker lives for the connect timeout plus 30 s. Every binary calls
  `guardian_ssh::init_password_helper()` first in `main` or fails closed. On
  Windows a helper whose path is not ASCII is started from its own directory.
- **Remote commands** are fixed templates; values are single-quote encoded and
  paths follow `--`. Capture and download use GNU `tar --create --zstd
  --numeric-owner --one-file-system --ignore-failed-read`; exit 1 (file changed
  while read) counts as complete, tar warnings are kept. The browser runs
  `find -printf` on one directory (1 MiB cap, 200 entries per page, cursor
  bound to a listing digest, symlinks never followed). Docker inventory is
  `docker ps` plus `docker inspect` (8 MiB cap). All output is hostile input.
- **Timeouts.** Connect 30 s; ordinary commands idle 5 min, total 15 min.
  Archive streams (capture, download, upload, deploy push) have idle 5 min and
  no total limit: only silence or Cancel ends them. A capture payload is capped
  at 20 GiB and needs that plus 5 GiB free to start. On failure or Cancel the
  child (in its own process group) is killed and the partial file removed.

## Signing identity

Each backup node has its own Ed25519 key. The seed lives in the secret store
(service `ProAnima.VDSGuardian`, account = random credential ID; the vault on
headless hosts), never in a repository, manifest, log or export. Manifests
carry the algorithm and a key ID (SHA-256 of the public key).

Enrollment holds `signing.lock`, writes the intent `signing-enrollment.json`,
generates a seed only if that credential is empty, reads it back, commits
`signing.json` (version, credential ID, algorithm, key ID) and drops the
intent. A leftover intent is finished with the existing secret (`recovered`),
never a new key. A missing secret, key-ID mismatch, unknown field or unsafe
file fails closed; nothing rotates implicitly. `signing status` is read-only;
only `signing enroll` writes, and the desktop asks for explicit
acknowledgement first. Rotation is not implemented.

## Retention

A `guardian-local-repository` API; no surface exposes it yet.

- **Trusted inventory.** A backup counts only if its directory is real, named
  `manifest.backupId`, canonically signed, and its payloads match in length
  and SHA-256. One invalid backup stops the plan.
- **Plan.** Oldest by `sealedAt` (then ID) above `maxBackups`, never below
  `minimumBackups`. The plan ID hashes repository, policy, snapshot and
  deletions; execution holds the repository lock, rebuilds the inventory,
  rejects a stale plan and needs the exact confirmation phrase.
- **Deletion.** After an `approved` audit record, whole directories move into
  `quarantine/retention-<plan-id>/`; a failed move rolls back. On the next
  open, an intent without its `cleanup-ready` marker rolls back and one with it
  resumes cleanup. Contradictory state fails with `RecoveryRequired`; denied
  cleanup returns `CleanupPending`.

## Storage layout

`docs/BACKUP_FORMAT.md` is the on-disk contract (repository layout, manifest,
envelope, compatibility). Threats: `docs/SECURITY_MODEL.md`. Brand, product
standard and studio rules: `AGENTS.md`.
