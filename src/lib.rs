use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};
use tempfile::NamedTempFile;

pub type Result<T> = std::result::Result<T, String>;
pub const VAULT: &str = ".superfilesync-history";
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, Default)]
pub enum Mode {
    #[default]
    Update,
    Mirror,
    TwoWay,
}
impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Update => "Update",
            Self::Mirror => "Mirror",
            Self::TwoWay => "Two-way",
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, Default)]
pub enum Method {
    #[default]
    Content,
    TimeSize,
}
#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Job {
    pub left: String,
    pub right: String,
    pub mode: Mode,
    pub method: Method,
    pub include: String,
    pub exclude: String,
}
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
struct Entry {
    dir: bool,
    len: u64,
    mtime: i128,
    hash: Option<String>,
}
type Tree = BTreeMap<String, Entry>;
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
struct Pair {
    left: Tree,
    right: Tree,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    ToRight,
    ToLeft,
    ArchiveRight,
    ArchiveLeft,
    Conflict,
}
impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::ToRight => "Copy to right",
            Self::ToLeft => "Copy to left",
            Self::ArchiveLeft => "Archive left",
            Self::ArchiveRight => "Archive right",
            Self::Conflict => "Conflict",
        }
    }
}
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Row {
    pub path: String,
    pub action: Action,
    pub reason: &'static str,
    pub bytes: u64,
    pub dir: bool,
}
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Plan {
    job: Job,
    left: PathBuf,
    right: PathBuf,
    store: PathBuf,
    state: PathBuf,
    before: Pair,
    baseline: Pair,
    pub rows: Vec<Row>,
    pub equal: usize,
}
impl Plan {
    pub fn conflicts(&self) -> usize {
        self.rows
            .iter()
            .filter(|r| r.action == Action::Conflict)
            .count()
    }
    pub fn bytes(&self) -> u64 {
        self.rows.iter().map(|r| r.bytes).sum()
    }
    pub fn needs_baseline(&self) -> bool {
        self.is_two_way() && self.before != self.baseline
    }
    pub fn is_two_way(&self) -> bool {
        self.job.mode == Mode::TwoWay
    }
}
fn err(p: &Path, e: impl std::fmt::Display) -> String {
    format!("{}: {e}", p.display())
}
pub fn app_dir() -> Result<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(|p| PathBuf::from(p).join("Polar Spark").join("SuperFileSync"))
        .ok_or("LOCALAPPDATA is unavailable".into())
}
pub fn read_json<T: serde::de::DeserializeOwned>(p: &Path) -> Result<T> {
    serde_json::from_reader(File::open(p).map_err(|e| err(p, e))?).map_err(|e| err(p, e))
}
pub fn write_json<T: Serialize>(p: &Path, v: &T) -> Result<()> {
    let parent = p.parent().ok_or("Missing parent directory")?;
    fs::create_dir_all(parent).map_err(|e| err(parent, e))?;
    let mut t = NamedTempFile::new_in(parent).map_err(|e| err(parent, e))?;
    serde_json::to_writer_pretty(&mut t, v).map_err(|e| err(p, e))?;
    t.flush()
        .and_then(|_| t.as_file().sync_all())
        .map_err(|e| err(p, e))?;
    t.persist(p).map_err(|e| err(p, e))?;
    Ok(())
}
fn linked(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        m.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        m.file_type().is_symlink()
    }
}
fn plain(p: &Path) -> Result<fs::Metadata> {
    let m = fs::symlink_metadata(p).map_err(|e| err(p, e))?;
    if linked(&m) || !(m.is_file() || m.is_dir()) {
        return Err(err(
            p,
            "links, reparse points and special entries are unsupported",
        ));
    }
    Ok(m)
}
fn safe_chain(p: &Path) -> Result<()> {
    for a in p.ancestors().filter(|a| !a.as_os_str().is_empty()) {
        if !a.has_root() {
            continue;
        }
        plain(a)?;
    }
    Ok(())
}
fn root(s: &str) -> Result<PathBuf> {
    if s.trim().is_empty() {
        return Err("Choose both folders first.".into());
    }
    if !Path::new(s).is_absolute() {
        return Err("Enter an absolute folder path.".into());
    }
    let p = std::path::absolute(s).map_err(|e| e.to_string())?;
    safe_chain(&p)?;
    let p = fs::canonicalize(&p).map_err(|e| err(&p, e))?;
    if p.components().any(|c| {
        c.as_os_str()
            .to_str()
            .is_some_and(|s| s.eq_ignore_ascii_case(VAULT))
    }) {
        return Err(err(&p, "recovery folders cannot be sync roots"));
    }
    if !p.is_dir() {
        return Err(err(&p, "expected a folder"));
    }
    Ok(p)
}
fn pattern(s: &str) -> Result<GlobSet> {
    let mut b = GlobSetBuilder::new();
    for g in s.split(';').map(str::trim).filter(|g| !g.is_empty()) {
        b.add(
            GlobBuilder::new(g)
                .case_insensitive(true)
                .literal_separator(true)
                .build()
                .map_err(|e| e.to_string())?,
        );
    }
    b.build().map_err(|e| e.to_string())
}
fn stamp(m: &fs::Metadata, p: &Path) -> Result<i128> {
    let t = m.modified().map_err(|e| err(p, e))?;
    Ok(match t.duration_since(UNIX_EPOCH) {
        Ok(v) => v.as_nanos() as i128,
        Err(e) => -(e.duration().as_nanos() as i128),
    })
}
fn entry(p: &Path, method: Method) -> Result<Entry> {
    let m = plain(p)?;
    if m.is_dir() {
        return Ok(Entry {
            dir: true,
            len: 0,
            mtime: 0,
            hash: None,
        });
    }
    let signature = stamp(&m, p)?;
    let hash = if method == Method::Content {
        let mut h = blake3::Hasher::new();
        h.update_reader(File::open(p).map_err(|e| err(p, e))?)
            .map_err(|e| err(p, e))?;
        let after = plain(p)?;
        if after.len() != m.len() || stamp(&after, p)? != signature {
            return Err(err(p, "file changed during comparison"));
        }
        Some(h.finalize().to_hex().to_string())
    } else {
        None
    };
    Ok(Entry {
        dir: false,
        len: m.len(),
        mtime: signature,
        hash,
    })
}
fn same(a: Option<&Entry>, b: Option<&Entry>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) if x.hash.is_some() && y.hash.is_some() => x.hash == y.hash,
        _ => a == b,
    }
}
fn scan(root: &Path, job: &Job) -> Result<(Tree, BTreeSet<String>)> {
    let include = pattern(&job.include)?;
    let excl = pattern(&job.exclude)?;
    let mut tree = Tree::new();
    let mut protected = BTreeSet::new();
    let mut todo = vec![(root.to_owned(), String::new())];
    while let Some((dir, prefix)) = todo.pop() {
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
            tree.insert(rel.clone(), entry(&path, job.method)?);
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
fn overlap_names(a: &Path, b: &Path) -> bool {
    let fold = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
    let (a, b) = (fold(a), fold(b));
    a.starts_with(&b) || b.starts_with(&a)
}
fn overlap(a: &Path, b: &Path) -> Result<bool> {
    if overlap_names(a, b) {
        return Ok(true);
    }
    for (root, other) in [(a, b), (b, a)] {
        for ancestor in other.ancestors().filter(|p| p.has_root()) {
            if same_file::is_same_file(root, ancestor).map_err(|e| err(ancestor, e))? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}
pub fn compare(job: &Job, store: &Path) -> Result<Plan> {
    use Action::*;
    let l = root(&job.left)?;
    let r = root(&job.right)?;
    if overlap(&l, &r)? {
        return Err("Choose separate folders. Neither can contain the other.".into());
    }
    let absolute_store = std::path::absolute(store).map_err(|e| err(store, e))?;
    if overlap_names(
        &absolute_store,
        &std::path::absolute(&job.left).map_err(|e| e.to_string())?,
    ) || overlap_names(
        &absolute_store,
        &std::path::absolute(&job.right).map_err(|e| e.to_string())?,
    ) {
        return Err("Folders overlap application data".into());
    }
    fs::create_dir_all(store).map_err(|e| err(store, e))?;
    let store = fs::canonicalize(store).map_err(|e| err(store, e))?;
    if overlap(&store, &l)? || overlap(&store, &r)? {
        return Err("The folders must be separate from the application's data folder.".into());
    }
    let key = serde_json::to_vec(&(1, &l, &r, job.method, &job.include, &job.exclude))
        .map_err(|e| e.to_string())?;
    let state = store.join(format!("{}.json", blake3::hash(&key).to_hex()));
    let baseline: Pair =
        if job.mode == Mode::TwoWay && state.try_exists().map_err(|e| err(&state, e))? {
            read_json(&state)?
        } else {
            Pair::default()
        };
    let (left, lp) = scan(&l, job)?;
    let (right, rp) = scan(&r, job)?;
    let keys: BTreeSet<_> = left.keys().chain(right.keys()).collect();
    let mut folded = BTreeMap::new();
    let mut rows = vec![];
    let mut equal = 0;
    for k in keys {
        if let Some(old) = folded.insert(k.to_lowercase(), k)
            && old != k
        {
            return Err(format!(
                "Case collision: {old} and {k}. Align the names and compare again."
            ));
        }
        let (a, b) = (left.get(k), right.get(k));
        if same(a, b) {
            equal += 1;
            continue;
        }

        let (act, reason) = if a.zip(b).is_some_and(|(x, y)| x.dir != y.dir) {
            (Conflict, "File and folder share a name")
        } else {
            match job.mode {
                Mode::Update => match (a, b) {
                    (None, _) => continue,
                    (Some(_), None) => (ToRight, "Only on left"),
                    (Some(x), Some(y)) if x.mtime > y.mtime => (ToRight, "Left is newer"),
                    (Some(x), Some(y)) if x.mtime == y.mtime => {
                        (Conflict, "Different files with equal timestamps")
                    }
                    _ => continue,
                },
                Mode::Mirror => {
                    if a.is_none() {
                        (ArchiveRight, "Only on right")
                    } else {
                        (
                            ToRight,
                            if b.is_none() {
                                "Only on left"
                            } else {
                                "Mirror left version"
                            },
                        )
                    }
                }
                Mode::TwoWay => {
                    let (old_a, old_b) = (baseline.left.get(k), baseline.right.get(k));
                    match (!same(a, old_a), !same(b, old_b)) {
                        (true, false) if a.is_none() => (ArchiveRight, "Removed on left"),
                        (false, true) if b.is_none() => (ArchiveLeft, "Removed on right"),
                        (true, false) => (
                            ToRight,
                            if old_a.is_none() {
                                "Added on left"
                            } else {
                                "Changed on left"
                            },
                        ),
                        (false, true) => (
                            ToLeft,
                            if old_b.is_none() {
                                "Added on right"
                            } else {
                                "Changed on right"
                            },
                        ),
                        _ => (Conflict, "Both sides differ from the last sync"),
                    }
                }
            }
        };
        if !job.include.trim().is_empty()
            && a.or(b).is_some_and(|e| e.dir)
            && matches!(act, ArchiveRight | ArchiveLeft)
        {
            continue;
        }
        if (act == ArchiveLeft && lp.contains(k)) || (act == ArchiveRight && rp.contains(k)) {
            continue;
        }
        let info = if act == ToLeft { b } else { a.or(b) }.unwrap();
        rows.push(Row {
            path: k.clone(),
            action: act,
            reason,
            bytes: if matches!(act, ToRight | ToLeft) {
                info.len
            } else {
                0
            },
            dir: info.dir,
        });
    }
    // A deleted directory may have gained new children on the surviving side.
    let paths: BTreeSet<_> = rows
        .iter()
        .filter(|r| matches!(r.action, ToRight | ToLeft))
        .flat_map(|r| {
            r.path
                .match_indices('/')
                .map(move |(i, _)| r.path[..i].to_owned())
        })
        .collect();
    for r in &mut rows {
        if r.dir && paths.contains(&r.path) && matches!(r.action, ArchiveLeft | ArchiveRight) {
            r.action = Conflict;
            r.reason = "Folder removed on one side and edited on the other"
        }
    }
    Ok(Plan {
        job: job.clone(),
        left: l,
        right: r,
        store,
        state,
        before: Pair { left, right },
        baseline,
        rows,
        equal,
    })
}

mod apply;
pub use apply::apply;
