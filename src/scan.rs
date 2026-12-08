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
pub(super) struct ScanResult {
    pub trees: [Inventory; 2],
    pub skipped: Vec<SkippedEntry>,
}

fn protect_parents(protected: &mut BTreeSet<String>, rel: &str) {
    protected.extend(rel.match_indices('/').map(|(i, _)| rel[..i].to_owned()));
}

struct Child {
    side: usize,
    rel: String,
    meta: fs::Metadata,
}
const SIDES: [&str; 2] = ["Left", "Right"];

/// Inspect the immediate children of both directories before entering either
/// counterpart. An opaque child on one side masks the same subtree on both.
fn discover(roots: [&Path; 2], job: &Job, report: &mut Reporter<'_>) -> Result<ScanResult> {
    let include = pattern(&job.include)?;
    let exclude = pattern(&job.exclude)?;
    let mut result = ScanResult {
        trees: Default::default(),
        skipped: Vec::new(),
    };
    let mut todo = vec![[Some(String::new()), Some(String::new())]];
    let mut seen = 0;
    while let Some(pair) = todo.pop() {
        let mut groups: BTreeMap<String, Vec<Child>> = BTreeMap::new();
        for (side, prefix) in pair.into_iter().enumerate() {
            let Some(prefix) = prefix else { continue };
            let dir = roots[side].join(&prefix);
            report(ScanProgress::finding(SIDES[side], &prefix, seen));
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
                seen += 1;
                report(ScanProgress::finding(SIDES[side], &rel, seen));
                if exclude.is_match(&rel) || (prefix.is_empty() && name.eq_ignore_ascii_case(VAULT))
                {
                    protect_parents(&mut result.trees[side].1, &rel);
                    continue;
                }
                let path = item.path();
                let meta = fs::symlink_metadata(&path).map_err(|e| err(&path, e))?;
                groups
                    .entry(name.to_lowercase())
                    .or_default()
                    .push(Child { side, rel, meta });
            }
        }
        for children in groups.into_values() {
            let mut skip = false;
            for c in &children {
                if let Some(reason) = skip_reason(&c.meta) {
                    result.skipped.push(SkippedEntry {
                        side: SIDES[c.side],
                        path: c.rel.clone(),
                        reason,
                    });
                    skip = true;
                }
            }
            if skip {
                for c in children {
                    protect_parents(&mut result.trees[c.side].1, &c.rel)
                }
                continue;
            }
            let mut dirs: [Option<String>; 2] = [None, None];
            for Child { side, rel, meta } in children {
                let (tree, protected) = &mut result.trees[side];
                if meta.is_dir() {
                    if let Some(old) = dirs[side].replace(rel.clone()) {
                        return Err(format!(
                            "Case collision: {old} and {rel}. Align the names and compare again."
                        ));
                    }
                    if !include.is_empty() {
                        continue;
                    }
                } else if !include.is_empty() && !include.is_match(&rel) {
                    protect_parents(protected, &rel);
                    continue;
                }
                let path = roots[side].join(&rel);
                tree.insert(rel.clone(), metadata_entry(&meta, &path)?);
                for (i, _) in rel.match_indices('/') {
                    tree.entry(rel[..i].to_owned()).or_insert(Entry {
                        dir: true,
                        len: 0,
                        mtime: 0,
                        hash: None,
                    });
                }
            }
            if dirs.iter().any(Option::is_some) {
                todo.push(dirs)
            }
        }
    }
    result.skipped.sort_unstable();
    Ok(result)
}
pub(super) fn scan_pair(
    l: &Path,
    r: &Path,
    job: &Job,
    report: &mut Reporter<'_>,
) -> Result<ScanResult> {
    let mut result = discover([l, r], job, report)?;
    let inventories = &mut result.trees;
    if job.method == Method::TimeSize {
        return Ok(result);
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
    Ok(result)
}
