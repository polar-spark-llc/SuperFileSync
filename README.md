# SuperFileSync

SuperFileSync is a Windows desktop app for comparing and synchronizing two folders. Review the proposed changes, see which direction each file will travel, and confirm before anything in either folder changes. The desktop app and command-line tool share the same Rust engine.

[Download for Windows x64](https://github.com/polar-spark-llc/SuperFileSync/releases) · [User guide](docs/USER-GUIDE.md) · [Build from source](CONTRIBUTING.md) · [MIT license](LICENSE)

![SuperFileSync showing a Mirror preview with copy and archive actions](docs/workspace.png)

## First run

1. Download the release ZIP and its SHA-256 checksum. Run `Get-FileHash .\SuperFileSync-0.2.0-windows-x64.zip` in PowerShell and compare the hash with the published value.
2. Extract the ZIP to a folder and open `SuperFileSync.exe`. The Windows preview is unsigned. If you prefer to build it yourself, follow the [build instructions](CONTRIBUTING.md).
3. Choose two existing test folders. Start in **Update**, click **Compare folders**, and read the preview. **Synchronize** opens a separate confirmation.

## What it does

| Mode | When to use it | What happens |
| --- | --- | --- |
| Update | Add work to a backup | Copies left-only files and newer left versions. Keeps newer and right-only files. |
| Mirror | Keep a replica | Makes the right side match the left within your filters. Archives right-only and replaced files. |
| Two-way | Work in either folder | Remembers the last successful two-way run. Propagates additions, edits, and deletions. Conflicting changes stop the run. |

Compare by BLAKE3 content digest or by modification time and size. Save jobs as readable JSON, filter paths, search the preview, and review desktop run history. Use `sfs.exe` for unattended jobs, sequential batches, and polling. Overwritten or removed files are kept under `.superfilesync-history` in the affected root.

## Automatic jobs

Choose **Schedule job** from the workspace. Select **Daily** or **Weekdays**, enter a local time, and click **Create schedule**. The **Schedules** page shows your registered tasks, their next trigger and last result. Windows runs the job with the desktop app closed. See [scheduling and account options](docs/USER-GUIDE.md#windows-task-scheduler).

## Scope of the Windows preview

Windows x64 and ordinary files on local NTFS volumes are the tested target. This is an independent implementation. It includes no FreeFileSync code, services, or paid features. SFTP, cloud APIs, VSS snapshots, move detection, and replication of Windows security descriptors or alternate data streams are outside this release. A recovery folder on the same disk cannot protect against disk failure.

## Documentation

- [Using the desktop app, CLI, filters, scheduling, and recovery](docs/USER-GUIDE.md)
- [Comparison rules, write sequence, and storage](docs/ARCHITECTURE.md)
- [Troubleshooting and limitations](docs/TROUBLESHOOTING.md)
- [Build, test, and package a release](CONTRIBUTING.md)
- [Security and privacy](SECURITY.md) and [release notes](CHANGELOG.md)

The original project code and documentation are MIT licensed. Dependencies and bundled fonts retain their own licenses. The Windows ZIP includes dependency notices.
