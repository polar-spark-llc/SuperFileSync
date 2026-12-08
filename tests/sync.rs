use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};
use superfilesync::*;
struct Fixture {
    _tmp: tempfile::TempDir,
    l: PathBuf,
    r: PathBuf,
    s: PathBuf,
    j: Job,
}
impl Fixture {
    fn new(mode: Mode) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let l = tmp.path().join("left");
        let r = tmp.path().join("right");
        let s = tmp.path().join("state");
        fs::create_dir(&l).unwrap();
        fs::create_dir(&r).unwrap();
        let j = Job {
            left: l.display().to_string(),
            right: r.display().to_string(),
            mode,
            ..Default::default()
        };
        Self {
            _tmp: tmp,
            l,
            r,
            s,
            j,
        }
    }
    fn plan(&self) -> Plan {
        compare(&self.j, &self.s).unwrap()
    }
    fn sync(&self) {
        apply(&self.plan(), |_, _, _| {}).unwrap()
    }
}
fn put(p: &Path, s: &str, t: u64) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, s).unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(p)
        .unwrap()
        .set_modified(UNIX_EPOCH + Duration::from_secs(1_700_000_000 + t))
        .unwrap();
}
fn get(p: &Path) -> String {
    fs::read_to_string(p).unwrap()
}
fn backup(root: &Path, rel: &str) -> PathBuf {
    fs::read_dir(root.join(VAULT))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path()
        .join(rel)
}
#[test]
fn update_is_preview_first_and_repeatable() {
    let f = Fixture::new(Mode::Update);
    put(&f.l.join("nested/new.txt"), "new", 3);
    put(&f.r.join("right.txt"), "right", 4);
    fs::create_dir(f.l.join("empty")).unwrap();
    assert_eq!(f.plan().rows.len(), 3);
    assert!(!f.r.join("nested").exists());
    f.sync();
    assert_eq!(get(&f.r.join("nested/new.txt")), "new");
    assert!(f.r.join("right.txt").exists());
    assert!(f.r.join("empty").is_dir());
    assert!(f.plan().rows.is_empty());
}
#[test]
fn update_keeps_newer_right_and_archives_overwrite() {
    let f = Fixture::new(Mode::Update);
    put(&f.l.join("a"), "old", 1);
    put(&f.r.join("a"), "newer", 2);
    assert!(f.plan().rows.is_empty());
    put(&f.l.join("a"), "latest", 3);
    f.sync();
    assert_eq!(get(&backup(&f.r, "a")), "newer");
    assert_eq!(get(&f.r.join("a")), "latest");
}
#[test]
fn mirror_archives_tree_and_replaced_file() {
    let f = Fixture::new(Mode::Mirror);
    put(&f.l.join("a"), "source", 1);
    put(&f.r.join("a"), "old", 2);
    put(&f.r.join("x/y/z"), "remove", 1);
    f.sync();
    assert!(!f.r.join("x").exists());
    assert_eq!(get(&backup(&f.r, "x/y/z")), "remove");
    assert_eq!(get(&backup(&f.r, "a")), "old");
    assert!(f.plan().rows.is_empty())
}
#[test]
fn exclusions_protect_parent_from_mirror() {
    let mut f = Fixture::new(Mode::Mirror);
    f.j.exclude = "**/*.tmp".into();
    put(&f.r.join("x/safe.tmp"), "stay", 1);
    put(&f.r.join("x/other"), "archive", 1);
    f.sync();
    assert!(f.r.join("x/safe.tmp").exists());
    assert!(!f.r.join("x/other").exists());
}
#[test]
fn two_way_remembers_deletions_and_right_edits() {
    let f = Fixture::new(Mode::TwoWay);
    put(&f.l.join("a"), "one", 1);
    put(&f.r.join("b"), "two", 1);
    f.sync();
    fs::remove_file(f.l.join("b")).unwrap();
    put(&f.r.join("a"), "three", 3);
    f.sync();
    assert!(!f.r.join("b").exists());
    assert_eq!(get(&backup(&f.r, "b")), "two");
    assert_eq!(get(&f.l.join("a")), "three");
    assert!(f.plan().rows.is_empty());
}
#[test]
fn simultaneous_edits_block_all_writes() {
    let f = Fixture::new(Mode::TwoWay);
    put(&f.l.join("a"), "one", 1);
    f.sync();
    put(&f.l.join("a"), "left", 2);
    put(&f.r.join("a"), "right", 2);
    put(&f.l.join("b"), "other", 2);
    let p = f.plan();
    assert_eq!(p.conflicts(), 1);
    assert!(apply(&p, |_, _, _| {}).is_err());
    assert!(!f.r.join("b").exists());
}
#[test]
fn folder_delete_versus_new_child_is_conflict() {
    let f = Fixture::new(Mode::TwoWay);
    fs::create_dir(f.l.join("d")).unwrap();
    f.sync();
    fs::remove_dir(f.l.join("d")).unwrap();
    put(&f.r.join("d/new"), "y", 2);
    assert!(f.plan().conflicts() > 0);
}
#[test]
fn stale_destination_stops_before_copy() {
    let f = Fixture::new(Mode::Mirror);
    put(&f.l.join("a"), "abc", 1);
    let p = f.plan();
    put(&f.r.join("a"), "surprise", 1);
    assert!(apply(&p, |_, _, _| {}).is_err());
    assert_eq!(get(&f.r.join("a")), "surprise");
}
#[test]
fn changing_later_file_during_run_preserves_it() {
    let f = Fixture::new(Mode::Mirror);
    put(&f.l.join("a"), "a", 1);
    put(&f.l.join("b"), "b", 1);
    let p = f.plan();
    assert!(
        apply(&p, |i, _, _| if i == 1 {
            put(&f.r.join("b"), "keep", 2)
        })
        .is_err()
    );
    assert_eq!(get(&f.r.join("b")), "keep");
}
#[test]
fn identical_timestamp_and_size_can_hide_different_bytes() {
    let mut f = Fixture::new(Mode::Update);
    put(&f.l.join("a"), "abc", 1);
    put(&f.r.join("a"), "xyz", 1);
    assert_eq!(f.plan().conflicts(), 1);
    f.j.method = Method::TimeSize;
    assert!(f.plan().rows.is_empty());
}
#[test]
fn file_folder_conflict() {
    let f = Fixture::new(Mode::Mirror);
    put(&f.l.join("a"), "file", 1);
    fs::create_dir(f.r.join("a")).unwrap();
    assert_eq!(f.plan().conflicts(), 1);
}
#[test]
fn overlapping_and_missing_roots_are_rejected() {
    let mut f = Fixture::new(Mode::Mirror);
    f.j.right = f.j.left.clone();
    assert!(compare(&f.j, &f.s).is_err());
    let child = f.l.join("child");
    fs::create_dir(&child).unwrap();
    f.j.right = child.display().to_string();
    assert!(compare(&f.j, &f.s).is_err());
    f.j.right = f.l.join("missing").display().to_string();
    assert!(compare(&f.j, &f.s).is_err());
}
#[test]
fn incompatible_case_is_rejected() {
    let f = Fixture::new(Mode::Mirror);
    put(&f.l.join("Alpha"), "1", 1);
    put(&f.r.join("alpha"), "1", 1);
    assert!(compare(&f.j, &f.s).is_err());
}
#[test]
fn filtered_files_in_existing_folders() {
    let mut f = Fixture::new(Mode::TwoWay);
    f.j.include = "**/*.txt".into();
    put(&f.l.join("dir/a.txt"), "a", 1);
    put(&f.r.join("dir/keep.bin"), "keep", 1);
    f.sync();
    fs::remove_file(f.l.join("dir/a.txt")).unwrap();
    f.sync();
    assert!(f.r.join("dir/keep.bin").exists());
    assert!(!f.r.join("dir/a.txt").exists());
}
#[test]
fn first_two_way_run_with_different_files_conflicts() {
    let f = Fixture::new(Mode::TwoWay);
    put(&f.l.join("a"), "1", 1);
    put(&f.r.join("a"), "2", 2);
    assert_eq!(f.plan().conflicts(), 1);
}
#[test]
fn zero_action_sync_establishes_baseline() {
    let f = Fixture::new(Mode::TwoWay);
    put(&f.l.join("a"), "1", 1);
    put(&f.r.join("a"), "1", 1);
    assert!(f.plan().rows.is_empty());
    f.sync();
    fs::remove_file(f.l.join("a")).unwrap();
    assert_eq!(f.plan().rows[0].action, Action::ArchiveRight);
}
#[test]
fn malformed_filter_is_rejected() {
    let mut f = Fixture::new(Mode::Mirror);
    f.j.exclude = "[".into();
    assert!(compare(&f.j, &f.s).is_err());
}
#[cfg(windows)]
fn junction(path: &Path, target: &Path) {
    let st = std::process::Command::new("cmd.exe")
        .args(["/d", "/c", "mklink", "/j"])
        .arg(path)
        .arg(target)
        .status()
        .unwrap();
    assert!(st.success());
}
#[cfg(windows)]
#[test]
fn junction_masks_both_sides_and_unrelated_files_still_sync() {
    for mode in [Mode::Update, Mode::Mirror, Mode::TwoWay] {
        for on_left in [true, false] {
            let f = Fixture::new(mode);
            let (linked, other) = if on_left { (&f.l, &f.r) } else { (&f.r, &f.l) };
            let external = f._tmp.path().join("external");
            put(&external.join("private"), "untouched", 1);
            junction(&linked.join("registry"), &external);
            put(&other.join("REGISTRY/keep"), "local", 1);
            put(&f.l.join("registry-notes"), "sibling", 1);
            let mut reads = vec![];
            let plan = compare_with_progress(&f.j, &f.s, |p| {
                if p.phase == ScanPhase::Reading {
                    reads.push(p.path.to_string())
                }
            })
            .unwrap();
            assert_eq!(plan.skipped.len(), 1);
            assert_eq!(plan.skipped[0].path, "registry");
            assert_eq!(plan.skipped[0].side, if on_left { "Left" } else { "Right" });
            assert!(reads.iter().all(|s| s == "registry-notes"));
            assert_eq!(plan.rows.len(), 1);
            assert_eq!(plan.rows[0].path, "registry-notes");
            apply(&plan, |_, _, _| {}).unwrap();
            assert_eq!(get(&other.join("registry/keep")), "local");
            assert_eq!(get(&external.join("private")), "untouched");
            assert_eq!(get(&f.r.join("registry-notes")), "sibling");
            assert!(f.plan().rows.is_empty());
            fs::remove_dir(linked.join("registry")).unwrap();
        }
    }
}
#[cfg(windows)]
#[test]
fn linked_root_and_changed_preview_are_still_rejected() {
    let mut f = Fixture::new(Mode::Mirror);
    put(&f.l.join("ordinary"), "safe", 1);
    let p = f.plan();
    let link = f.r.join("new-link");
    junction(&link, &f.l);
    assert!(apply(&p, |_, _, _| {}).is_err());
    assert!(!f.r.join("ordinary").exists());
    f.j.right = link.display().to_string();
    assert!(compare(&f.j, &f.s).is_err());
    fs::remove_dir(link).unwrap();
}
#[cfg(windows)]
#[test]
fn protected_parent_survives_after_other_side_deletes_parent() {
    let f = Fixture::new(Mode::TwoWay);
    put(&f.l.join("parent/ordinary"), "1", 1);
    f.sync();
    let link = f.r.join("parent").join("registry");
    junction(&link, &f.l);
    fs::remove_file(f.l.join("parent/ordinary")).unwrap();
    fs::remove_dir(f.l.join("parent")).unwrap();
    f.sync();
    assert!(f.r.join("parent").exists());
    assert!(!f.r.join("parent/ordinary").exists());
    assert!(f.plan().rows.is_empty());
    fs::remove_dir(link).unwrap();
}
#[cfg(windows)]
#[test]
fn removed_link_does_not_propagate_deletion_of_its_counterpart() {
    let f = Fixture::new(Mode::TwoWay);
    put(&f.l.join("registry/data"), "keep", 1);
    f.sync();
    fs::remove_file(f.l.join("registry/data")).unwrap();
    fs::remove_dir(f.l.join("registry")).unwrap();
    junction(&f.l.join("registry"), &f.r);
    f.sync();
    fs::remove_dir(f.l.join("registry")).unwrap();
    f.sync();
    assert_eq!(get(&f.l.join("registry/data")), "keep");
    assert_eq!(get(&f.r.join("registry/data")), "keep");
}

