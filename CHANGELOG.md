# Changelog

## 0.1.2

- Comparisons now skip symbolic links, junctions, and other special entries inside sync folders and report them in the preview and CLI. Their counterparts stay untouched in all three modes. Unrelated files can still synchronize.

## 0.1.1

- Centered text and placeholder text vertically in both folder path fields.
- Desktop scans now show the last reported path, elapsed time, entries found, and progress within large files. Once the work is known, the app estimates the time left in the current phase. Five seconds without a worker update displays a notice and hides the stale estimate.

## 0.1.0

First public Windows x64 preview. Includes the Rust synchronization engine and native desktop app, Update, Mirror and stateful Two-way modes, content and time/size comparison, filters, saved jobs, version recovery, CLI batch and polling, and documentation. See the [release limitations](docs/TROUBLESHOOTING.md#limits) before enabling unattended jobs.
