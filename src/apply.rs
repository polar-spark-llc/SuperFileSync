use super::*;
use std::fs::OpenOptions;
use std::time::SystemTime;
use tempfile::TempDir;

fn check(p: &Path, expected: Option<&Entry>, method: Method) -> Result<()> {
    safe_chain(p.parent().ok_or("Missing parent")?)?;
    match fs::symlink_metadata(p) {
        Err(e) if e.kind() == io::ErrorKind::NotFound && expected.is_none() => Ok(()),
        Ok(_) if Some(&entry(p, method)?) == expected => Ok(()),
        Err(e) => Err(err(p, e)),
        _ => Err(err(p, "changed since preview. Compare again")),
    }
}
fn ensure_dir(p: &Path) -> Result<()> {
    if p.exists() {
        if !plain(p)?.is_dir() {
            return Err(err(p, "expected recovery folder"));
        }
        safe_chain(p)
    } else {
        ensure_dir(p.parent().ok_or("Missing recovery root")?)?;
        fs::create_dir(p).map_err(|e| err(p, e))
    }
}
fn history_path(root: &Path, run: &mut Option<PathBuf>, rel: &str) -> Result<PathBuf> {
    let base = root.join(VAULT);
    ensure_dir(&base)?;
    if run.is_none() {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let dir: TempDir = tempfile::Builder::new()
            .prefix(&format!("run-{now}-"))
            .tempdir_in(&base)
            .map_err(|e| err(&base, e))?;
        *run = Some(dir.keep())
    }
    let dest = run.as_ref().unwrap().join(rel);
    ensure_dir(dest.parent().unwrap())?;
    Ok(dest)
}
fn archive(root: &Path, run: &mut Option<PathBuf>, rel: &str) -> Result<PathBuf> {
    let dest = history_path(root, run, rel)?;
    if dest.try_exists().map_err(|e| err(&dest, e))? {
        return Err(err(&dest, "history entry already exists"));
    }
    Ok(dest)
}
/// Revalidates a reviewed plan. Completed operations survive an error or power loss.
pub fn apply(plan: &Plan, notify: impl FnMut(usize, usize, &str)) -> Result<()> {
    apply_with_progress(plan, notify, |_| {})
}
pub fn apply_with_progress(
    plan: &Plan,
    mut notify: impl FnMut(usize, usize, &str),
    mut scan: impl FnMut(ScanProgress<'_>),
) -> Result<()> {
    if plan.conflicts() > 0 {
        return Err("Resolve conflicts in the folders, then compare again.".into());
    }
    // An OS lock is released on process exit, including a crash.
    let lock_path = plan.store.join("sync.lock");
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)
        .map_err(|e| err(&lock_path, e))?;
    fs2::FileExt::try_lock_exclusive(&lock)
        .map_err(|_| "Another synchronization is running.".to_string())?;
    if &compare_with_progress(&plan.job, &plan.store, &mut scan)? != plan {
        return Err("Folders or sync history changed since preview. Compare again.".into());
    }
    let mut rows: Vec<_> = plan.rows.iter().collect();
    rows.sort_by_key(|r| {
        let del = matches!(r.action, Action::ArchiveLeft | Action::ArchiveRight);
        let depth = r.path.matches('/').count();
        (del, if del { usize::MAX - depth } else { depth })
    });
    let (mut left_history, mut right_history) = (None, None);
    let mut expected = plan.before.clone();
    for (i, r) in rows.iter().enumerate() {
        notify(i, rows.len(), &r.path);
        let to_left = matches!(r.action, Action::ToLeft | Action::ArchiveLeft);
        let (src, dst, src_tree, dst_tree, hist, final_tree) = if to_left {
            (
                &plan.right,
                &plan.left,
                &plan.before.right,
                &plan.before.left,
                &mut left_history,
                &mut expected.left,
            )
        } else {
            (
                &plan.left,
                &plan.right,
                &plan.before.left,
                &plan.before.right,
                &mut right_history,
                &mut expected.right,
            )
        };
        let path = dst.join(&r.path);
        let source = src.join(&r.path);
        let method = plan.job.method;
        let prior = dst_tree.get(&r.path);
        let existing_container =
            prior.is_none() && r.dir && !plan.job.include.trim().is_empty() && path.is_dir();
        if existing_container {
            safe_chain(&path)?
        } else {
            check(&path, prior, method)?
        }
        if matches!(r.action, Action::ArchiveLeft | Action::ArchiveRight) {
            // A deletion is valid only while its counterpart is still absent.
            for a in source.ancestors() {
                match fs::symlink_metadata(a) {
                    Ok(_) if a == source => return Err(err(&source, "reappeared since preview")),
                    Ok(_) => {
                        safe_chain(a)?;
                        break;
                    }
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                    Err(e) => return Err(err(a, e)),
                }
            }
            if r.dir {
                ensure_dir(&history_path(dst, hist, &r.path)?)?;
                fs::remove_dir(&path).map_err(|e| err(&path, e))?
            } else {
                let backup = archive(dst, hist, &r.path)?;
                fs::rename(&path, &backup).map_err(|e| err(&path, e))?
            }
            final_tree.remove(&r.path);
        } else {
            let current = src_tree.get(&r.path).ok_or("Missing source entry")?;
            check(&source, Some(current), method)?;
            if current.dir {
                if !existing_container {
                    fs::create_dir(&path).map_err(|e| err(&path, e))?
                }
            } else {
                let parent = path.parent().unwrap();
                let mut t = NamedTempFile::new_in(parent).map_err(|e| err(parent, e))?;
                let mut f = File::open(&source).map_err(|e| err(&source, e))?;
                let modified = f
                    .metadata()
                    .and_then(|m| m.modified())
                    .map_err(|e| err(&source, e))?;
                let n = io::copy(&mut f, &mut t).map_err(|e| err(&path, e))?;
                t.as_file()
                    .set_modified(modified)
                    .and_then(|_| t.as_file().sync_all())
                    .map_err(|e| err(&path, e))?;
                if n != current.len || !same(Some(&entry(t.path(), method)?), Some(current)) {
                    return Err(err(
                        &source,
                        "copy verification failed. Original destination retained",
                    ));
                }
                check(&source, Some(current), method)?;
                check(&path, prior, method)?;
                let back = if prior.is_some() {
                    let b = archive(dst, hist, &r.path)?;
                    fs::rename(&path, &b).map_err(|e| err(&path, e))?;
                    Some(b)
                } else {
                    None
                };
                if let Err(e) = t.persist_noclobber(&path) {
                    return Err(match back {
                        Some(p) => format!(
                            "{}: {e}. Previous version at {}",
                            path.display(),
                            p.display()
                        ),
                        None => err(&path, e),
                    });
                }
            }
            final_tree.insert(r.path.clone(), current.clone());
        }
    }
    if plan.is_two_way() {
        let scanned = scan_pair(&plan.left, &plan.right, &plan.job, &mut scan)?;
        if scanned.skipped != plan.skipped {
            return Err(
                "Skipped paths changed during sync. History was not advanced. Compare again."
                    .into(),
            );
        }
        let [(left, _), (right, _)] = scanned.trees;
        if !plan.job.include.trim().is_empty() {
            for tree in [&mut expected.left, &mut expected.right] {
                let ancestors: BTreeSet<_> = tree
                    .iter()
                    .filter(|(_, e)| !e.dir)
                    .flat_map(|(k, _)| k.match_indices('/').map(move |(i, _)| k[..i].to_owned()))
                    .collect();
                tree.retain(|k, v| !v.dir || ancestors.contains(k));
            }
        }
        let valid = |x: &Tree, y: &Tree| {
            x.len() == y.len() && x.iter().all(|(k, v)| same(Some(v), y.get(k)))
        };
        if !valid(&left, &expected.left) || !valid(&right, &expected.right) {
            return Err(
                "Folders changed during sync. History was not advanced. Compare again.".into(),
            );
        }
        write_json(&plan.state, &Pair { left, right })?;
    }
    notify(rows.len(), rows.len(), "Complete");
    Ok(())
}
