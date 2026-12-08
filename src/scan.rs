//! Progress observations correspond to actual traversal, file reads and planning work.
use super::*;
use std::io::Read;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScanPhase {
    Finding,
    Reading,
    Matching,
}
#[derive(Clone, Copy, Debug)]
pub struct ScanProgress<'a> {
    pub phase: ScanPhase,
    pub side: &'static str,
    pub path: &'a str,
    /// Entries visited, bytes read, or paths compared, depending on phase.
    pub done: u64,
    pub total: Option<u64>,
    pub files_done: u64,
    pub files_total: u64,
}
impl<'a> ScanProgress<'a> {
    pub(super) fn finding(side: &'static str, path: &'a str, done: u64) -> Self {
        Self {
            phase: ScanPhase::Finding,
            side,
            path,
            done,
            total: None,
            files_done: 0,
            files_total: 0,
        }
    }
    pub(super) fn matching(path: &'a str, done: u64, total: Option<u64>) -> Self {
        Self {
            phase: ScanPhase::Matching,
            side: "",
            path,
            done,
            total,
            files_done: 0,
            files_total: 0,
        }
    }
}
type Reporter<'a> = dyn FnMut(ScanProgress<'_>) + 'a;
type Inventory = (Tree, BTreeSet<String>);
fn discover(
    root: &Path,
    job: &Job,
    side: &'static str,
    seen: &mut u64,
    report: &mut Reporter<'_>,
) -> Result<(Tree, BTreeSet<String>)> {
    let include = pattern(&job.include)?;
    let excl = pattern(&job.exclude)?;
    let mut tree = Tree::new();
    let mut protected = BTreeSet::new();
    let mut todo = vec![(root.to_owned(), String::new())];
    while let Some((dir, prefix)) = todo.pop() {
        report(ScanProgress::finding(side, &prefix, *seen));
        safe_chain(&dir)?;
        for item in fs::read_dir(&dir).map_err(|e| err(&dir, e))? {
            let item = item.map_err(|e| err(&dir, e))?;
            let name = item
                .file_name()
                .into_string()
                .map_err(|_| err(&dir, "non-Unicode name cannot be represented"))?;
            let rel = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            *seen += 1;
            report(ScanProgress::finding(side, &rel, *seen));
            let omitted =
                excl.is_match(&rel) || (prefix.is_empty() && name.eq_ignore_ascii_case(VAULT));
            let protect = |s: &mut BTreeSet<String>| {
                for (i, _) in rel.match_indices('/') {
                    s.insert(rel[..i].to_string());
                }
            };
            if omitted {
                protect(&mut protected);
                continue;
            }
            let path = item.path();
            let m = plain(&path)?;
            if m.is_dir() {
                todo.push((path.clone(), rel.clone()));
                if !include.is_empty() {
                    continue;
                }
            } else if !include.is_empty() && !include.is_match(&rel) {
                protect(&mut protected);
                continue;
            }
            tree.insert(rel.clone(), metadata_entry(&m, &path)?);
            for (i, _) in rel.match_indices('/') {
                tree.entry(rel[..i].to_string()).or_insert(Entry {
                    dir: true,
                    len: 0,
                    mtime: 0,
                    hash: None,
                });
            }
        }
    }
    Ok((tree, protected))
}

pub(super) fn scan_pair(
    l: &Path,
    r: &Path,
    job: &Job,
    report: &mut Reporter<'_>,
) -> Result<[Inventory; 2]> {
    let mut seen = 0;
    let mut inventories = [
        discover(l, job, "Left", &mut seen, report)?,
        discover(r, job, "Right", &mut seen, report)?,
    ];
    if job.method == Method::TimeSize {
        return Ok(inventories);
    }
    let (files_total, total) = inventories
        .iter()
        .flat_map(|(t, _)| t.values())
        .filter(|e| !e.dir)
        .fold((0u64, 0u64), |(count, bytes), e| {
            (count + 1, bytes.saturating_add(e.len))
        });
    let (mut done, mut files_done) = (0u64, 0u64);
    let mut buffer = vec![0; 256 * 1024];
    for ((tree, _), (root, side)) in inventories.iter_mut().zip([(l, "Left"), (r, "Right")]) {
        for (path, e) in tree.iter_mut().filter(|(_, e)| !e.dir) {
            let mut tell = |done, files_done| {
                report(ScanProgress {
                    phase: ScanPhase::Reading,
                    side,
                    path,
                    done,
                    total: Some(total),
                    files_done,
                    files_total,
                })
            };
            tell(done, files_done);
            let p = root.join(path);
            safe_chain(p.parent().unwrap())?;
            if metadata_entry(&plain(&p)?, &p)? != *e {
                return Err(err(&p, "file changed since discovery"));
            }
            let mut f = File::open(&p).map_err(|x| err(&p, x))?;
            let mut h = blake3::Hasher::new();
            let mut read = 0u64;
            loop {
                let n = match f.read(&mut buffer) {
                    Err(x) if x.kind() == io::ErrorKind::Interrupted => continue,
                    other => other.map_err(|x| err(&p, x))?,
                };
                if n == 0 {
                    break;
                }
                read += n as u64;
                if read > e.len {
                    return Err(err(&p, "file grew during comparison"));
                }
                h.update(&buffer[..n]);
                done = done.saturating_add(n as u64);
                tell(done, files_done);
            }
            if read != e.len || metadata_entry(&plain(&p)?, &p)? != *e {
                return Err(err(&p, "file changed during comparison"));
            }
            e.hash = Some(h.finalize().to_hex().to_string());
            files_done += 1;
            tell(done, files_done);
        }
    }
    Ok(inventories)
}
