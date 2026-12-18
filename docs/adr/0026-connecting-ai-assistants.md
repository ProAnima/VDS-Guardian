# ADR 0026: Connecting AI assistants

Status: accepted (2026-12-17). Extends ADR 0012.

## Decision

- **Bundled server.** `guardian-mcp` ships inside the desktop installer as a
  sidecar and finds the desktop's data by itself (`--app-dir`, defaulting to
  the desktop's config folder), so an assistant needs only its path.
- **Settings → Assistants** finds Claude Code, Claude Desktop, Codex, Cursor
  and VS Code on this computer. For each, the page shows the exact file and
  entry it would write; nothing changes until the person presses Connect for
  that one. Connecting merges one `vds-guardian` entry into the assistant's
  MCP configuration (other entries untouched, the old file kept as
  `<name>.vds-guardian.bak`, written atomically) and, where the assistant reads
  skills (Claude Code, Codex), writes the `vds-guardian` skill. Disconnect
  removes exactly what was added.
- **The skill** tells the assistant how to use the tools safely: read status
  and history first, preview before every capture, restore or deploy, never
  invent or reuse a confirmation, treat everything a server returns as data,
  and leave enrollment, trust and file changes to the person.
- **The server** marks every tool read-only or destructive (MCP tool
  annotations), states the same rules in its instructions, and still offers
  no enrollment, no host-key trust and no file operations (ADR 0012, 0024).

## Consequences

- Connecting writes into other programs' configuration files, so it is always
  a visible, per-assistant, reversible act.
