//! Private presentation metadata. Document bytes belong only to disk and recovery.
use crate::{
    App, OpenDocument,
    config::write_atomic,
    document::{Document, open_regular_path, stamp_for},
    platform,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    ffi::OsStr,
    fs::{self, DirBuilder, File},
    io::{self, Error, Read},
    os::unix::{
        ffi::OsStrExt,
        fs::{DirBuilderExt, MetadataExt},
    },
    path::{Path, PathBuf},
};

const MAX_STATE: u64 = 4 << 20;
const MAX_SOURCE: u64 = 32 << 20;

#[derive(Serialize, Deserialize, PartialEq)]
struct Snapshot {
    version: u32,
    root: Option<Vec<u8>>,
    tabs: Vec<Tab>,
    active: Option<usize>,
    expanded: Vec<PathBuf>,
    selected: Option<PathBuf>,
}
#[derive(Serialize, Deserialize, PartialEq)]
struct Tab {
    path: Vec<u8>,
    anchor: usize,
    focus: usize,
    scroll: (f64, f64),
}
pub(super) struct Session {
    path: PathBuf,
    _lock: File,
    previous: Option<Snapshot>,
    due: f64,
}

fn private_dir(dir: &Path) -> io::Result<()> {
    if !dir.exists() {
        let missing = dir
            .ancestors()
            .take_while(|p| !p.exists())
            .collect::<Vec<_>>();
        DirBuilder::new().mode(0o700).recursive(true).create(dir)?;
        for p in missing {
            platform::sync_dir(&File::open(p.parent().unwrap())?)?;
        }
    }
    let m = dir.symlink_metadata()?;
    if !m.is_dir() || m.mode() & 0o077 != 0 {
        return Err(Error::other("Expected a private session directory"));
    }
    Ok(())
}

fn read(path: &Path, root: &Option<Vec<u8>>) -> io::Result<Option<Snapshot>> {
    let file = match open_regular_path(path, rustix::fs::OFlags::empty()) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        result => result?,
    };
    let m = file.metadata()?;
    if !m.is_file() || m.nlink() != 1 || m.mode() & 0o077 != 0 || m.len() > MAX_STATE {
        return Err(Error::other("Unsafe or oversized session"));
    }
    let snapshot: Snapshot = serde_json::from_reader(io::BufReader::new(file.take(MAX_STATE + 1)))?;
    if snapshot.version != 1 || &snapshot.root != root {
        return Err(Error::other("Session version or workspace mismatch"));
    }
    Ok(Some(snapshot))
}

impl Document {
    pub(super) fn reopen(path: PathBuf, budget: u64) -> io::Result<Self> {
        if !path.is_absolute()
            || path
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err(Error::other("Invalid session path"));
        }
        let file = open_regular_path(&path, rustix::fs::OFlags::empty())?;
        let meta = file.metadata()?;
        let stamp = stamp_for(&meta)?;
        if meta.len() > budget {
            return Err(Error::other("Session size limit"));
        }
        let mut saved = String::new();
        (&file).take(meta.len() + 1).read_to_string(&mut saved)?;
        if saved.contains('\0')
            || saved.len() as u64 != meta.len()
            || stamp_for(&file.metadata()?)? != stamp
            || stamp_for(&path.symlink_metadata()?)? != stamp
        {
            return Err(Error::other("Invalid or changing document"));
        }
        Ok(Self::from_parts(Some(path), saved, Some(stamp)))
    }
}

