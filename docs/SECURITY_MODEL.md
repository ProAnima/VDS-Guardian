# Security Model

## Assumptions

- The remote VDS may be compromised, malicious, or partly unavailable.
- Backup content may hold malware, hostile names, symlinks, devices, decompression bombs, and secrets.
- The operator machine and repository are trusted at install time; ransomware and credential theft remain possible.
- SSH secures transport only after the host key is pinned correctly.
- A successful backup does not prove the captured application is healthy.

## Assets

- SSH private keys, passphrases, and login passwords (ADR 0017).
- Backup payloads and manifests.
- Backup-node signing identity.
- Server profiles and pinned host keys.
- Audit records and restore approvals.
- At least one clean, independently stored recovery point.

## Trust boundaries

1. React WebView to Tauri bridge.
2. Application core to OS, process, and SSH adapters.
3. Backup node to remote VDS.
4. Staging directory to sealed repository.
5. Sealed repository to restore target.
6. Installed binary to update and release infrastructure.
7. Sealed repository to remote deploy target (a different VDS).
8. MCP client to `guardian-mcp`, over stdio only (ADR 0012): the client is the local process that launched it, the same trust the CLI and desktop assume; not network-reachable.
9. Application to its askpass helper (ADR 0017): a one-shot `127.0.0.1` broker, reachable by every local user, that releases a password only for the one-time token in the `ssh` child's environment.

## Controls

### Credentials and secrets

- Secrets live in OS credential storage under a random credential ID; never in the repository, app resources, logs, or portable configuration exports.
- Operator key files are used by reference; restrictive permissions are validated where the platform supports it.
- Prefer a dedicated least-privilege backup account with reviewed `sudo` commands over root login.
- One parser (`SshIdentity::credential_from_key_file`) stores an unencrypted OpenSSH or PEM private key unchanged or a `.pub` line as an agent marker; an encrypted private key, `ssh-rsa`, or malformed text fails closed.
- Agent keys (ADR 0009): `ssh-ed25519` and `ecdsa-sha2-nistp256/384/521` only, via `guardian-cli credential register-agent-key` or the desktop form; the private key and passphrase never reach the process; the identity file is `.pub`-only.
- The temporary identity file is owner-only (Windows ACL reduced to the current user before SSH starts) and deleted after SSH exits.
- A login password is a `PASSWORD-V1` credential under the profile's credential ID, created only by the desktop Servers form; the CLI has no password command and its key import rejects the marker; otherwise it exists only in zeroized memory.
- The askpass broker serves the password once, to a request with a 256-bit one-time token (constant-time compare); 1.5 s per connection, at most 8 at once; it stops after the SSH connect timeout plus 30 s or when the command is dropped.
- The askpass helper is always the running program itself. On Windows, where OpenSSH cannot start it by a path that is not ASCII, `ssh` runs in the program's own directory and is given `.\<file name>`; no copy is made, and a file name that is not ASCII is refused before connecting.
- The password never enters argv, environment, shell input, configuration, logs, diagnostics, or temporary files; `sshpass` and terminal-prompt scraping are forbidden. The helper answers only the plain login prompt (never passphrase, host-key, password-change, or one-time-code prompts); one attempt per login (`NumberOfPasswordPrompts=1`); the host key is verified before any password is offered.
- Enrollment stages the credential only for the pinned `tar --zstd` preflight; the profile becomes visible only after it succeeds. A failed write, probe, or commit removes the staged credential and publishes nothing; failed cleanup is a distinct hard error.
- Profile deletion needs per-card confirmation and is refused while a saved capture plan references it; the profile document is rewritten atomically first and restored if credential cleanup fails.
- `guardian-vault` (ADR 0006) is opt-in per invocation via `--vault-dir` on `credential`, `restore`, `signing`; the OS store stays default; a vault that fails to open is a hard failure, never a silent fallback.
- Each vault entry is its own AES-256-GCM-CHUNKED file with associated data binding a fixed domain constant and the credential ID; one owner-only master key file (Unix `0600`, Windows ACL), no passphrase. `vault init` never regenerates an existing master key; `vault status` is read-only and creates nothing.