#[test]
fn scan_progress_includes_both_roots_filters_and_partial_files() {
    let mut f = Fixture::new(Mode::Mirror);
    f.j.exclude = "**/*.tmp".into();
    let data = vec![0x5a; 1024 * 1024 + 13];
    fs::write(f.l.join("big"), &data).unwrap();
    put(&f.r.join("little"), "abc", 2);
    put(&f.r.join("skip.tmp"), "skip", 1);
    let total = data.len() as u64 + 3;
    let mut mid = false;
    let mut final_read = false;
    let mut visited = 0;
    let mut previous = 0;
    let mut matched = false;
    let p = compare_with_progress(&f.j, &f.s, |s| match s.phase {
        ScanPhase::Finding => {
            assert!(s.total.is_none());
            visited = visited.max(s.done);
        }
        ScanPhase::Reading => {
            assert_eq!(s.total, Some(total));
            assert_eq!(s.files_total, 2);
            assert!(s.done >= previous);
            previous = s.done;
            if s.path == "big" && s.done > 0 && s.done < data.len() as u64 {
                assert_eq!(s.side, "Left");
                assert_eq!(s.files_done, 0);
                mid = true
            }
            if s.done == total && s.files_done == 2 {
                final_read = true
            }
        }
        ScanPhase::Matching => {
            if s.total == Some(2) && s.done == 2 {
                matched = true
            }
        }
    })
    .unwrap();
    assert_eq!(visited, 3);
    assert!(mid && final_read && matched);
    assert_eq!(p, f.plan());
}
#[test]
fn time_size_scan_never_reports_content_reads() {
    let mut f = Fixture::new(Mode::TwoWay);
    f.j.method = Method::TimeSize;
    put(&f.r.join("zero"), "", 1);
    let mut right_seen = false;
    compare_with_progress(&f.j, &f.s, |p| {
        assert_ne!(p.phase, ScanPhase::Reading);
        if p.side == "Right" && p.path == "zero" {
            right_seen = true
        }
    })
    .unwrap();
    assert!(right_seen);
}
#[test]
fn file_changed_between_discovery_and_hash_aborts_preview() {
    let f = Fixture::new(Mode::Mirror);
    put(&f.l.join("a"), "original", 1);
    let mut changed = false;
    let result = compare_with_progress(&f.j, &f.s, |p| {
        if !changed && p.phase == ScanPhase::Reading {
            changed = true;
            put(&f.l.join("a"), "changed after discovery", 2)
        }
    });
    assert!(result.unwrap_err().contains("changed since discovery"));
    assert!(!f.r.join("a").exists());
}
#[test]
fn recheck_and_final_two_way_scan_both_report_reads() {
    let f = Fixture::new(Mode::TwoWay);
    put(&f.l.join("a"), "original", 1);
    let p = f.plan();
    let mut read_sides = Vec::new();
    apply_with_progress(
        &p,
        |_, _, _| {},
        |s| {
            if s.phase == ScanPhase::Reading && s.done > 0 && s.files_done == s.files_total {
                read_sides.push(s.side)
            }
        },
    )
    .unwrap();
    assert_eq!(read_sides, ["Left", "Right"]);
}