impl OpenDocument {
    pub(super) fn restore_position(&mut self, a: usize, f: usize, scroll: (f64, f64)) {
        let text = self.editor.source();
        if text.is_char_boundary(a) && text.is_char_boundary(f) {
            self.editor.set_selection(a, f);
            if [scroll.0, scroll.1].iter().all(|n| (0.0..=1e9).contains(n)) {
                self.scroll.set(scroll);
            }
        } else {
            self.editor.set_selection(0, 0);
            self.scroll.set((0., 0.));
        }
    }
}
impl App {
    fn session_root(&self) -> Option<Vec<u8>> {
        self.workspace
            .as_ref()
            .map(|w| w.root().as_os_str().as_bytes().to_vec())
    }
    fn snapshot(&self) -> Snapshot {
        let mut tabs = Vec::new();
        let mut active = None;
        for d in &self.docs {
            let Some(path) = d.doc.path.as_ref() else {
                continue;
            };
            if Some(d.id) == self.active {
                active = Some(tabs.len());
            }
            let sel = d.editor.selection();
            tabs.push(Tab {
                path: path.as_os_str().as_bytes().to_vec(),
                anchor: sel.anchor,
                focus: sel.focus,
                scroll: d.scroll.get(),
            });
        }
        Snapshot {
            version: 1,
            root: self.session_root(),
            tabs,
            active,
            expanded: self
                .workspace
                .iter()
                .flat_map(|w| w.expanded.iter().cloned())
                .collect(),
            selected: self.explorer.selected.clone(),
        }
    }
    pub(super) fn start_session(&mut self, restore: bool) {
        self.session = None;
        self.initial_scroll = None;
        if !self.config.effective().restore {
            return;
        }
        let Some(dir) = self.config.state_path.as_deref().and_then(Path::parent) else {
            return;
        };
        let root = self.session_root();
        let name = root.as_ref().map_or_else(
            || "standalone".into(),
            |r| format!("workspace-{:08x}", crc32fast::hash(r)),
        );
        let dir = dir.join("sessions").join(name);
        let path = dir.join("session.json");
        let result = (|| -> io::Result<_> {
            private_dir(dir.parent().unwrap())?;
            private_dir(&dir)?;
            let lock = File::open(&dir)?;
            let writer = match lock.try_lock() {
                Ok(()) => Some(lock),
                Err(fs::TryLockError::WouldBlock) => None,
                Err(fs::TryLockError::Error(e)) => return Err(e),
            };
            Ok((writer, read(&path, &root)?))
        })();
        match result {
            Err(e) => self.push_error(format!("Session unavailable · {e}")),
            Ok((writer, previous)) => {
                if restore && let Some(s) = &previous {
                    self.restore_tabs(s);
                }
                self.session = writer.map(|lock| Session {
                    path,
                    _lock: lock,
                    previous,
                    due: 0.,
                });
            }
        }
    }
    fn restore_tabs(&mut self, s: &Snapshot) {
        if let Some(ws) = &mut self.workspace {
            for rel in &s.expanded {
                if ws.find_entry(rel).is_some_and(|e| e.is_dir) {
                    ws.expand(rel);
                }
            }
            self.explorer.selected = s.selected.clone().filter(|r| ws.find_entry(r).is_some());
        }
        let mut budget = MAX_SOURCE;
        let mut seen = HashSet::new();
        let mut skipped = 0;
        let mut active = None;
        let mut restored = Vec::new();
        for (index, t) in s.tabs.iter().enumerate() {
            let path = PathBuf::from(OsStr::from_bytes(&t.path));
            if restored.len() >= 256
                || !seen.insert(path.clone())
                || self.find_by_path(&path).is_some()
            {
                skipped += 1;
                continue;
            }
            let Ok(doc) = Document::reopen(path, budget) else {
                skipped += 1;
                continue;
            };
            budget -= doc.saved.len() as u64;
            let id = self.alloc_id();
            let mut open = OpenDocument::new(id, doc.saved.clone(), doc, self.mode, false);
            open.restore_position(t.anchor, t.focus, t.scroll);
            if Some(index) == s.active {
                active = Some(id);
            }
            restored.push(open);
        }
        if !restored.is_empty() {
            if self.can_reuse_pristine_initial() {
                self.docs.clear();
            }
            self.active = active.or(Some(restored[0].id));
            self.docs.extend(restored);
            self.initial_scroll = self.active_doc().map(|d| (d.id, d.scroll.get()));
        }
        if skipped > 0 {
            self.push_error(format!(
                "Skipped {skipped} unavailable, duplicate or over-limit session tabs"
            ));
        }
    }
    fn matches_snapshot(&self, prev: &Snapshot) -> bool {
        if prev.version != 1 || prev.selected != self.explorer.selected {
            return false;
        }
        let root_bytes = self
            .workspace
            .as_ref()
            .map(|w| w.root().as_os_str().as_bytes());
        if root_bytes != prev.root.as_deref() {
            return false;
        }
        let expanded_eq = match &self.workspace {
            None => prev.expanded.is_empty(),
            Some(w) => {
                w.expanded.len() == prev.expanded.len() && w.expanded.iter().eq(&prev.expanded)
            }
        };
        if !expanded_eq {
            return false;
        }
        let mut idx = 0;
        let mut active = None;
        for d in &self.docs {
            let Some(path) = d.doc.path.as_ref() else {
                continue;
            };
            let Some(pt) = prev.tabs.get(idx) else {
                return false;
            };
            if Some(d.id) == self.active {
                active = Some(idx);
            }
            let sel = d.editor.selection();
            if pt.path.as_slice() != path.as_os_str().as_bytes()
                || pt.anchor != sel.anchor
                || pt.focus != sel.focus
                || pt.scroll != d.scroll.get()
            {
                return false;
            }
            idx += 1;
        }
        idx == prev.tabs.len() && active == prev.active
    }
    pub(super) fn flush_session(&mut self) {
        if self.session.is_none() {
            return;
        }
        if self
            .session
            .as_ref()
            .and_then(|s| s.previous.as_ref())
            .is_some_and(|prev| self.matches_snapshot(prev))
        {
            return;
        }
        let snapshot = self.snapshot();
        let session = self.session.as_mut().unwrap();
        if session.previous.as_ref() == Some(&snapshot) {
            return;
        }
        let result = (|| -> io::Result<()> {
            let bytes = serde_json::to_vec(&snapshot)?;
            if bytes.len() as u64 > MAX_STATE {
                return Err(Error::other("Session too large"));
            }
            write_atomic(&session.path, &bytes, 0o700, 0o600)
        })();
        if let Err(e) = result {
            self.session = None;
            self.push_error(format!("Session write failed · {e}"));
        } else {
            session.previous = Some(snapshot);
        }
    }
    pub(super) fn poll_session(&mut self, now: f64, tx: &mut rune::Tx) -> bool {
        let mut changed = false;
        if let Some((id, (x, y))) = self.initial_scroll.take()
            && Some(id) == self.active
        {
            tx.scroll_to_instant_f64("page", x, y);
            crate::view::reveal_tab(id, tx);
            changed = true;
        }
        if let Some(session) = &mut self.session {
            if now >= session.due {
                session.due = now + 1.;
                self.flush_session();
                changed |= self.session.is_none();
            }
            if let Some(session) = &self.session {
                tx.wake_at_key(rune::WakeKey::new(3), session.due);
            }
        }
        changed
    }
}
