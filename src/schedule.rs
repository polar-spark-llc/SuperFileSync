//! Current-user Windows tasks. Registration is separate from execution.
use super::*;
use std::process::Command;
use std::time::SystemTime;
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Task {
    pub job: PathBuf,
    pub cadence: String,
    pub time: String,
    pub signed_out: bool,
    pub next: String,
    pub last: String,
    pub result: i64,
    pub enabled: bool,
    pub running: bool,
}
#[derive(Debug, Deserialize, Serialize)]
pub struct Outcome {
    pub timestamp: u64,
    pub code: i32,
    pub message: String,
}
pub fn valid_time(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 5
        && b[2] == b':'
        && [0, 1, 3, 4].iter().all(|&i| b[i].is_ascii_digit())
        && &s[..2] < "24"
        && &s[3..] < "60"
}
fn identity(p: &Path) -> Result<(PathBuf, String)> {
    let path = std::path::absolute(p).map_err(|e| err(p, e))?;
    let s = path.to_str().ok_or("Job path must be Unicode")?;
    if s.contains(['"', '\r', '\n']) {
        return Err("Invalid job path".into());
    }
    let key = blake3::hash(s.to_lowercase().as_bytes()).to_hex()[..32].to_owned();
    Ok((path, key))
}
fn scheduler(req: serde_json::Value) -> Result<Vec<Task>> {
    #[cfg(windows)]
    use std::os::windows::process::CommandExt;
    let binary = PathBuf::from(
        std::env::var_os("SystemRoot").ok_or("Windows Task Scheduler is unavailable")?,
    )
    .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let mut cmd = Command::new(binary);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    let out = cmd
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("windows-schedule.ps1"),
        ])
        .env("SFS_SCHEDULE_REQUEST", req.to_string())
        .output()
        .map_err(|e| format!("Could not contact Task Scheduler: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "Windows Task Scheduler: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("Could not read the task list: {e}"))
}
pub fn list() -> Result<Vec<Task>> {
    scheduler(serde_json::json!({"op":"list"}))
}
pub fn save(job: &Path, cadence: &str, time: &str, signed_out: bool) -> Result<Vec<Task>> {
    if !matches!(cadence, "Daily" | "Weekdays") || !valid_time(time) {
        return Err("Choose Daily or Weekdays and enter a local time from 00:00 to 23:59.".into());
    }
    let (job, id) = identity(job)?;
    let config: Job = read_json(&job)?;
    if !Path::new(&config.left).is_absolute() || !Path::new(&config.right).is_absolute() {
        return Err("Save a job with two absolute folder paths first.".into());
    }
    let exe = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .with_file_name("SuperFileSync.exe");
    if !exe.is_file() {
        return Err("Keep SuperFileSync.exe in the application directory.".into());
    }
    scheduler(
        serde_json::json!({"op":"save","id":id,"job":job,"cadence":cadence,"time":time,"exe":exe,"signed_out":signed_out}),
    )
}
pub fn remove(job: &Path) -> Result<Vec<Task>> {
    let (job, id) = identity(job)?;
    scheduler(serde_json::json!({"op":"remove","id":id,"job":job}))
}
fn result_path(store: &Path, job: &Path) -> Result<PathBuf> {
    Ok(store
        .join("scheduled-runs")
        .join(format!("{}.json", identity(job)?.1)))
}
pub fn last_outcome(store: &Path, job: &Path) -> Option<Outcome> {
    read_json(&result_path(store, job).ok()?).ok()
}
/// Fresh plan at each trigger. Conflicts return 2 and never apply a plan.
pub fn run_saved(store: &Path, job: &Path) -> i32 {
    let run = || -> Result<(i32, String)> {
        let config: Job = read_json(job)?;
        let plan = compare(&config, store)?;
        if plan.conflicts() > 0 {
            return Ok((
                2,
                format!(
                    "{} conflict(s). Review the job in Folder sync.",
                    plan.conflicts()
                ),
            ));
        }
        apply(&plan, |_, _, _| {})?;
        Ok((
            0,
            format!(
                "Completed {} actions. {} entries skipped.",
                plan.rows.len(),
                plan.skipped.len()
            ),
        ))
    };
    let (code, message) = run().unwrap_or_else(|e| (1, e));
    let record = Outcome {
        timestamp: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
        code,
        message,
    };
    if result_path(store, job)
        .and_then(|p| write_json(&p, &record))
        .is_err()
    {
        return 1;
    }
    code
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clock_input() {
        for s in ["00:00", "09:30", "23:59"] {
            assert!(valid_time(s))
        }
        for s in ["7:12", "24:00", "12:60", "-1:42", "zz:zz", "９:10", ""] {
            assert!(!valid_time(s))
        }
    }
    #[test]
    fn unattended_reports_missing_job() {
        let d = tempfile::tempdir().unwrap();
        let job = d.path().join("missing.json");
        assert_eq!(run_saved(d.path(), &job), 1);
        assert_eq!(last_outcome(d.path(), &job).unwrap().code, 1);
    }
}
