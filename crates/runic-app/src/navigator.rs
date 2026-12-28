//! Transient workspace navigation. One running job and one replaceable deadline.
use crate::{
    App,
    search::{self, Buffer, Cache, Kind, Query, Results},
};
use rune::{Key, KeyEvent, TextEdit, Tx, WakeKey};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
};

#[derive(Default)]
pub struct Navigator {
    pub panel: Option<Panel>,
    job: Option<Job>,
}
struct Job {
    cancelled: Arc<AtomicBool>,
    handle: JoinHandle<(Cache, Results)>,
}
pub struct Panel {
    pub input: TextEdit,
    pub kind: Kind,
    pub sensitive: bool,
    pub results: Results,
    pub selected: usize,
    pub status: Option<String>,
    previous: Option<String>,
    due: Option<f64>,
    cache: Cache,
    buffers: std::collections::HashMap<std::path::PathBuf, Buffer>,
}

impl Navigator {
    fn cancel(&self) {
        if let Some(job) = &self.job {
            job.cancelled.store(true, Ordering::Relaxed)
        }
    }
    pub fn close(&mut self) {
        self.cancel();
        self.panel = None;
    }
}
const WAKE: WakeKey = WakeKey::new(2);

impl App {
    pub fn navigate(&mut self, kind: Kind, tx: &mut Tx) {
        if self.pending.is_some() || self.picking {
            return;
        }
        if self.workspace.is_none() {
            self.error = Some("Open a workspace first · Ctrl+Shift+O".into());
            return;
        }
        self.clear_inline();
        let previous = self.nav.panel.take().map_or_else(
            || {
                let focused = tx.focused().map(String::from);
                if focused.as_deref() == Some("explorer-input") {
                    self.active_doc()
                        .map(|d| d.editor.config().editor_key.clone())
                        .or_else(|| Some("explorer-tree".into()))
                } else {
                    focused
                }
            },
            |p| p.previous,
        );
        self.nav.panel = Some(Panel {
            input: Default::default(),
            kind,
            previous,
            sensitive: false,
            results: Default::default(),
            selected: 0,
            status: None,
            due: None,
            cache: Default::default(),
            buffers: Default::default(),
        });
        self.query_changed(tx);
        tx.animated();
        tx.focus("workspace-query", true);
    }

    pub(super) fn invalidate_search(&mut self, tx: &mut Tx) {
        if let Some(panel) = &mut self.nav.panel {
            panel.cache = Default::default();
            self.query_changed(tx);
        }
    }

    pub fn query_changed(&mut self, tx: &mut Tx) {
        self.nav.cancel();
        let Some(p) = &mut self.nav.panel else { return };
        p.results = Results::default();
        p.selected = 0;
        p.due = None;
        p.status = Some(
            if p.input.text.len() > 256 {
                "Query exceeds 256 UTF-8 bytes"
            } else if p.kind == Kind::Content && p.input.text.is_empty() {
                "Type to search Markdown files"
            } else {
                let due = tx.clock() + 0.075;
                p.due = Some(due);
                tx.wake_at_key(WAKE, due);
                "Searching…"
            }
            .into(),
        );
    }

