# Decisions

Each record is one decision with its reasons. Later records may change earlier ones; the newer wins. Older records mention `CODEX.md` and long plan sections that were folded into `AGENTS.md` and `DEVELOPMENT_PLAN.md` on 2026-12-17.

Write a new record only for a security, format, protocol or hard-to-reverse choice: one page with context, decision and consequences.

- [0001](0001-platform-and-stack.md) — Rust core, Tauri desktop, React UI
- [0002](0002-secret-and-server-access.md) — Referenced credentials and least-privilege SSH
- [0003](0003-database-dump-version-compatibility.md) — Major-version parity for database dumps
- [0004](0004-payload-encryption-envelope.md) — Per-payload streaming AES-256-GCM envelope
- [0005](0005-embedded-database-snapshot-adapter.md) — Embedded-database snapshot adapter using `sqlite3 .backup` + zstd
- [0006](0006-headless-secret-vault.md) — Encrypted local file vault for headless secret storage
- [0007](0007-remote-deploy-to-a-new-vds.md) — Remote deploy — push a sealed backup onto a new/clean VDS
- [0008](0008-docker-mount-capture-strategies.md) — Docker named-volume and bind-mount capture via existing inventory data
- [0009](0009-ssh-agent-backed-identities.md) — SSH-agent-backed identities for encrypted keys
- [0010](0010-operator-triggered-cancellation.md) — Operator-triggered cancellation
- [0011](0011-archive-path-validation-hardening.md) — Archive path validation hardening
- [0012](0012-mcp-server-for-headless-and-agent-access.md) — MCP server for headless and agent access
- [0013](0013-portable-repository-recovery-key.md) — Portable repository recovery key
- [0014](0014-signed-desktop-release-artifacts.md) — Signed desktop release artifacts
- [0015](0015-simple-server-explorer-and-manual-selection.md) — Simple server explorer and manual selection are the primary product path
- [0016](0016-guided-source-restore-and-managed-cutover.md) — Guided source restore and managed cutover
- [0017](0017-password-login-via-askpass-broker.md) — Password logins through a one-shot askpass broker
- [0018](0018-host-key-lookup-with-fingerprint-confirmation.md) — Host-key lookup with fingerprint confirmation
- [0019](0019-run-journal-backup-catalog-and-server-status.md) — Run journal, backup catalog and server backup status
- [0020](0020-on-demand-server-report.md) — On-demand server report
- [0021](0021-server-page-as-the-workspace.md) — The server page as the workspace
- [0022](0022-guided-server-enrollment.md) — Guided server enrollment
- [0023](0023-trustworthy-capture-runs.md) — Trustworthy capture runs
- [0024](0024-remote-file-operations.md) — Remote file operations
- [0025](0025-updates-statistics-and-feedback-through-hub.md) — Updates, statistics and feedback through ProAnima Hub
- [0026](0026-connecting-ai-assistants.md) — Connecting AI assistants
- [0027](0027-windows-installer-from-proanima-setup.md) — The Windows installer is ProAnima Setup
