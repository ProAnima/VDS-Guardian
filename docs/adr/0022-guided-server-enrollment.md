# ADR 0022: Guided server enrollment

Status: accepted and implemented (2026-12). Builds on ADR 0018 (host-key
lookup) and ADR 0009 (agent-backed keys); neither trust rule changes.

## Context

Adding a server took nine fields in expert order: a name first, host, port and
user apart, a host key to paste or fetch with an unlabelled icon, a key file to
find by hand every time, and an acknowledgement checkbox. Most operators
already have what the form asks for on their machine: an `ssh user@host`
habit, keys in `~/.ssh`, and often a `~/.ssh/config` entry for the server.

## Decision

1. **One address field.** The operator types `user@host` or
   `user@host:port`; port 22 is the default. The name is optional and defaults
   to the host. Host and user pass the same validation as before.
2. **The host key is fetched by itself.** Once the address parses and typing
   has paused (600 ms), the form runs the ADR 0018 retrieval: no credential is
   offered and nothing is pinned. Its result is a fingerprint card with one
   explicit action, "Confirm fingerprint". Trust stays an operator act: the
   confirmation is withdrawn on any change of address or key, and the backend
   still refuses an unconfirmed key and a fingerprint that is not the pinned
   key's. Pasting a key by hand stays available behind "Enter key manually".
3. **Keys from `~/.ssh`.** The desktop command `local_ssh_keys` lists public
   keys (`*.pub`) in the operator's `~/.ssh`: at most 64 regular files of at
   most 16 KiB, symlinks skipped, only ed25519 and ECDSA (what enrollment
   supports), with algorithm, comment and fingerprint. A key whose private
   file sits beside it is offered as that private file; a lone `.pub` is
   offered as an agent key (ADR 0009). No private key is read until the
   operator enrolls with it, exactly as before. "Other file…" keeps the file
   picker.
4. **Servers from `~/.ssh/config`.** The desktop command `ssh_config_hosts`
   reads at most 256 KiB of `~/.ssh/config` and returns up to 200 `Host`
   entries that name one concrete host (no `*`, `?` or `!` patterns), with
   `HostName`, `User`, `Port` and the first `IdentityFile` (a leading `~/`
   expanded; any other `%` token or relative path dropped). `Include` and
   `Match` are not followed and nothing in the file is executed. An entry
   with `ProxyJump` or `ProxyCommand` is listed as not supported, because
   enrollment connects directly. Choosing an entry only fills the form.
5. **Desktop only.** Neither command is part of `guardian-mcp`: both prepare
   new local trust, which ADR 0012 keeps to a person.

## Consequences

- A typical server is added by typing `root@203.0.113.10`, checking the
  fingerprint against the provider and pressing Confirm and Add.
- The server is contacted for its key without a separate click once the
  address parses; that contact carries no credential (ADR 0018).
- Hosts behind a jump host still cannot be enrolled.

## Rejected alternatives

- **Accepting the first key seen (trust on first use).** It would pin a key
  nobody compared; the fingerprint confirmation stays.
- **Listing ssh-agent identities (`ssh-add -L`).** Agent keys almost always
  have their `.pub` in `~/.ssh`, and starting another process per form open
  adds a failure mode for little gain.
- **Honouring `Include` and `Match`.** Following them reads files the
  operator did not point at and, for `Match exec`, runs commands.
