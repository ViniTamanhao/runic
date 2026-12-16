//! Drain kernel events on a keyed wake. Never walk the workspace on idle ticks.
use crate::{App, Document, HistoryMode};
use rune::{Tx, WakeKey};
use rustix::{
    fd::OwnedFd,
    fs::inotify::{self, CreateFlags, ReadFlags as R, WatchFlags as W},
    io::Errno,
};
use std::{
    collections::{HashMap, HashSet},
    mem::MaybeUninit,
    os::unix::ffi::OsStrExt,
    path::PathBuf,
};

#[derive(Default)]
pub(super) struct Watcher {
    fd: Option<OwnedFd>,
    dirs: HashMap<i32, PathBuf>,
    files: Vec<PathBuf>,
    next: f64,
    pending: Option<f64>,
    structural: bool,
    touched: HashSet<PathBuf>,
    failed: bool,
}

impl Watcher {
    fn drain(&mut self, now: f64) -> Result<bool, Errno> {
        let Some(fd) = &self.fd else { return Ok(false) };
        let mut buffer = [MaybeUninit::uninit(); 16384];
        let mut reader = inotify::Reader::new(fd, &mut buffer);
        let mut count = 0;
        loop {
            let event = match reader.next() {
                Err(Errno::AGAIN) => break,
                Err(Errno::INTR) => continue,
                event => event?,
            };
            count += 1;
            let mask = event.events();
            let structural = mask.intersects(
                R::QUEUE_OVERFLOW
                    | R::UNMOUNT
                    | R::IGNORED
                    | R::DELETE_SELF
                    | R::MOVE_SELF
                    | R::ISDIR,
            );
            let path = self
                .dirs
                .get(&event.wd())
                .zip(event.file_name())
                .map(|(dir, name)| dir.join(std::ffi::OsStr::from_bytes(name.to_bytes())));
            let relevant = structural
                || path.is_none_or(|path| {
                    if self.files.contains(&path) {
                        self.touched.insert(path);
                        return true;
                    }
                    path.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(crate::workspace::is_supported_markdown)
                });
            if relevant {
                self.structural |= structural
                    || mask.intersects(R::CREATE | R::DELETE | R::MOVED_TO | R::MOVED_FROM);
                self.pending.get_or_insert(now + 0.12);
            }
            if count >= 2048 && reader.is_buffer_empty() {
                break;
            }
        }
        Ok(self.pending.is_some_and(|due| now >= due))
    }
}

impl App {
    fn watch_files(&self) -> Vec<PathBuf> {
        self.docs
            .iter()
            .filter_map(|d| d.doc.path.clone())
            .collect()
    }
    pub(super) fn reset_watches(&mut self) {
        let files = self.watch_files();
        let mut dirs = HashSet::new();
        if let Some(ws) = &self.workspace {
            dirs.extend(ws.directories());
        }
        for file in &files {
            if let Some(parent) = file.parent() {
                dirs.insert(parent.to_owned());
            }
        }
        let mut watcher = Watcher {
            files,
            ..Default::default()
        };
        if !dirs.is_empty() {
            match inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK) {
                Ok(fd) => {
                    let mask = W::ONLYDIR
                        | W::DONT_FOLLOW
                        | W::CREATE
                        | W::DELETE
                        | W::MOVE
                        | W::CLOSE_WRITE
                        | W::MODIFY
                        | W::ATTRIB
                        | W::MOVE_SELF
                        | W::DELETE_SELF;
                    for dir in dirs {
                        match inotify::add_watch(&fd, &dir, mask) {
                            Ok(wd) => {
                                watcher.dirs.insert(wd, dir);
                            }
                            Err(_) => watcher.failed = true,
                        }
                    }
                    watcher.fd = Some(fd);
                }
                Err(_) => watcher.failed = true,
            }
        }
        if watcher.failed {
            self.push_error("Some paths cannot be watched · F5 to retry".into());
        }
        // Retain events arriving while a replacement set is installed.
        if self.watcher.drain(0.).is_err() || self.watcher.pending.is_some() {
            watcher.structural = true;
            watcher.pending = Some(0.);
        }
        self.watcher = watcher;
    }
    fn check_external(&mut self, all: bool) {
        for d in &mut self.docs {
            if let Some(p) = &d.doc.path {
                if all || self.watcher.touched.contains(p) {
                    d.external = !d.doc.unchanged(p);
                }
            } else {
                d.external = false;
            }
        }
    }
    pub(super) fn refresh_files(&mut self, tx: &mut Tx) {
        let previous = self.error.take();
        self.refresh_workspace();
        if self.error.is_none() {
            self.error = previous;
        }
        self.reset_watches();
        self.check_external(true);
        self.invalidate_search(tx);
    }
    pub(super) fn poll_files(&mut self, now: f64, tx: &mut Tx) -> bool {
        let mut changed = false;
        if !self
            .docs
            .iter()
            .filter_map(|d| d.doc.path.as_ref())
            .eq(&self.watcher.files)
        {
            let files = self.watch_files();
            // Opening another file in a watched workspace needs no new descriptor.
            if let Some(ws) = &self.workspace
                && self.watcher.files.iter().chain(&files).all(|p| {
                    p.parent().is_some_and(|parent| {
                        self.watcher.dirs.values().any(|d| d == parent) && ws.contains_path(parent)
                    })
                })
            {
                self.watcher.files = files;
            } else {
                self.reset_watches();
                self.check_external(true);
            }
            changed = true;
        }
        if self.watcher.fd.is_none() || now < self.watcher.next {
            return changed;
        }
        match self.watcher.drain(now) {
            Ok(true) => {
                self.watcher.pending = None;
                if self.watcher.structural {
                    self.refresh_files(tx);
                } else {
                    self.check_external(false);
                    self.watcher.touched.clear();
                    self.invalidate_search(tx);
                }
                changed = true;
            }
            Err(e) => {
                self.watcher.fd = None;
                self.push_error(format!("Watcher stopped · {e} · F5 to retry"));
                return true;
            }
            Ok(false) => (),
        }
        self.watcher.next = now + 0.15;
        tx.wake_at_key(WakeKey::new(4), self.watcher.next);
        changed
    }
    pub(super) fn reload_external(&mut self, tx: &mut Tx) {
        if self.pending.is_some() || self.picking {
            return;
        }
        let Some(open) = self.active_doc_mut() else {
            return;
        };
        if !open.external || open.dirty() || open.editor.is_composing() {
            return;
        }
        let Some(path) = open.doc.path.clone() else {
            return;
        };
        match Document::reopen(path, u64::MAX) {
            Err(e) => self.error = Some(format!("Cannot reload · {e} · Buffer retained")),
            Ok(doc) => {
                let sel = open.editor.selection();
                let scroll = open.scroll.get();
                open.editor
                    .replace_document(doc.saved.clone(), HistoryMode::Reset);
                open.doc = doc;
                open.external = false;
                open.restore_position(sel.anchor, sel.focus, scroll);
                let (x, y) = open.scroll.get();
                tx.scroll_to_instant_f64("page", x, y);
                self.focus_active(tx);
            }
        }
    }
}