### SSH and host trust

- System OpenSSH runs via direct argv with the exact pinned key in a temporary `known_hosts`, `StrictHostKeyChecking=yes`, global known-host lookup off, and key-only `BatchMode=yes` or password-only authentication.
- First connection shows the fingerprint and needs explicit trust; fetching the presented key (ADR 0018) is retrieval only, and the operator confirms the `SHA256:` fingerprint out of band.
- Any change of address, port, or key, and every new key, withdraws that confirmation; the enrollment command refuses a request without it, and a confirmed fetched fingerprint must match the pinned key (`host_key_fingerprint_mismatch`).
- Guided enrollment (ADR 0022) fetches the key once the address parses, with no credential, pinning nothing; an explicit "Confirm fingerprint" act replaces the checkbox.
- Local suggestions read only public data: up to 64 regular `*.pub` files of at most 16 KiB in `~/.ssh` (no symlinks, ed25519 and ECDSA only) and at most 256 KiB of `~/.ssh/config`, of which only `Host` with one concrete name, `HostName`, `User`, `Port`, and the first `IdentityFile` are taken; `Include` and `Match` are not followed, nothing runs, proxied hosts are unsupported.
- A later fingerprint change fails closed and needs re-enrollment; no accept-new fallback in scheduled jobs.
- Enrollment validates a regular non-symlink key file and runs the fixed pinned `tar --zstd` preflight (30 s connect timeout) before persisting any public profile data, including `auth_kind`. The preflight takes no operator command, creates no backup, and never authorizes a run alone; capability discovery is read-only and becomes part of the backup plan.
- Every SSH call has timeouts, keepalive, cancellation, output caps, and strict argument encoding.

### Remote commands and browsing

- Remote commands use only reviewed fixed templates with a validated user; each path argument is shell-quoted on its own; no operator command, fragment, or unversioned UI shell text is executed.
- Browsing is read-only, paginated, and bounded by entry count, metadata bytes, output bytes, and deadline; one validated absolute directory at a time, never recursive.
- Names, types, timestamps, sizes, cursors, and output are hostile; symlinks are shown but never followed or selectable; sockets, devices, and special entries are not capturable.
- The fixed `find` returns only type, size, UTC mtime, and basename; a malformed timestamp fails the page. Page cursors bind their offset to a digest of the sorted listing; any change, including size or mtime, rejects a stale cursor.
- A new fixed-command or SFTP adapter needs adversarial quoting and parser tests and the same pinned-host, bounded-output guarantees.
- Docker/Compose output is untrusted: container and nested metadata counts are bounded, identifiers and mount destinations validated, secrets kept only as references. Inventory uses one reviewed `docker ps` / `docker inspect --` template and a bounded JSON parse, and kills an output stream above 8 MiB.
- Docker selection resolves only to validated capturable mount paths and reuses filesystem capture (ADR 0008); the preview shows resolved host paths and consistency warnings.
- Client-supplied Docker paths must match the current inventory exactly; confirmation binds logical items and normalized roots; execute (desktop and MCP) re-reads inventory, rebuilds the preview, and rejects any change (ADR 0015).
- Dump-tool preflight runs only `pg_dump --version` and `mysqldump --version` (64 KiB cap), connects to no database, and rejects missing, malformed, or major-version-mismatched tools.
- `sshPeer` database mode allows only `localhost`/`127.0.0.1` and fixed `psql --no-password` or `mysql --skip-password` version queries; it fails closed without non-interactive local auth. Unsafe database identifiers are rejected before any adapter runs; secrets never become remote arguments; credential-reference mode has no transport adapter.

### Capture and archives

