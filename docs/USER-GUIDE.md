# User guide

## Compare and apply

Choose two existing folders with **Browse**, or enter absolute paths. For Update and Mirror, the left folder is the source. For Two-way, keep the same folder order each time. Do the first run with disposable copies of your data.

**Compare folders** scans both trees. It can create the application data directory outside the selected folders. The preview lists relative paths, proposed actions, reasons, and bytes to copy. Matching items are counted separately. In Update, skipped right-only and newer right-side files do not appear. Searching the preview only changes the visible rows. Synchronize applies the entire reviewed plan.

Open **Comparison and filters** before comparing to change the rules. Changing a setting invalidates the preview. **Synchronize** asks for confirmation, checks the folders again, and stops if the preview is stale. Keep other apps from editing the folders during a run. Desktop attempts appear under **Run history**. A sync can partially complete if a drive disconnects or an error occurs. Compare again before retrying.

## Skipped entries

Symbolic links, junctions, other reparse points, and special entries inside a selected folder appear under **Skipped entries** in the preview. Expand the list to see the side, relative path, and reason. The CLI also lists skipped entries. A skipped entry does not stop the rest of the job. All three modes leave both that path and its counterpart untouched, including any subtree. For example, a link on the left cannot cause Mirror to archive a real directory on the right.

A successful Two-way run drops skipped subtrees from its baseline. If the link is later removed, a surviving ordinary counterpart is treated as a new addition. Selected roots and their ancestors still must be ordinary directories. Unreadable ordinary files and unexpected path changes still stop the run.

## Read scan progress

During **Finding files**, the status area shows the number of entries visited across both folders, the latest path, and elapsed time. The total is unknown while the folders are being enumerated.

With **Content** comparison, **Reading file contents** shows completed files, bytes read across both folders, and a progress bar. A large file advances the bar while it is being read. **Comparing paths** measures the work of building the change preview. Time and size comparison goes directly from discovery to comparing paths.

Once a phase has a known total and a measured processing rate, the app shows an approximate time remaining for that phase. If five seconds pass without a scan update, elapsed time keeps ticking and a notice replaces the estimate. Slow storage can cause a pause. New activity clears the notice automatically. The same scan feedback appears during the synchronization recheck and final two-way scan.

## Choose a mode

- **Update** copies left-only and newer left files to the right and keeps destination-only files. A left-only file will be copied again if you remove its right-hand copy. If different contents have the same modification time, content comparison reports a conflict.
- **Mirror** treats the left as authoritative even if a right-hand file is newer. Right-only files go into recovery. Empty right-only directories are removed after their contents are handled. Check especially carefully when the source is unexpectedly empty.
- **Two-way** starts by merging one-sided entries. If both sides already have different versions of a file, it reports a conflict. After the first successful sync it can tell a deletion from an addition using its local baseline. Synchronize even an empty first preview to record the baseline.

The baseline belongs to the exact ordered pair of canonical paths, comparison method, and filter strings. Changing any of these can start a fresh history. A saved job contains settings only. Loading it on another computer starts with that computer's history. Do not reuse the same drive letter or mount path for unrelated datasets.

## Comparison methods and filters

**Content** reads each file and compares its BLAKE3 digest. Files with identical content count as equal even if their timestamps differ. **Time and size** uses byte length and the exact modification time. This is faster, but a change that preserves both can go undetected. Use Content if timestamps are unreliable. Neither method checks Windows permissions or alternate streams.

Patterns match case-insensitive relative paths using forward slashes. Separate patterns with semicolons. Blank **Include** selects everything. **Exclude** wins. Excluding a directory prunes its subtree. With an include filter, directories serve as containers for matching files and empty directories are left alone.

| Goal | Field | Example |
| --- | --- | --- |
| Only text and Markdown files at any depth | Include | `**/*.txt; **/*.md` |
| Ignore temporary files | Exclude | `**/*.tmp; **/~$*` |
| Skip directories named cache | Exclude | `**/cache` |
| Ignore one root-relative subtree | Exclude | `exports/drafts` |

## Resolve a conflict

The entire plan is blocked when it contains a conflict. Copy any versions you want to keep to a safe location. Then make both sides agree, or rename one version to keep both. For a file/folder name collision, give one a distinct name. Compare again. A first-run conflict never silently picks a winner.

## Recovery

1. Stop watch or scheduled jobs for the pair and close programs using the file.
2. In the changed root, open `.superfilesync-history`. Each run directory holds the old relative paths. The number after `run-` is a Unix timestamp in seconds, followed by a unique suffix.
3. Copy the needed version back to its original relative path. If a file already exists there, save a separate copy first.
4. Compare again. For Mirror, make sure the authoritative left side also has the version you intend to keep.

Recovery directories are excluded from future comparisons. There is no automatic purge. Copy versions elsewhere before deleting old runs if you need to keep them. Space for both the copied file and any retained versions is required.

## Save and automate jobs

Use **Save job** to write a JSON file outside the synced folders. **Saved jobs** opens job files and lists up to 20 recent paths. See [the example job](../examples/documents.json). The desktop app also accepts a job path. Adding `--preview` compares it at launch without applying it.

```powershell
.\SuperFileSync.exe --preview "C:\Sync Jobs\documents.json"
.\sfs.exe compare "C:\Sync Jobs\documents.json"
.\sfs.exe sync "C:\Sync Jobs\documents.json" --yes
.\sfs.exe batch "C:\Sync Jobs\photos.json" "C:\Sync Jobs\documents.json" --yes
.\sfs.exe watch "C:\Sync Jobs\documents.json" --interval 60 --yes
```

CLI sync computes a fresh plan at launch. An earlier CLI compare does not freeze it. Batch processes jobs in order and stops at the first failure. Earlier completed jobs stay applied. Watch performs an initial sync, waits the specified number of seconds after each pass, and rescans. Errors and conflicts stop the watcher. Stop it with Ctrl+C, preferably between runs.

CLI exit codes are 0 for success, 1 for other errors and 2 for conflicts. Capture standard output and standard error if you need a log. CLI runs do not appear in desktop history.

For Windows Task Scheduler, create a task using your usual Windows account with the desired trigger. Set the program to the full path to `sfs.exe` and set arguments to `sync "C:\Sync Jobs\documents.json" --yes`. Select the option to avoid starting a second instance if a task is still running. Run the job once manually and inspect the result before enabling the schedule. No scheduled task or service is installed automatically.
