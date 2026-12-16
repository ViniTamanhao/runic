//! Workspace queries operate on committed UTF-8 snapshots. No Rune or editor instances.
use crate::document::open_regular_path as open;
use crate::{
    document::{DocId, Document, stamp_for},
    workspace::{MAX_SCAN_DEPTH, is_supported_markdown, validate_segment_basic},
};
use rustix::fs::{self, AtFlags, Dir, FileType, OFlags};
use std::{
    collections::{BTreeMap, HashMap},
    fs::File,
    io::{self, Read},
    ops::Range,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

pub const FILE_LIMIT: usize = 2 * 1024 * 1024;
pub const MEMORY: usize = 32 * 1024 * 1024;
pub const LIMIT: usize = 200;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Files,
    Content,
}

#[derive(Clone)]
pub struct Buffer {
    pub id: DocId,
    pub revision: u64,
    pub source: Option<Arc<str>>,
}

pub struct Query {
    pub root: PathBuf,
    pub kind: Kind,
    pub needle: String,
    pub sensitive: bool,
    pub buffers: HashMap<PathBuf, Buffer>,
}

#[derive(Default)]
pub struct Results {
    pub hits: Vec<Hit>,
    pub skipped: usize,
    pub limited: bool,
    pub scan_limit: bool,
}

pub struct Hit {
    pub path: PathBuf,
    pub marks: Vec<Range<usize>>,
    pub line: usize,
    pub range: Option<Range<usize>>,
    pub snippet: String,
    pub highlight: Option<Range<usize>>,
    pub preview: String,
    pub preview_mark: Option<Range<usize>>,
    version: Option<Version>,
    pub buffer: Option<(DocId, u64)>,
}

#[derive(Eq, PartialEq, Clone, Copy)]
struct Version {
    dev: u64,
    ino: u64,
    len: u64,
    mtime: (i64, i64),
    ctime: (i64, i64),
}
impl Version {
    #[allow(clippy::unnecessary_cast)]
    fn from_stat(s: &fs::Stat) -> Option<Self> {
        let len = u64::try_from(s.st_size).ok()?;
        if len > FILE_LIMIT as u64 {
            return None;
        }
        Some(Self {
            dev: s.st_dev as u64,
            ino: s.st_ino as u64,
            len,
            mtime: (s.st_mtime as i64, s.st_mtime_nsec as i64),
            ctime: (s.st_ctime as i64, s.st_ctime_nsec as i64),
        })
    }
    fn read(file: &File) -> io::Result<Self> {
        let m = file.metadata()?;
        if !m.is_file() || m.len() > FILE_LIMIT as u64 {
            return Err(io::Error::other("Unsupported or oversized file"));
        }
        Ok(Self {
            dev: m.dev(),
            ino: m.ino(),
            len: m.len(),
            mtime: (m.mtime(), m.mtime_nsec()),
            ctime: (m.ctime(), m.ctime_nsec()),
        })
    }
}

fn read(file: &File, version: Version) -> io::Result<String> {
    let mut source = String::new();
    file.take(FILE_LIMIT as u64 + 1)
        .read_to_string(&mut source)?;
    if source.contains('\0')
        || source.len() != version.len as usize
        || Version::read(file)? != version
    {
        return Err(io::Error::other("Binary or changed file"));
    }
    Ok(source)
}

impl Hit {
    // Compare the freshly opened descriptor and the actual matched bytes before
    // installing a tab. Search cache entries never become saved baselines.
    pub fn reopen(&self, root: &Path) -> io::Result<Document> {
        let path = root.join(&self.path);
        let file = open(&path, OFlags::empty())?;
        let version = Version::read(&file)?;
        let saved = read(&file, version)?;
        if self.version != Some(version) || !self.valid(&saved) {
            return Err(io::Error::other("File changed · search again"));
        }
        let stamp = stamp_for(&file.metadata()?)?;
        if Version::read(&open(&path, OFlags::empty())?)? != version {
            return Err(io::Error::other("File changed"));
        }
        Ok(Document {
            path: Some(path),
            saved,
            stamp: Some(stamp),
        })
    }
    pub fn valid(&self, source: &str) -> bool {
        self.range.as_ref().is_none_or(|r| {
            source.get(r.clone()).is_some_and(|s| {
                Some(s) == self.highlight.clone().and_then(|h| self.snippet.get(h))
            })
        })
    }
}