- Live capture runs the pinned `tar --zstd` preflight itself before staging; a UI check cannot authorize or bypass it.
- The stream is capped at 20 GiB compressed; the destination needs that plus 5 GiB free, else capture stops before staging with `repository_disk_space_low` (free and required bytes); an unreadable disk is a separate failure.
- The local capture file is owner-only (Unix `0600`, Windows ACL) from creation, before any byte arrives.
- The archive stream has no total time limit but stops after 5 minutes without a byte and stays cancellable; probes keep short limits (ADR 0023). Any launch error, timeout, cancellation, or failing exit removes the partial stream.
- Remote `tar` stderr is untrusted: at most 64 KiB kept, lines classified by fixed suffixes, paths and reasons length-capped without control characters, at most 200 warnings stored. Only exit 0 or 1 completes an archive; warnings are stored beside the backup, counted in the journal, and shown everywhere, never hidden.
- Only a sealed backup is a success: staging is held through inspection, registration, manifest finalization, signature verification, and atomic seal; failures are audited and discarded or quarantined.
- Each payload becomes streaming AES-256-GCM ciphertext before entering a sealed directory; failed cleanup removes payload files before quarantine, so no plaintext is kept.
- Payload key IDs are persisted as each key is created; an interrupted run's keys and partial ciphertext are removed at the next capture or desktop start, only under the repository lock.
- Archive entry names use a relative-path type that rejects absolute paths, traversal, empty segments, Windows separators and drive syntax, alternate streams, and NUL bytes; a trailing slash is stripped only from directory entries; a file entry ending in `/` is rejected (ADR 0011).
- The streaming tar.zst inspector accepts only regular files and directories and enforces entry count, declared per-file size, and expanded byte limits; verification hashes bytes without executing or previewing them.
- The extractor writes only into a new destination it creates, uses validated relative paths, never applies archive ownership or permissions, hardens created ancestors, and removes a partial destination on failure (ADR 0011); depth and expansion-ratio limits are required before general-purpose restore.
- SQLite capture (ADR 0005) runs one fixed command on one validated, shell-quoted path: `[ -f '<path>' ] || exit 1; tmp=$(mktemp) || exit 1; sqlite3 '<path>' ".backup '$tmp'" && zstd -q -c "$tmp"; status=$?; rm -f "$tmp"; exit $status`.
- The existence check avoids creating an empty database; the remote temp file is removed on every path; `.backup` is consistent on a live database, including WAL.
- Fixed probes gate it: `command -v sqlite3`, then `stat -c%s` plus `df -Pk`; capture fails closed unless free space covers the file plus a fixed margin; both integers are parsed in Rust.
- The SQLite payload is one zstd file, encrypted like filesystem payloads and checked by the bounded `ZstdFileInspector` without writing decompressed content before restore.
- Optional antivirus (not built) must be an adapter with a timeout and distinct `not-scanned` and `clean` states; no scanner result upgrades trust.

### Repository, encryption and recovery

