use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
use superfilesync::{Job, Mode, schedule, write_json};

fn run(job: &Path, local: &Path, confirm: bool) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_SuperFileSync"));
    cmd.env("LOCALAPPDATA", local).arg("--scheduled").arg(job);
    if confirm {
        cmd.arg("--yes");
    }
    cmd.output().unwrap()
}
#[test]
fn headless_sync_requires_authorization_and_reports_conflicts() {
    let tmp = tempfile::tempdir().unwrap();
    let local = tmp.path().join("profile");
    let l = tmp.path().join("working");
    let r = tmp.path().join("copy");
    fs::create_dir(&l).unwrap();
    fs::create_dir(&r).unwrap();
    let path = tmp.path().join("my job.json");
    let j = Job {
        left: l.display().to_string(),
        right: r.display().to_string(),
        mode: Mode::TwoWay,
        ..Default::default()
    };
    write_json(&path, &j).unwrap();
    fs::write(l.join("a"), "start").unwrap();
    assert_eq!(run(&path, &local, false).status.code(), Some(1));
    assert!(!r.join("a").exists());
    assert!(run(&path, &local, true).status.success());
    assert_eq!(fs::read_to_string(r.join("a")).unwrap(), "start");
    fs::write(l.join("a"), "modified left").unwrap();
    fs::write(r.join("a"), "modified right").unwrap();
    fs::write(l.join("b"), "blocked").unwrap();
    assert_eq!(run(&path, &local, true).status.code(), Some(2));
    assert!(!r.join("b").exists());
    let outcome = schedule::last_outcome(&local.join("Polar Spark/SuperFileSync"), &path).unwrap();
    assert_eq!(outcome.code, 2);
    assert!(outcome.message.contains("conflict"));
}
#[test]
fn cli_invalid_schedule_does_not_contact_windows() {
    let out = Command::new(env!("CARGO_BIN_EXE_sfs"))
        .args(["schedule", "set", "missing.json", "daily", "25:30", "--yes"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("23:59"));
}