#[derive(Default)]
pub struct Cache {
    entries: HashMap<PathBuf, (Version, Arc<str>)>,
    used: usize,
}
impl Cache {
    fn source(
        &mut self,
        q: &Query,
        path: &Path,
        stat_version: Option<Version>,
    ) -> io::Result<(Arc<str>, Option<Version>)> {
        if let Some(buffer) = q.buffers.get(path) {
            return buffer
                .source
                .clone()
                .map(|s| (s, None))
                .ok_or_else(|| io::Error::other("Buffer limit"));
        }
        if let Some(version) = stat_version
            && let Some((old, text)) = self.entries.get(path)
            && *old == version
        {
            return Ok((text.clone(), Some(version)));
        }
        let abs = q.root.join(path);
        let file = open(&abs, OFlags::empty())?;
        let version = Version::read(&file)?;
        if let Some((old, text)) = self.entries.get(path)
            && *old == version
        {
            return Ok((text.clone(), Some(version)));
        }
        let text: Arc<str> = read(&file, version)?.into();
        if let Some((_, old)) = self.entries.remove(path) {
            self.used -= path.as_os_str().len() + old.len() + 128;
        }
        let cost = path.as_os_str().len() + text.len() + 128;
        if self.used + cost <= MEMORY {
            self.used += cost;
            self.entries
                .insert(path.to_owned(), (version, text.clone()));
        }
        Ok((text, Some(version)))
    }
}

struct Scan<'a> {
    cancel: &'a AtomicBool,
    paths: Vec<(PathBuf, Option<Version>)>,
    bytes: usize,
    results: Results,
}
impl Scan<'_> {
    fn stopped(&self) -> bool {
        self.cancel.load(Ordering::Relaxed) || self.results.scan_limit
    }
    fn walk(&mut self, root: &Path, rel: &Path, depth: usize) -> io::Result<()> {
        if depth >= MAX_SCAN_DEPTH {
            self.results.skipped += 1;
            return Ok(());
        }
        let dir = open(&root.join(rel), OFlags::DIRECTORY)?;
        for entry in Dir::read_from(&dir)? {
            if self.stopped() {
                break;
            }
            let entry = entry?;
            let Ok(name) = entry.file_name().to_str() else {
                continue;
            };
            if validate_segment_basic(name).is_err() {
                continue;
            }
            let Ok(stat) = fs::statat(&dir, entry.file_name(), AtFlags::SYMLINK_NOFOLLOW) else {
                self.results.skipped += 1;
                continue;
            };
            let path = rel.join(name);
            match FileType::from_raw_mode(stat.st_mode) {
                FileType::Directory => {
                    if self.walk(root, &path, depth + 1).is_err() {
                        self.results.skipped += 1
                    }
                }
                FileType::RegularFile if is_supported_markdown(name) => {
                    self.bytes += path.as_os_str().len();
                    if self.paths.len() >= 50_000 || self.bytes > 8 * 1024 * 1024 {
                        self.results.scan_limit = true;
                        break;
                    }
                    self.paths.push((path, Version::from_stat(&stat)))
                }
                _ => {}
            }
        }
        Ok(())
    }
}