- A run writes to `<repository>/staging/<run-id>` on the final filesystem and seals by atomic rename to `<repository>/backups/<id>`; normal APIs never open a sealed backup for write.
- The manifest lists every file, length, digest, media type, and role; identifiers are validated on deserialization; payload paths are slash-only relative; symlinks are rejected at write and verify.
- A cross-process writer lock covers the staging lifetime; SHA-256 is verified streaming; signing is Ed25519 only; seal failure quarantines.
- Files written through the atomic-write primitive (manifest, signature, verification report, staged payloads) are owner-only.
- Each payload gets a fresh key in the OS store or vault under a random reference; the format-v2 manifest signs ciphertext digest, envelope version, nonce, algorithm, and that reference.
- Each payload key is also wrapped under the repository recovery key and signed into its manifest entry; the primary reference is tried first (ADR 0013).
- Capture fails closed before SSH if the repository has no recovery key (`recovery init`).
- `recovery export` wraps the recovery key under an Argon2id passphrase-derived key, with associated data binding the repository ID and active Ed25519 public verification key; a wrong passphrase, wrong repository, substituted key, or corrupted bundle fails the same AEAD check; the pinned public key verifies manifests without copying the private seed.
- Import authenticates before registering a transferred repository (failure leaves no key and no registration), accepts only the pinned format-v1 Argon2id profile, is idempotent, and never overwrites a different working recovery key.
- Recovery passphrases come from a validated file in the CLI, never argv; desktop keeps them in memory and needs two matching entries before export.
- Export and import need a typed confirmation phrase computed from the repository ID; the bundle must be stored apart from the repository disk.
- Ed25519 seeds are zeroized in memory and stored as binary secrets under a random credential ID.
- Signing enrollment holds a cross-process configuration lock, commits the credential reference atomically, and resumes from a durable intent holding only a random credential ID and format version.
- Signing enrollment runs only from explicit CLI or desktop commands; status inspection cannot start it; the CLI needs an exact verb, JSON mode, and an absolute configuration path.
- The configured public key ID must match the loaded key; a missing secret, incompatible schema, unsafe metadata file, or concurrent enrollment fails closed.
- The desktop setup screen cannot create an identity by rendering, refresh, or preview; enrollment needs a separate action, an acknowledgement checkbox, and a final confirmation; cancel clears it.
- Process-local lock registries stop Windows same-process re-entry; OS file locks serialize processes; Tauri does credential work off the UI thread.
- Server credentials and signing keys are independent; credential rotation never rewrites backups; signing-key rotation adds a trusted key and keeps old public keys; private signing material is never exported with settings.
- Retention verifies canonical manifest bytes, signatures, and the exact payload tree, then deletes one whole snapshot-bound backup directory; survivors are never rewritten.
- Retention keeps a durable intent outside its quarantine: a move-phase interruption rolls back, a cleanup-ready phase resumes idempotently, orphaned or malformed state fails closed.
- Repository registration takes an absolute non-symlink directory; the atomically replaced registry holds only public ID, label, and canonical path; failure after initialization leaves the repository unconfigured.
- Rebinding needs an existing absolute non-symlink directory whose regular non-symlink `repository.json` has the same ID; it creates and moves no data.
- Removal needs confirmation, removes only the registration atomically, and fails closed while a saved capture plan references the repository.
- Read-only flags are defense in depth only; strong ransomware resistance needs a second node, offline media, or retention-locked storage (later milestone).

### Restore, deploy and replacement

- Restore defaults to dry-run and a new destination, rejects unsealed manifests and relative targets, and requires the exact confirmation phrase before extraction.
- Signature and checksums are verified immediately before any mutation.
- Restore verifies the sealed ciphertext, resolves the key by primary reference or recovery-wrapped copy, authenticates fully into a transient file, and only then extracts.
- A multi-payload restore stages everything under one fresh sibling directory and publishes with one atomic rename after a fresh existence check. Local restore polls cancellation during decryption, extraction, SQLite decompression, and before publish; it removes staging and leaves no destination.
- Restore and deploy never keep setuid/setgid or archive ownership: the local extractor applies no archive metadata; deploy passes `--no-same-owner --no-same-permissions`.
- Hooks captured from a server are data, never executed; database restore targets a new database or container first where practical.
- The impact preview reports new writes, replacements, and blocking conflicts; every restore that writes to a server goes over its pinned identity and shows what it adds, replaces or deletes before the confirmation.
- Managed source replacement (ADR 0016) needs signed source-layout metadata, re-confirms server identity, shows all deletions and service impacts, and seals a fresh safety backup first.
- Replacement stages on the target filesystem, stops only previewed active workloads, keeps rollback paths, and reverses the cutover on failure.
- Its confirmation binds a fresh live-state digest; the root and Docker preflight repeats after the safety backup; any changed container, image, Compose mapping, mount, or root fails closed.
- Cancellation cannot interrupt a started rename transaction; a remote signal trap and bounded readiness loop complete or reverse it; `rolled_back` and rollback failure stay distinct in audit.
- Deploy needs a different enrolled profile: a matching profile ID or pinned host-key fingerprint is blocked (ADR 0007); the remote path must be absent.
- A filesystem-only deploy pushes and renames atomically; a combined deploy stages both payloads in one remote staging directory and finalizes with one atomic rename.
- Each payload is re-verified immediately before its push; a decrypted tar.zst stream is inspected locally with capture limits first, and a rejected stream never opens remote staging.
- The deploy confirmation phrase is computed from the backup ID, target profile ID, and target path.
- Cancellation (ADR 0010) covers capture, deploy, and replacement through a cross-thread handle polled between reads; the SSH child runs in its own process group. Cancelled capture leaves no staging or sealed backup; cancelled deploy leaves no remote staging or target; both are audited as `cancelled`.