    pub fn poll_navigation(&mut self, now: f64, tx: &mut Tx) -> bool {
        let mut changed = false;
        if self
            .nav
            .job
            .as_ref()
            .is_some_and(|j| j.handle.is_finished())
        {
            let job = self.nav.job.take().unwrap();
            if !job.cancelled.load(Ordering::Relaxed)
                && let Some(p) = &mut self.nav.panel
            {
                match job.handle.join() {
                    Ok((cache, results)) => {
                        p.cache = cache;
                        p.status = None;
                        p.results = results;
                    }
                    Err(_) => p.status = Some("Search failed · retry".into()),
                }
                changed = true;
            }
        }
        let Some(p) = &mut self.nav.panel else {
            if self.nav.job.is_some() {
                tx.wake_at_key(WAKE, now + 0.016)
            }
            return changed;
        };
        if let Some(due) = p.due
            && now >= due
            && self.nav.job.is_none()
            && let Some(ws) = &self.workspace
        {
            p.due = None;
            let mut q = Query {
                root: ws.root().into(),
                kind: p.kind,
                needle: p.input.text.clone(),
                sensitive: p.sensitive,
                buffers: Default::default(),
            };
            let mut budget = search::MEMORY;
            for doc in &self.docs {
                if let Some(rel) = doc
                    .doc
                    .path
                    .as_ref()
                    .and_then(|path| ws.relative_path(path))
                {
                    let s = doc.editor.source();
                    let revision = doc.editor.revision();
                    let source = (s.len() <= budget.min(search::FILE_LIMIT)).then(|| {
                        budget -= s.len();
                        p.buffers
                            .get(&rel)
                            .filter(|b| b.id == doc.id && b.revision == revision)
                            .and_then(|b| b.source.clone())
                            .unwrap_or_else(|| Arc::from(s))
                    });
                    q.buffers.insert(
                        rel,
                        Buffer {
                            id: doc.id,
                            revision,
                            source,
                        },
                    );
                }
            }
            p.buffers = q.buffers.clone();
            let cancelled = Arc::new(AtomicBool::new(false));
            let token = cancelled.clone();
            let mut cache = std::mem::take(&mut p.cache);
            match std::thread::Builder::new()
                .name("workspace-search".into())
                .spawn(move || {
                    let results = search::run(&q, &mut cache, &token);
                    (cache, results)
                }) {
                Ok(handle) => self.nav.job = Some(Job { cancelled, handle }),
                Err(e) => {
                    p.status = Some(e.to_string());
                    changed = true
                }
            }
        }
        if self.nav.job.is_some() {
            tx.wake_at_key(WAKE, now + 0.016)
        } else if let Some(due) = p.due {
            tx.wake_at_key(WAKE, due)
        }
        changed
    }

    pub fn dismiss_navigation(&mut self, tx: &mut Tx) {
        tx.animated();
        let prev = self.nav.panel.take().and_then(|p| p.previous);
        self.nav.close();
        if let Some(doc) = self.active_doc() {
            let (x, y) = doc.scroll.get();
            tx.scroll_to_instant_f64("page", x, y);
        }
        if let Some(key) = prev {
            tx.focus(key, true)
        } else {
            tx.blur()
        }
    }

    pub fn open_result(&mut self, index: usize, tx: &mut Tx) {
        let Some(ws) = &self.workspace else { return };
        let Some(p) = &self.nav.panel else { return };
        let Some(hit) = p.results.hits.get(index) else {
            return;
        };
        let range = hit.range.clone();
        let path = ws.abs_path(&hit.path);
        if let Some(id) = self.find_by_path(&path) {
            let doc = self.doc_by_id(id).unwrap();
            if hit.buffer != Some((id, doc.editor.revision())) || !hit.valid(doc.editor.source()) {
                self.query_changed(tx);
                return;
            }
            self.nav.close();
            self.activate_doc(id, tx);
        } else {
            match hit.reopen(ws.root()) {
                Ok(doc) => {
                    self.nav.close();
                    self.install_document(doc, Some(tx))
                }
                Err(e) => {
                    let p = self.nav.panel.as_mut().unwrap();
                    p.status = Some(format!("Cannot open · {e} · edit query to retry"));
                    p.results = Results::default();
                    return;
                }
            }
        }
        if let Some(r) = range {
            let ed = self.active_editor_mut();
            ed.set_selection(r.start, r.end);
            ed.follow_caret(tx);
        }
    }

    pub fn navigation_case(&mut self, tx: &mut Tx) {
        if let Some(p) = &mut self.nav.panel
            && p.kind == Kind::Content
        {
            p.sensitive = !p.sensitive;
            self.query_changed(tx);
        }
    }

    pub fn navigation_key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        let p = self.nav.panel.as_mut().unwrap();
        if p.input.is_composing() {
            return false;
        }
        match &event.key {
            Key::Escape => self.dismiss_navigation(tx),
            Key::Down => p.selected = (p.selected + 1).min(p.results.hits.len().saturating_sub(1)),
            Key::Up => p.selected = p.selected.saturating_sub(1),
            Key::Enter => {
                let i = p.selected;
                self.open_result(i, tx)
            }
            Key::Text(c) if event.mods.alt && c.eq_ignore_ascii_case("c") => {
                self.navigation_case(tx)
            }
            Key::Command('p') if !event.mods.shift => self.navigate(Kind::Files, tx),
            Key::Command('f') if event.mods.shift => self.navigate(Kind::Content, tx),
            Key::Command('o' | 'w') if event.mods.shift => {
                self.dismiss_navigation(tx);
                return self.key(event, tx);
            }
            Key::Command('q' | 'f') if !event.mods.shift => {
                self.dismiss_navigation(tx);
                return self.key(event, tx);
            }
            Key::Tab => tx.focus("workspace-query", true),
            _ => return false,
        }
        true
    }
}