// Prefer the basename, then fewer gaps and earlier starts. Keep original
// byte boundaries even when a lowercase mapping expands a scalar.
type Rank = (u8, usize, usize, usize);
fn fuzzy(path: &str, needle: &str) -> Option<(Rank, Vec<Range<usize>>)> {
    let base = path.rsplit('/').next()?;
    for (class, s) in [(1, base), (2, path)] {
        let offset = path.len() - s.len();
        let mut chars = s
            .char_indices()
            .flat_map(|(i, c)| c.to_lowercase().map(move |v| (i, c.len_utf8(), v)));
        let mut marks = vec![];
        for wanted in needle.chars() {
            let Some((i, n, _)) = chars.find(|&(_, _, v)| v == wanted) else {
                marks.clear();
                break;
            };
            let range = offset + i..offset + i + n;
            if marks.last() != Some(&range) {
                marks.push(range)
            }
        }
        if needle.is_empty() {
            return Some(((3, 0, 0, 0), marks));
        }
        if let Some(first) = marks.first() {
            let gaps = marks.windows(2).map(|p| p[1].start - p[0].end).sum();
            let tier = if class == 1 && base.to_lowercase() == needle {
                0
            } else {
                class
            };
            return Some(((tier, gaps, first.start - offset, s.len()), marks));
        }
        if offset == 0 {
            break;
        }
    }
    None
}

fn excerpt(source: &str, r: &Range<usize>, before: usize, after: usize) -> (String, Range<usize>) {
    let mut lo = source.ceil_char_boundary(r.start.saturating_sub(before));
    // Keep the occurrence above the fold, even after runs of blank lines.
    if let Some((idx, _)) = source[lo..r.start].rmatch_indices('\n').nth(1) {
        lo += idx + 1;
    }
    let hi = source.floor_char_boundary((r.end + after).min(source.len()));
    (source[lo..hi].into(), r.start - lo..r.end - lo)
}

pub fn run(q: &Query, cache: &mut Cache, cancel: &AtomicBool) -> Results {
    let mut scan = Scan {
        cancel,
        paths: vec![],
        bytes: 0,
        results: Results::default(),
    };
    if scan.walk(&q.root, Path::new(""), 0).is_err() {
        scan.results.skipped += 1
    }
    let mut out = scan.results;
    let mut paths = scan.paths;
    let mut ranked = BTreeMap::new();
    if q.kind == Kind::Files {
        let needle = q.needle.to_lowercase();
        for (path, stat_ver) in paths {
            if cancel.load(Ordering::Relaxed) {
                return out;
            }
            if let Some((rank, marks)) = fuzzy(path.to_str().unwrap(), &needle) {
                ranked.insert((rank, path), (marks, stat_ver));
                if ranked.len() > LIMIT {
                    ranked.pop_last();
                    out.limited = true
                }
            }
        }
        paths = ranked
            .iter()
            .map(|((_, p), (_, v))| (p.clone(), *v))
            .collect();
    } else {
        paths.sort_unstable_by(|a, b| a.0.cmp(&b.0))
    }
    let mut marks = ranked.into_values().map(|(m, _)| m);
    for (path, stat_ver) in paths {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let chars = marks.next().unwrap_or_default();
        let Ok((text, version)) = cache.source(q, &path, stat_ver) else {
            out.skipped += 1;
            continue;
        };
        let buffer = q.buffers.get(&path).map(|b| (b.id, b.revision));
        if q.kind == Kind::Files {
            out.hits.push(Hit {
                path,
                marks: chars,
                range: None,
                line: 1,
                snippet: String::new(),
                highlight: None,
                preview: text[..text.floor_char_boundary(text.len().min(1024))].into(),
                preview_mark: None,
                version,
                buffer,
            });
            continue;
        }
        let mut cursor = 0;
        let mut line = 1;
        for r in runic_edit::search::matches(&text, &q.needle, q.sensitive) {
            if out.hits.len() == LIMIT {
                out.limited = true;
                return out;
            }
            line += text[cursor..r.start]
                .bytes()
                .filter(|&b| b == b'\n')
                .count();
            cursor = r.start;
            let (snippet, highlight) = excerpt(&text, &r, 16, 64);
            let (preview, preview_mark) = excerpt(&text, &r, 40, 840);
            out.hits.push(Hit {
                path: path.clone(),
                marks: vec![],
                line,
                range: Some(r),
                snippet: snippet.replace(['\r', '\n'], " "),
                highlight: Some(highlight),
                preview,
                preview_mark: Some(preview_mark),
                version,
                buffer,
            });
        }
    }
    out
}
