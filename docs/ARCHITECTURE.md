# Architecture

Both executables call the same Rust library. No backend server, embedded browser, account, or network connection is needed at runtime.

| Component | Responsibility |
| --- | --- |
| `src/lib.rs` | Job schema, pattern matching, root and reparse checks, snapshots, baseline storage, and deterministic planning |
| `src/apply.rs` | Single-writer lock, plan revalidation, staged copies, version recovery, and successful two-way baseline updates |
| `src/desktop.rs` | Native eframe/egui window, rfd folder dialogs, background worker, preview, confirmation, and local job history |
| `src/cli.rs` | Compare, sync, batch, watch, output, and exit codes |
| `tests/` | File-system and subprocess tests using temporary fixtures |

## How a plan is built

Canonicalize both roots, reject overlap, and check their ancestors. Scan relative Unicode paths in deterministic order. The recovery namespace is reserved. Apply exclusion patterns before traversing directories. Inspect both sets of immediate children using symlink metadata before descending on either side. A special entry masks that relative path and its subtree on both sides. Its ancestors are protected against directory removal. Read failures invalidate the entire preview.

A file snapshot stores length, modification time, and optionally a BLAKE3 digest. Directory snapshots record type without using timestamps. Two-way compares both current states with the last successful baseline. Equal current entries need no transfer. A change on one side can be propagated. Incompatible edits, type mismatches, and conflicting parent-folder removals require manual resolution.

## Applying changes

1. Acquire an OS-backed file lock in application data and compare again. Reject a stale or conflicting plan.
2. Create missing directory containers before children. Process removals deepest first. Check entry signatures and parent paths before file operations.
3. Stage a copy in the destination directory, preserve its modification time, flush it, and verify using the configured comparison method. Move an existing destination to a uniquely named recovery directory before publishing the new file with a no-clobber operation.
4. Archive individual removed files. Remove a directory only when empty. A run never recursively deletes a user tree.
5. For Two-way, rescan and check the expected result before atomically replacing the baseline JSON. Errors leave the last successful baseline in place.

The archive and placement steps are separate operations. A failure can leave a partial run. See [recovery](USER-GUIDE.md#recovery).

## Local data

`%LOCALAPPDATA%\Polar Spark\SuperFileSync` holds baseline JSON named by a hash of the folder pair and settings, a process lock, recent job paths, and the latest 100 desktop sync attempts. Baselines contain relative paths, metadata and content digests when enabled. Saved job files contain paths and settings. Keep these files private when paths or filenames are sensitive.

Deleting application data resets your two-way history. On the next run existing one-sided files are treated as additions. Always review the first new comparison. The original files and recovery versions live in the selected folders.

## Interface

The dark sidebar groups folder sync, saved jobs, history, and help. The preview uses explicit action labels as well as color. Filters stay collapsed until needed. These decisions follow the hierarchy, contrast, and progressive disclosure principles in [Figma's UI design guide](https://www.figma.com/resource-library/ui-design-principles/). The screenshot in this project is from the running application with disposable sample data.

## Brand and Windows integration

The sidebar and window use a PNG rendered from the original [vector mark](../assets/mark.svg). The Windows executable embeds a multi-size icon resource built with the Windows SDK. The native workspace uses mint for the left endpoint and blue for the right endpoint. Action labels convey copy direction and archiving without relying on color.

The Rust scheduling adapter invokes a fixed Windows PowerShell script that uses the Task Scheduler COM API. Job paths and settings travel separately as JSON. Tasks are scoped by Windows account SID and job path, run without elevated privileges, and invoke the desktop executable with a dedicated headless entry point. This entry point uses the same comparison, conflict detection, locking, and archive logic as interactive syncs. Each run saves an atomic result record in local application data.
