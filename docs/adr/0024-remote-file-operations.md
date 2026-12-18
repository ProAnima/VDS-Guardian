# ADR 0024: Remote file operations

Status: accepted and implemented (2026-12).

## Context

The operator asked for a full file manager on a server's Files tab, not only
backups: download files and folders, upload them, create a folder, rename and
delete. These are the first operations that change a server on request outside
restore and deploy, so they need the same discipline: fixed commands, typed
inputs, a preview before anything destructive, no silent overwrite, and a
record of what was done.

## Decision

1. **Scope and rights.** Download, upload, new folder, rename within the same
   folder, and delete. Everything runs as the server's login account over the
   pinned SSH profile; nothing uses `sudo`. None of it is part of `guardian-mcp`.
2. **Inputs.** A path is an absolute lexical `RemotePath`. A name is one path
   segment: not empty, not `.` or `..`, no `/`, no control characters, at most
   255 bytes. Every value reaches the server through the reviewed shell
   quoting; the command shapes are fixed.
3. **Download.** Items of one folder are streamed as
   `LC_ALL=C tar --create --zstd --ignore-failed-read -C <folder> -- <names>`
   (diagnostics become warnings, as in ADR 0023). On this computer the stream
   is extracted by the hardened extractor into a new hidden folder inside the
   chosen local folder; symlinks, hard links and special files are skipped and
   reported, nothing is extracted outside that folder, and permissions are
   narrowed. Each top-level item is then moved into the chosen folder under its
   own name, or as `name (2)`, `name (3)`… when that name exists: a local file
   is never overwritten.
4. **Upload.** Local files and folders are walked without following symlinks;
   symlinks and special files are skipped and reported. They are archived on
   this computer with normalised modes (files 0644, folders 0755) and streamed
   into a new `.guardian-upload.XXXXXX` folder inside the target. Only when
   none of the top-level names exists in the target are they moved in;
   otherwise nothing is moved, the temporary folder is removed and the upload
   fails as a conflict. The page checks for conflicts before it starts.
5. **New folder and rename.** `mkdir` of a new name in an existing folder;
   rename of an item to a new name in the same folder, refused when the new
   name exists (`mv -n`, then a check that the old name is gone).
6. **Delete is dry-run first.** A preview counts the entries and size
   (`find -xdev`, `du -sk`) and the page shows path, count and size. The
   deletion runs only if a fresh count on the server equals the confirmed one,
   with `rm -rf --one-file-system`. `/`, the top-level system folders (`/bin`,
   `/boot`, `/dev`, `/etc`, `/home`, `/lib`, `/lib64`, `/opt`, `/proc`, `/root`,
   `/run`, `/sbin`, `/srv`, `/sys`, `/tmp`, `/usr`, `/var`) and anything under
   `/proc`, `/sys` and `/dev` are refused.
7. **Long transfers.** Download and upload streams, and the deploy and restore
   push streams, have no total time limit; 5 minutes without a byte or Cancel
   end them (as ADR 0023 did for captures). Transfers report progress as
   `transfer-progress` and can be cancelled.
8. **A record.** Every operation appends one line to
   `<app config>/audit/file-operations.jsonl`: time, server, operation,
   paths, outcome and failure code. It is the operator's own history on this
   computer and is never sent anywhere.

## Consequences

- Files move between this computer and a server without a second tool, and
  nothing on either side is overwritten without the operator removing it first.
- A deletion cannot run on a different tree than the one confirmed, and cannot
  remove a system folder or cross into another filesystem.
- A Windows computer cannot store some Linux names (`aux`, `a:b`); such a
  download fails with nothing moved into the chosen folder.

## Rejected alternatives

- **SFTP.** Batch mode takes its own command language from the caller; the
  reviewed tar streams and quoting already cover what is needed.
- **Overwrite on upload or download.** One mistyped folder would replace live
  data; removing first is an explicit, previewed act.
- **Rename across folders (move).** It turns a local edit into a cross-tree
  operation; it can come later with its own preview.