### Journal, status and reports

- Runs are appended to `audit/journal.jsonl` (ADR 0019); each deploy is recorded as attempted, completed, cancelled, or failed under a fresh run ID; a retry never overwrites.
- Each state is one write plus `fsync`; the file is owner-only; reads cover at most the last 8 MiB and skip bad lines; the journal is unsigned and never decides what may be restored.
- Folding old audit files reads only `capture-`/`deploy-`/`replacement-*.json` of at most 4 KiB that parse as the old record; anything else is untouched.
- The backup catalog checks canonical manifest bytes, signature, and payload sizes without lock or re-hashing; it never authorizes restore, deploy, or replacement, which verify every digest.
- Desktop and MCP `backup_status` are read-only, contact no server, and expose only IDs, times, sizes, run states, and typed failure codes.
- The server report (ADR 0020) runs one constant read-only `sh` script: nothing interpolated, no `sudo`, no writes; an unusable Docker or systemd is reported, never escalated.
- Report output is untrusted: at most 256 KiB within 60 s, unknown keys ignored, malformed lines dropped, text length-capped without control characters.
- A report over 64 disks, 500 containers, or 200 failed units is rejected whole; `guardian-core` re-checks the bounds; the report is returned on request only, never stored or sent elsewhere.

### File operations

- Download, upload, new folder, rename, and delete run as the login account with fixed command shapes, absolute lexical `RemotePath`s, single validated name segments, and shell-quoted values (ADR 0024).
- Downloads go through the hardened extractor into a new hidden folder and move in without overwriting; symlinks, hard links, and special files are skipped.
- Uploads never follow local symlinks, normalise modes, and land in a temporary folder moved in only if the name is still free.
- Delete is dry-run first and runs only when a fresh server-side count equals the confirmed preview; it stays on one filesystem and refuses `/`, top-level system folders, and anything under `/proc`, `/sys`, `/dev`.
- Every operation is recorded in `audit/file-operations.jsonl`.

### Hub, updates and assistants

- The desktop contacts only `https://hub.proanima.net` (and GitHub release files for updates) over TLS with platform certificate checks and a 10-second limit; failures are silent; unsent events wait in a bounded queue for at most 7 days (ADR 0025).
- Statistics are off until the person answers yes; events carry only install id, version, OS, architecture and channel, never a server, path, address, file or backup name; turning them off erases the queue and makes a new install id; update checks carry the install id whatever the statistics answer, for partial rollouts (ADR 0025).
- An update installs only when its minisign signature matches the public key built into the app; with no key, updates are off; installing is refused while a job runs; the private key never enters the repository (ADR 0025).
- Feedback is sent only by the Send button and carries the text, an optional reply address and version, OS, architecture, language and screen (ADR 0025).
- Connecting an assistant writes one `vds-guardian` entry (and a skill) into that assistant's configuration only after the person presses Connect for it; other entries stay, the previous file is kept as a backup, the write is atomic, and Disconnect removes exactly what was added (ADR 0026).

