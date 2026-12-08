# Troubleshooting

| Symptom | What to do |
| --- | --- |
| The app will not start | Use the x64 release on Windows 10 or 11. If Windows specifically reports a missing VCRUNTIME140.dll, install the [Microsoft Visual C++ x64 redistributable](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist). The GUI needs an OpenGL-capable graphics driver. The CLI runs without a graphics context. |
| A symbolic link or junction is listed under Skipped entries | No action is required. The rest of the job can proceed. The app leaves this path untouched on both sides. To synchronize its target intentionally, create a separate job using the real target directory. Selected roots and their ancestors must be ordinary directories. |
| A plan became stale | Close applications writing to either folder, compare again, and review the new plan. |
| A schedule did not run | Open Schedules, refresh and check the next trigger and last result. Confirm the machine was available and the executable, JSON file, and both roots still exist. The default requires a signed-in session. |
| Windows denies a signed-out schedule | Check your organization's batch-logon policy. S4U runs cannot use network resources or encrypted files. Use the signed-in option when appropriate. |
| Another sync is running | Wait for the active job in this Windows profile. Windows releases the lock when the process exits. Deleting the lock file is unnecessary. |
| Access denied or disk full | Check file locks, write permissions, free space, and the recovery folder. Earlier actions may already have completed. Avoid running as administrator just to bypass a permissions issue. |
| Two-way reports an unexpected deletion | Stop. Check the drive letters, mounted volumes, job paths, and the contents of both roots. Restore from a separate backup if needed. |
| A comparison is slow | Content comparison reads the full files. Narrow the job with exclusions or choose time and size if its limits are acceptable. |
| Case collision | Align the spelling and capitalization of the path on both sides before syncing. Use an intermediate name for case-only renames on Windows. |

## Limits

- Ordinary file data, file modification times and the directory structure are in scope. ACLs, ownership, alternate data streams, sparse-file layout, creation times, directory timestamps, and hard-link relationships are outside the copy contract.
- This release has no VSS snapshot, remote protocol client, cloud provider integration, automatic version pruning, or automatic conflict merge. Renames can result in a copy and archive. Mapped drives, network shares, removable disks with coarse timestamps, and cloud-managed folders have no compatibility guarantee.
- Scans and previews use memory proportional to the number of entries. Content hashing, preflight checks, and post-copy verification can involve multiple passes. Watch polls the tree.
- A sync is not a transaction across an entire folder pair. Interruption after archiving and before replacement can leave a path absent. Look for its prior version in recovery. Interrupted temporary files may remain. Inspect them before removal.
- Use ordinary folders under your control. Another process actively changing path components during a write can race checks. Independent machines or Windows accounts do not share the application lock.
- Keep a separate backup for important data and test restore procedures before relying on unattended jobs.
