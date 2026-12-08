# Contributing

Start with the [architecture](docs/ARCHITECTURE.md) and the [user guide](docs/USER-GUIDE.md). Changes to sync behavior should come with a temporary-directory test that shows what happens to both folders and to any previous version.

## Build on Windows x64

Install [Rust using rustup](https://rustup.rs/) and the Microsoft C++ Build Tools with the Desktop development with C++ workload and a Windows SDK. Clone the repository and run these commands from its root. The toolchain file pins Rust 1.95.0. Cargo.lock pins dependency versions and checksums.

```powershell
cargo build --release --locked
.\target\release\SuperFileSync.exe
.\target\release\sfs.exe --help
```

Cargo downloads dependencies on the first build. For an offline rebuild, first run `cargo fetch --locked` on a connected machine and keep the matching toolchain and Cargo cache. Then add `--offline` to Cargo commands. GitHub Actions performs the checks below on Windows.

## Check a change

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --locked
```

The Windows suite creates a temporary NTFS junction pointing to a second disposable folder. Run in an environment that permits creating junctions. Tests cover previews, conflicts, deletes and edits across runs, protected paths, stale plans, and CLI behavior. Never use a personal folder as a destructive test fixture.

For a desktop smoke test, create two temporary folders containing a mix of identical, different, and one-sided files. Exercise all three modes, save and reopen the job, compare again after changing a filter, and cancel the confirmation. In Mirror, confirm the change and recover the original file from history. Inspect the layout at your usual Windows scale and verify that all action labels are visible.

## Package and publish

From PowerShell 7 on a Windows x64 MSVC host, run `./scripts/package.ps1`. The script builds the release profile and writes the ZIP and companion SHA-256 file to `dist`. It bundles both executables, documentation, example settings, project license, and notices collected from resolved Cargo dependencies. Staging folders in `dist` are disposable and ignored by Git.

Before publishing, compare the SHA-256 of each executable in the ZIP with the release output, inspect the package on Windows, and test a disposable job. Run CI, tag the tested source commit with the package version, and attach the ZIP and checksum to the corresponding GitHub release. Checksums establish file identity. The first release has no Authenticode signature or independent reproducible-build attestation.

For documentation screenshots, build the desktop binary with `--features doc-screenshot`, set `EFRAME_SCREENSHOT_TO` to a PNG path, and launch it with `--preview <job.json>` pointing at disposable sample data. The desktop process writes the comparison image and exits. Leave that feature and environment variable off for distribution.

## Pull requests

Describe the user-visible change, tests run, and any filesystem assumptions. Keep test data and private job files out of commits. New project contributions are licensed under the repository's [MIT license](LICENSE). Third-party code and assets retain their licenses.

## Visual assets and scheduler testing

Edit `assets/mark.svg` and run `python scripts/brand-icons.py` to regenerate the PNG and ICO from the supported rounded rectangle and polygon shapes. The artwork is MIT licensed. The MSVC build invokes the Windows SDK resource compiler for the desktop executable.

To exercise a real Windows task, build release binaries and run `./scripts/test-scheduler.ps1 -Bin ./target/release -Scratch ./target` in PowerShell 7. It creates a uniquely named disposable job, verifies create, update and an on-demand scheduled sync, and removes its registration in a finally block. Standard automated tests exercise the headless runner without registering Windows tasks.
