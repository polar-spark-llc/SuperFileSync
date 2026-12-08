use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
use superfilesync::{Job, write_json};
fn cli(data: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sfs"))
        .args(args)
        .env("LOCALAPPDATA", data)
        .output()
        .unwrap()
}
#[test]
fn cli_review_and_batch() {
    let d = tempfile::tempdir().unwrap();
    let (l, r) = (d.path().join("l"), d.path().join("r"));
    fs::create_dir(&l).unwrap();
    fs::create_dir(&r).unwrap();
    fs::write(l.join("notes"), "ok").unwrap();
    let p = d.path().join("job.json");
    write_json(
        &p,
        &Job {
            left: l.display().to_string(),
            right: r.display().to_string(),
            ..Default::default()
        },
    )
    .unwrap();
    let local = d.path().join("data");
    let p = p.to_str().unwrap();
    assert!(cli(&local, &["compare", p]).status.success());
    assert!(!r.join("notes").exists());
    assert_eq!(cli(&local, &["sync", p]).status.code(), Some(1));
    assert!(!r.join("notes").exists());
    assert!(cli(&local, &["batch", p, p, "--yes"]).status.success());
    assert_eq!(fs::read(r.join("notes")).unwrap(), b"ok");
    assert_eq!(
        cli(&local, &["watch", p, "--interval", "0", "--yes"])
            .status
            .code(),
        Some(1)
    );
}
#[test]
fn conflicting_two_way_returns_two() {
    let d = tempfile::tempdir().unwrap();
    let (l, r) = (d.path().join("l"), d.path().join("r"));
    for (dir, file) in [(&l, "a"), (&r, "b")] {
        fs::create_dir(dir).unwrap();
        fs::write(dir.join("same"), file).unwrap()
    }
    let p = d.path().join("job.json");
    write_json(
        &p,
        &Job {
            left: l.display().to_string(),
            right: r.display().to_string(),
            mode: superfilesync::Mode::TwoWay,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        cli(
            &d.path().join("data"),
            &["sync", p.to_str().unwrap(), "--yes"]
        )
        .status
        .code(),
        Some(2)
    );
}
