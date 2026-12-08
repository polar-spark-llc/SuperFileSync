# Security and privacy

SuperFileSync reads and writes with your Windows account permissions. It does not request administrator privileges, collect telemetry, check for updates, or contact a server during synchronization. Download updates from the project's GitHub Releases page.

Use it with trusted folders. File signatures and path checks reduce accidental damage. They do not isolate the process from hostile local software, remove race conditions in a live filesystem, or provide a consistent backup of locked databases. The recovery folder is on the same disk. Maintain an independent backup.

For a suspected security issue, use [GitHub's private reporting form](https://github.com/polar-spark-llc/SuperFileSync/security/advisories/new) when available. If it is unavailable, open a public issue asking for a private contact, without disclosing sensitive details. Never attach private data, unredacted job files, or paths containing personal information.

Scheduling is opt-in. Tasks run under the current user's Windows account at its ordinary privilege level. Signed-out mode uses Windows S4U. SuperFileSync never asks for or stores a Windows password. Keep the executable and saved job in directories that only trusted users can modify. Editing a scheduled job changes what will run next.