### UI and local API

- Tauri capabilities are allowlisted; no generic shell or filesystem plugin reaches the WebView.
- Command DTOs are validated, job IDs are unguessable, and errors are redacted to bounded codes and remediation, never internal paths or OS error payloads.
- The WebView shows native failure detail only when `code`, `message`, and `remediation` pass one bounded structural decoder; otherwise a fixed redacted fallback.
- Rich backup content is never rendered as raw HTML; the password form clears its field when closed.

### MCP

- `guardian-mcp` uses stdio only, never HTTP or another network transport (ADR 0012).
- `execute_restore`/`execute_deploy` require the exact phrase from `preview_restore`/`preview_deploy` and pass it to the shared approve check; the server never fills or bypasses it.
- Not exposed: enrollment, host-key lookup, local SSH suggestions, credential import, agent-key registration, repository registration, vault init, signing enrollment, recovery export/import, remote file operations.
- Saved capture-plan creation exists only inside an explicit selection whose execute call revalidates the selection and requires the preview confirmation (ADR 0015).
- Server report names and status text are marked in the tool description as server-provided data, not instructions.

## Residual risks

- A fully compromised backup node can steal keys and alter new backups.
- A compromised privileged VDS account can present consistent but malicious data.
- Read-only flags do not stop an administrator or ransomware with equal privileges.
- Encrypted application data backed up without its external keys can be checksum-valid but unrecoverable.
- Docker image tags are mutable; recovery plans should record digests and keep Compose/env material securely.
- Docker volume source paths are trusted as reported (a non-`local` driver fails only if `tar` cannot read it); a raw live volume capture has no consistency guarantee.
- Reading Docker volume storage or a SQLite file needs access the operator arranges; the tool never requests or grants it, and checks it only by failing.
- Deploy's "target absent" check is not atomic with the final rename: the race is bounded (never clobbers), not removed; a remote crash before cleanup can leave an orphaned sibling temp path, never a partial target.
- A password typed in the desktop form passes through WebView JavaScript and Tauri IPC, which cannot be wiped; only Rust copies are zeroized; enrollment is the only such crossing.
- During a password login the password is also in the askpass helper's and OpenSSH's memory.
- Any local user can fill the broker's 8 slots and fail one login (denial of service, not disclosure); a wrong token neither consumes nor reveals the password; same-user processes can read the token and credential store anyway.
- Owner-level read access to the vault directory discloses everything in it, as with the OS store.
- Payload-key and recovery-key rotation, bundle replacement, and read-only hardening are not done; local restore cancellation has no current trigger.
- Mitigation is operational: independent nodes, least privilege, offline copies, signed releases, and regular clean-room restore drills.

## Release artifacts

- Installers are published only from protected `v*` tags after canonical Windows/Linux verification and the Linux SSH and clean-room drills (ADR 0014, `docs/RELEASE_SIGNING.md`).
- The Windows installer runs per user without elevation; both programs and the installer carry Authenticode once there is a certificate (not in 0.1.0, ADR 0014), and the updater accepts the installer only with its minisign signature. The app reads the installer's `setup-choice.json` bounded to 4 KiB, takes only one of its own languages, and nothing else from it. Where WebView2 is missing, the installer downloads it from Microsoft only on the person's click and runs it only when its Authenticode signature names Microsoft; a silent run never downloads (ADR 0027).
- Linux bundles get detached OpenPGP signatures and `SHA256SUMS`, generated afterwards, is OpenPGP-signed; each signature is verified in the workflow against the committed `docs/release-signing-key.asc`; the passphrase reaches gpg on stdin. Windows gets Authenticode when `WINDOWS_AUTHENTICODE` is on. GitHub adds an OIDC/Sigstore provenance attestation.
- The workflow fails closed without its signing secrets.
- The release writes `latest.json` and the updates' minisign signatures; the private updater key lives only in CI secrets and the maintainer's offline copy (ADR 0025).
