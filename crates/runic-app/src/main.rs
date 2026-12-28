mod config;
mod document;
mod icons;
mod navigator;
mod platform;
mod recovery;
#[cfg(test)]
mod rune_probe;
mod search;
mod session;
mod settings;
mod themes;
mod view;
mod watcher;
mod workspace;

use config::{ConfigStore, ModePreference, ThemePreference};
use document::{DocId, Document};
use rune::{AppSpec, CloseResponse, FileDialogOptions, Key, KeyEvent, QuitResponse, TextEdit, Tx};
use runic_edit::{Editor, HistoryMode, Mode};
use std::{
    cell::Cell,
    collections::HashMap,
    path::{Path, PathBuf},
    rc::Rc,
};
use workspace::Workspace;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Action {
    CloseTab(DocId),
    OpenWorkspace(PathBuf),
    CloseWorkspace,
    DeleteEntry(PathBuf),
    MoveEntry { source: PathBuf, dest_dir: PathBuf },
    Quit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct DragEntry {
    rel: PathBuf,
    name: String,
    is_dir: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum InlineOp {
    Rename { target: PathBuf, is_dir: bool },
    Move { target: PathBuf, is_dir: bool },
}

#[derive(Default)]
struct Explorer {
    visible: bool,
    selected: Option<PathBuf>,
    inline: Option<InlineOp>,
    input: TextEdit,
    dragging: Option<PathBuf>,
    drop_target: Option<PathBuf>,
    drag_expand: Option<(PathBuf, f64)>,
}

pub(crate) struct OpenDocument {
    pub id: DocId,
    pub editor: Editor,
    pub doc: Document,
    pub scroll: Rc<Cell<(f64, f64)>>,
    pub external: bool,
    pub pristine_initial: bool,
    dirty_cache: Cell<Option<(u64, u64, bool)>>,
}

impl OpenDocument {
    fn new(
        id: DocId,
        source: impl Into<String>,
        doc: Document,
        mode: Mode,
        pristine: bool,
    ) -> Self {
        let mut editor = Editor::new(source);
        editor.set_mode(mode);
        Self {
            id,
            editor,
            doc,
            scroll: Rc::new(Cell::new((0., 0.))),
            external: false,
            pristine_initial: pristine,
            dirty_cache: Cell::new(None),
        }
    }

    pub(crate) fn dirty(&self) -> bool {
        let rev = self.editor.revision();
        let saved_gen = self.doc.saved_gen();
        if let Some((cached_rev, cached_gen, dirty)) = self.dirty_cache.get()
            && cached_rev == rev
            && cached_gen == saved_gen
        {
            return dirty;
        }
        let dirty = self.doc.dirty(self.editor.source());
        self.dirty_cache.set(Some((rev, saved_gen, dirty)));
        dirty
    }

    pub(crate) fn base_name_cow(&self) -> std::borrow::Cow<'_, str> {
        self.doc
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy())
            .unwrap_or(std::borrow::Cow::Borrowed("Untitled"))
    }

    pub(crate) fn base_name(&self) -> String {
        self.base_name_cow().into_owned()
    }
}

struct App {
    settings: settings::Settings,
    docs: Vec<OpenDocument>,
    active: Option<DocId>,
    next_doc_id: u64,
    mode: Mode,
    themes: [runic_edit::Theme; 2],
    dark: Option<bool>,
    menu: Option<view::Menu>,
    pending: Option<Action>,
    pending_focus: Option<String>,
    close_after_save: Option<DocId>,
    error: Option<String>,
    picking: bool,
    recovery: recovery::Recovery,
    config: ConfigStore,
    workspace: Option<Workspace>,
    explorer: Explorer,
    watcher: watcher::Watcher,
    nav: navigator::Navigator,
    session: Option<session::Session>,
    initial_scroll: Option<(DocId, (f64, f64))>,
}

impl Default for App {
    fn default() -> Self {
        let id = DocId(1);
        let initial = OpenDocument::new(id, "", Document::default(), Mode::Hybrid, true);
        Self {
            settings: Default::default(),
            docs: vec![initial],
            active: Some(id),
            next_doc_id: 2,
            mode: Mode::Hybrid,
            themes: themes::defaults(),
            dark: None,
            menu: None,
            pending: None,
            pending_focus: None,
            close_after_save: None,
            error: None,
            picking: false,
            recovery: recovery::Recovery::default(),
            config: ConfigStore::default(),
            workspace: None,
            explorer: Explorer::default(),
            watcher: Default::default(),
            nav: Default::default(),
            session: None,
            initial_scroll: None,
        }
    }
}

fn normalize_path(path: &Path) -> PathBuf {
    if let Ok(c) = std::fs::canonicalize(path) {
        return c;
    }
    if let (Some(parent), Some(name)) = (path.parent(), path.file_name())
        && !parent.as_os_str().is_empty()
        && let Ok(cparent) = std::fs::canonicalize(parent)
    {
        return cparent.join(name);
    }
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

fn same_document_path(a: &Path, b: &Path) -> bool {
    a == b || normalize_path(a) == normalize_path(b)
}

impl App {
    fn alloc_id(&mut self) -> DocId {
        let id = DocId(self.next_doc_id);
        self.next_doc_id += 1;
        id
    }

    pub(crate) fn active_doc(&self) -> Option<&OpenDocument> {
        let id = self.active?;
        self.docs.iter().find(|d| d.id == id)
    }

    fn active_doc_mut(&mut self) -> Option<&mut OpenDocument> {
        let id = self.active?;
        self.docs.iter_mut().find(|d| d.id == id)
    }

    pub(crate) fn active_editor_mut(&mut self) -> &mut Editor {
        let id = self.active.expect("active editor requested in empty state");
        &mut self
            .docs
            .iter_mut()
            .find(|d| d.id == id)
            .expect("active DocId missing from docs")
            .editor
    }

    fn doc_by_id(&self, id: DocId) -> Option<&OpenDocument> {
        self.docs.iter().find(|d| d.id == id)
    }

    fn doc_by_id_mut(&mut self, id: DocId) -> Option<&mut OpenDocument> {
        self.docs.iter_mut().find(|d| d.id == id)
    }

    fn find_by_path(&self, path: &Path) -> Option<DocId> {
        self.docs
            .iter()
            .find(|d| {
                d.doc
                    .path
                    .as_deref()
                    .is_some_and(|p| same_document_path(p, path))
            })
            .map(|d| d.id)
    }

    fn find_other_by_path(&self, exclude: DocId, path: &Path) -> Option<DocId> {
        self.docs
            .iter()
            .find(|d| {
                d.id != exclude
                    && d.doc
                        .path
                        .as_deref()
                        .is_some_and(|p| same_document_path(p, path))
            })
            .map(|d| d.id)
    }

    #[cfg(test)]
    pub(crate) fn active_dirty(&self) -> bool {
        self.active_doc().is_some_and(OpenDocument::dirty)
    }

    pub(crate) fn any_dirty(&self) -> bool {
        self.docs.iter().any(OpenDocument::dirty)
    }

    pub(crate) fn dirty_count(&self) -> usize {
        self.docs.iter().filter(|d| d.dirty()).count()
    }

    pub(crate) fn dirty_workspace_count(&self) -> usize {
        let Some(ws) = &self.workspace else {
            return 0;
        };
        self.docs
            .iter()
            .filter(|d| d.dirty() && d.doc.path.as_deref().is_some_and(|p| ws.contains_path(p)))
            .count()
    }

    pub(crate) fn tab_titles_cow(&self) -> Vec<(DocId, std::borrow::Cow<'_, str>)> {
        use std::{borrow::Cow, ffi::OsStr};
        let mut counts: HashMap<&OsStr, usize> = HashMap::with_capacity(self.docs.len());
        let mut has_duplicates = false;
        for d in &self.docs {
            if let Some(name) = d.doc.path.as_deref().and_then(Path::file_name) {
                let count = counts.entry(name).or_insert(0);
                *count += 1;
                if *count > 1 {
                    has_duplicates = true;
                }
            }
        }
        if !has_duplicates {
            return self
                .docs
                .iter()
                .map(|d| (d.id, d.base_name_cow()))
                .collect();
        }
        let parent_segments = |path: &Path| -> Vec<String> {
            let rel_or_abs = self
                .workspace
                .as_ref()
                .and_then(|ws| ws.relative_path_cow(path))
                .unwrap_or(Cow::Borrowed(path));
            let Some(parent) = rel_or_abs.parent() else {
                return Vec::new();
            };
            parent
                .components()
                .filter_map(|c| match c {
                    std::path::Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
                    _ => None,
                })
                .collect()
        };

        self.docs
            .iter()
            .map(|d| {
                let Some(path) = &d.doc.path else {
                    return (d.id, d.base_name_cow());
                };
                let Some(os_name) = path.file_name() else {
                    return (d.id, d.base_name_cow());
                };
                if counts.get(os_name).copied().unwrap_or(0) <= 1 {
                    return (d.id, d.base_name_cow());
                }
                let base = d.base_name_cow();
                let mine = parent_segments(path);
                let others: Vec<Vec<String>> = self
                    .docs
                    .iter()
                    .filter(|o| {
                        o.id != d.id
                            && o.doc.path.as_deref().and_then(Path::file_name) == Some(os_name)
                    })
                    .filter_map(|o| o.doc.path.as_deref().map(parent_segments))
                    .collect();
                let suffix = if mine.is_empty() {
                    String::new()
                } else {
                    let mut chosen = mine.join("/");
                    for depth in 1..=mine.len() {
                        let tail = &mine[mine.len() - depth..];
                        let unique = others
                            .iter()
                            .all(|o| o.len() < depth || &o[o.len() - depth..] != tail);
                        if unique {
                            chosen = tail.join("/");
                            break;
                        }
                    }
                    chosen
                };
                if suffix.is_empty() {
                    (d.id, base)
                } else {
                    (d.id, Cow::Owned(format!("{base} · {suffix}")))
                }
            })
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn tab_titles(&self) -> Vec<(DocId, String)> {
        self.tab_titles_cow()
            .into_iter()
            .map(|(id, title)| (id, title.into_owned()))
            .collect()
    }

    fn focus_active(&self, tx: &mut Tx) {
        if let Some(doc) = self.active_doc() {
            doc.editor.focus(tx);
        }
    }

    fn changed(&mut self, tx: &mut Tx) {
        self.pending = None;
        self.recovery.dismiss_offers();
        let Some(id) = self.active else {
            return;
        };
        let dirty = if let Some(doc) = self.doc_by_id_mut(id) {
            doc.pristine_initial = false;
            doc.dirty()
        } else {
            return;
        };
        if !dirty {
            self.cleanup_doc(id);
        } else if let Some(due) = self.recovery.schedule(id, tx.clock()) {
            tx.wake_at_key(rune::WakeKey::new(1), due);
        }
    }

    fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        let mut updated_view = self.poll_navigation(now, tx);
        updated_view |= self.poll_session(now, tx);
        updated_view |= self.poll_files(now, tx);
        updated_view |= self.poll_drag_expand(now, tx);
        for id in self.recovery.due_ids(now) {
            let res = if let Some(doc) = self.docs.iter().find(|d| d.id == id) {
                self.recovery.write(id, &doc.doc, doc.editor.source())
            } else {
                self.recovery.clear(id)
            };
            if let Err(e) = res {
                self.error = Some(format!("Draft update failed · {e}. Save your edits now."));
                updated_view = true;
            }
        }
        if let Some(next) = self.recovery.next_due() {
            tx.wake_at_key(rune::WakeKey::new(1), next);
        }
        updated_view
    }

    fn cleanup_doc(&mut self, id: DocId) -> bool {
        if let Err(e) = self.recovery.clear(id) {
            self.error = Some(format!(
                "Draft cleanup failed · {e}. An old copy may reappear."
            ));
            return false;
        }
        true
    }

    fn cleanup_all(&mut self) -> bool {
        if let Err(e) = self.recovery.clear_all() {
            self.error = Some(format!(
                "Draft cleanup failed · {e}. An old copy may reappear."
            ));
            return false;
        }
        true
    }

    fn can_reuse_pristine_initial(&self) -> bool {
        self.docs.len() == 1
            && self.docs[0].pristine_initial
            && !self.docs[0].dirty()
            && self.docs[0].doc.path.is_none()
            && self.docs[0].editor.is_empty()
    }

    fn recover_one(&mut self, tx: &mut Tx) {
        if self.picking || !self.recovery.has_offers() {
            return;
        }
        let matching = self
            .recovery
            .current_offer()
            .and_then(|d| d.doc.path.as_deref())
            .and_then(|p| self.find_by_path(p))
            .filter(|id| self.doc_by_id(*id).is_some_and(|d| !d.dirty()));
        let reuse = matching.or_else(|| self.can_reuse_pristine_initial().then(|| self.docs[0].id));
        let id = reuse.unwrap_or_else(|| self.alloc_id());
        let Some((mut doc, text)) = self.recovery.accept_first(id) else {
            return;
        };
        let mut warning = None;
        if let Some(p) = doc.path.clone() {
            if self.find_other_by_path(id, &p).is_some() {
                doc.clear_saved();
                warning = Some(
                    "Recovered draft was already open in another tab. Opened as Untitled.".into(),
                );
            } else if !doc.unchanged(&p) {
                warning = Some(
                    "Original changed or unavailable. Recovered edits are unsaved. Use Save As with a new name.".into(),
                );
            }
        }
        if let Some(slot) = self.doc_by_id_mut(id) {
            let selection = slot.editor.selection();
            let scroll = slot.scroll.get();
            slot.external = warning.is_some();
            slot.doc = doc;
            slot.editor.replace_document(text, HistoryMode::Reset);
            slot.restore_position(selection.anchor, selection.focus, scroll);
            slot.pristine_initial = false;
        } else {
            let mut open = OpenDocument::new(id, "", doc, self.mode, false);
            open.editor.replace_document(text, HistoryMode::Reset);
            self.docs.push(open);
        }
        self.active = Some(id);
        self.pending = None;
        self.error = warning;
        let (x, y) = self.active_doc().unwrap().scroll.get();
        tx.scroll_to_instant_f64("page", x, y);
        crate::view::reveal_tab(id, tx);
        self.focus_active(tx);
    }

    fn recover_all(&mut self, tx: &mut Tx) {
        if self.picking {
            return;
        }
        let mut warnings = Vec::new();
        while self.recovery.has_offers() {
            self.recover_one(tx);
            if let Some(w) = self.error.take() {
                warnings.push(w);
            }
        }
        if !warnings.is_empty() {
            self.error = Some(warnings.join(" · "));
        }
    }

    fn forget(&mut self, tx: &mut Tx) {
        if self.recovery.has_offers()
            && let Err(e) = self.recovery.reject_first()
        {
            self.error = Some(format!("Draft recovery · {e}"));
        }
        self.focus_active(tx);
    }

    fn push_error(&mut self, msg: String) {
        match &mut self.error {
            Some(existing) if !existing.is_empty() => {
                existing.push_str(" · ");
                existing.push_str(&msg);
            }
            _ => self.error = Some(msg),
        }
    }

    fn load_themes(&mut self) {
        let (themes, warnings) = self.config.themes();
        self.themes = themes;
        self.refresh_settings_preview();
        for warning in warnings {
            self.push_error(warning);
        }
    }

    fn clear_inline(&mut self) {
        self.explorer.inline = None;
        self.explorer.input.focused = false;
    }

    fn clear_drag(&mut self) {
        self.explorer.dragging = None;
        self.explorer.drop_target = None;
        self.explorer.drag_expand = None;
    }

    fn poll_drag_expand(&mut self, now: f64, tx: &mut Tx) -> bool {
        let Some((rel, due)) = self.explorer.drag_expand.clone() else {
            return false;
        };
        if self.explorer.dragging.is_none() || self.workspace.is_none() {
            self.explorer.drag_expand = None;
            return false;
        }
        if now < due {
            tx.wake_at_key(rune::WakeKey::new(5), due);
            return false;
        }
        self.explorer.drag_expand = None;
        if let Some(ws) = &mut self.workspace
            && ws
                .find_entry(&rel)
                .is_some_and(|e| e.is_dir && !ws.is_expanded(&rel))
        {
            ws.expand(&rel);
            return true;
        }
        false
    }

    fn drag_payload_for(&self, rel: &Path) -> Option<rune::DragPayload> {
        if self.explorer.inline.is_some()
            || self.pending.is_some()
            || self.menu.is_some()
            || self.picking
        {
            return None;
        }
        let entry = self.workspace.as_ref()?.find_entry(rel)?;
        Some(rune::DragPayload::new(DragEntry {
            rel: entry.rel.clone(),
            name: entry.name.clone(),
            is_dir: entry.is_dir,
        }))
    }

    fn can_drop_entry(&self, payload: &rune::DragPayload, dest_dir: &Path) -> bool {
        let Some(entry) = payload.downcast_ref::<DragEntry>() else {
            return false;
        };
        self.workspace
            .as_ref()
            .is_some_and(|ws| ws.can_accept_drop(&entry.rel, entry.is_dir, dest_dir))
    }

    fn on_drag_start(&mut self, payload: &rune::DragPayload, _tx: &mut Tx) {
        self.clear_inline();
        self.menu = None;
        self.explorer.dragging = payload.downcast_ref::<DragEntry>().map(|e| e.rel.clone());
        self.explorer.drop_target = None;
        self.explorer.drag_expand = None;
    }

    fn on_drag_end(&mut self, _outcome: rune::PayloadDragOutcome, _tx: &mut Tx) {
        self.clear_drag();
    }

    fn on_drag_hover(&mut self, dest_dir: PathBuf, hover: &rune::PayloadHover, tx: &mut Tx) {
        if hover.left() {
            if self.explorer.drop_target.as_ref() == Some(&dest_dir) {
                self.explorer.drop_target = None;
            }
            if self
                .explorer
                .drag_expand
                .as_ref()
                .is_some_and(|(p, _)| p == &dest_dir)
            {
                self.explorer.drag_expand = None;
            }
            return;
        }
        if !self.can_drop_entry(hover.payload(), &dest_dir) {
            self.explorer.drop_target = None;
            self.explorer.drag_expand = None;
            return;
        }
        self.explorer.drop_target = Some(dest_dir.clone());
        let collapsed_dir = !dest_dir.as_os_str().is_empty()
            && self.workspace.as_ref().is_some_and(|ws| {
                ws.find_entry(&dest_dir)
                    .is_some_and(|e| e.is_dir && !ws.is_expanded(&dest_dir))
            });
        if collapsed_dir {
            if self
                .explorer
                .drag_expand
                .as_ref()
                .is_none_or(|(p, _)| p != &dest_dir)
            {
                let due = tx.clock() + 0.55;
                self.explorer.drag_expand = Some((dest_dir, due));
                tx.wake_at_key(rune::WakeKey::new(5), due);
            }
        } else {
            self.explorer.drag_expand = None;
        }
    }

    fn on_drag_drop(&mut self, payload: &rune::DragPayload, dest_dir: PathBuf, tx: &mut Tx) {
        self.clear_drag();
        let Some(entry) = payload.downcast_ref::<DragEntry>() else {
            return;
        };
        if !self.can_drop_entry(payload, &dest_dir) {
            return;
        }
        let dest_str = dest_dir.to_string_lossy().into_owned();
        self.request_move_entry(entry.rel.clone(), &dest_str, tx);
    }

    fn request_move_entry(&mut self, source: PathBuf, raw_dest_dir: &str, tx: &mut Tx) {
        let plan = {
            let Some(ws) = &self.workspace else {
                return;
            };
            match ws.inspect_move(&source, raw_dest_dir) {
                Ok(plan) => plan,
                Err(e) => {
                    self.error = Some(e);
                    return;
                }
            }
        };
        if plan.non_empty_dir {
            self.open_pending(
                Action::MoveEntry {
                    source: plan.src_rel,
                    dest_dir: plan.dest_dir_rel,
                },
                tx,
            );
        } else {
            self.execute_move_entry(plan.src_rel, plan.dest_dir_rel, false, tx);
        }
    }

    fn execute_move_entry(
        &mut self,
        source: PathBuf,
        dest_dir: PathBuf,
        confirmed: bool,
        tx: &mut Tx,
    ) {
        let dest_str = dest_dir.to_string_lossy().into_owned();
        // Revalidate source, destination, and confirmation conditions immediately before moving.
        let plan = {
            let Some(ws) = &self.workspace else {
                return;
            };
            match ws.inspect_move(&source, &dest_str) {
                Ok(plan) => plan,
                Err(e) => {
                    self.error = Some(e);
                    self.focus_active(tx);
                    return;
                }
            }
        };
        if !confirmed && plan.non_empty_dir {
            self.open_pending(
                Action::MoveEntry {
                    source: plan.src_rel,
                    dest_dir: plan.dest_dir_rel,
                },
                tx,
            );
            return;
        }
        let res = {
            let Some(ws) = &mut self.workspace else {
                return;
            };
            ws.move_entry(&plan.src_rel, &dest_str)
        };
        match res {
            Ok((old_abs, new_abs, new_rel, warning)) => {
                self.remap_open_documents(&old_abs, &new_abs, tx);
                self.explorer.selected = Some(new_rel);
                self.error = warning;
                self.reset_watches();
                self.invalidate_search(tx);
            }
            Err(e) => self.error = Some(e),
        }
        self.focus_active(tx);
    }

    fn dismiss_inline_rename(&mut self) -> bool {
        if matches!(self.explorer.inline, Some(InlineOp::Rename { .. })) {
            self.clear_inline();
            true
        } else {
            false
        }
    }

    fn apply_effective_config(&mut self, update_sidebar: bool) {
        self.load_themes();
        let eff = self.config.effective();
        self.dark = eff.theme.to_dark_override();
        self.mode = eff.mode.to_mode();
        for doc in &mut self.docs {
            doc.editor.set_mode(self.mode);
        }
        if update_sidebar {
            self.explorer.visible = self.workspace.is_some() && eff.sidebar_visible;
            if !self.explorer.visible {
                self.clear_inline();
                self.clear_drag();
            }
        }
    }

    fn set_dark(&mut self, dark: Option<bool>, tx: &mut Tx) {
        tx.instant();
        let dismissed = self.dismiss_inline_rename();
        self.dark = dark;
        if let (Some(doc), Some(dark)) = (self.active_doc(), dark) {
            doc.editor
                .follow_caret_with_theme(tx, self.themes[dark as usize]);
        }
        if dismissed {
            self.focus_active(tx);
        }
        let pref = ThemePreference::from_dark_override(dark);
        if let Err(e) = self
            .config
            .update_preference(self.workspace.is_some(), |layer| layer.theme = Some(pref))
        {
            self.error = Some(e);
        }
    }

    fn set_mode(&mut self, mode: Mode, tx: &mut Tx) {
        tx.instant();
        let dismissed = self.dismiss_inline_rename();
        self.mode = mode;
        let active_id = self.active;
        for doc in &mut self.docs {
            if Some(doc.id) == active_id {
                doc.editor.set_mode_and_follow(mode, tx);
            } else {
                doc.editor.set_mode(mode);
            }
        }
        if dismissed {
            self.focus_active(tx);
        }
        let pref = ModePreference::from_mode(mode);
        if let Err(e) = self
            .config
            .update_preference(self.workspace.is_some(), |layer| layer.mode = Some(pref))
        {
            self.error = Some(e);
        }
    }

    fn toggle_mode(&mut self, tx: &mut Tx) {
        let next = if self.mode == Mode::Source {
            Mode::Hybrid
        } else {
            Mode::Source
        };
        self.set_mode(next, tx);
    }

    fn toggle_sidebar(&mut self, tx: &mut Tx) {
        tx.animated();
        self.explorer.visible = !self.explorer.visible;
        if !self.explorer.visible {
            self.clear_inline();
            self.clear_drag();
            self.focus_active(tx);
        }
        if self.workspace.is_some() {
            let visible = self.explorer.visible;
            if let Err(e) = self
                .config
                .update_preference(true, |layer| layer.sidebar_visible = Some(visible))
            {
                self.error = Some(e);
            }
        }
    }

    fn sync_explorer_selection_for(&mut self, id: DocId) {
        if let Some(ws) = &mut self.workspace
            && let Some(path) = self
                .docs
                .iter()
                .find(|d| d.id == id)
                .and_then(|d| d.doc.path.clone())
            && let Some(rel) = ws.relative_path(&path)
        {
            ws.expand_ancestors(&rel);
            self.explorer.selected = Some(rel);
        }
    }

    fn activate_doc(&mut self, id: DocId, tx: &mut Tx) {
        if !self.docs.iter().any(|d| d.id == id) {
            return;
        }
        if matches!(self.pending, Some(Action::Quit)) {
            tx.cancel_quit();
        }
        if self.active != Some(id) {
            if let Some(prev) = self.active_doc_mut() {
                prev.editor.blur();
            }
            tx.blur();
        }
        self.pending = None;
        self.explorer.inline = None;
        self.explorer.input.focused = false;
        self.active = Some(id);
        if let Some(next) = self.doc_by_id_mut(id) {
            next.editor.blur();
        }
        let (sx, sy) = self
            .doc_by_id(id)
            .map(|d| d.scroll.get())
            .unwrap_or((0., 0.));
        tx.scroll_to_instant_f64("page", sx, sy);
        crate::view::reveal_tab(id, tx);
        self.sync_explorer_selection_for(id);
        self.focus_active(tx);
    }

    fn cycle_tab(&mut self, delta: isize, tx: &mut Tx) {
        if self.docs.len() <= 1 {
            return;
        }
        let cur = self
            .active
            .and_then(|id| self.docs.iter().position(|d| d.id == id))
            .unwrap_or(0);
        let next = (cur as isize + delta).rem_euclid(self.docs.len() as isize) as usize;
        let next_id = self.docs[next].id;
        self.activate_doc(next_id, tx);
    }

    fn new_tab(&mut self, tx: &mut Tx) -> DocId {
        if self.picking {
            return self.active.unwrap_or(DocId(0));
        }
        if matches!(self.pending, Some(Action::Quit)) {
            tx.cancel_quit();
        }
        self.pending = None;
        self.error = None;
        self.explorer.inline = None;
        self.explorer.input.focused = false;
        if let Some(prev) = self.active_doc_mut() {
            prev.editor.blur();
        }
        tx.blur();
        let id = self.alloc_id();
        self.docs.push(OpenDocument::new(
            id,
            "",
            Document::default(),
            self.mode,
            false,
        ));
        self.active = Some(id);
        tx.scroll_to_instant_f64("page", 0., 0.);
        crate::view::reveal_tab(id, tx);
        self.focus_active(tx);
        id
    }

    fn open_file(&mut self, path: PathBuf, tx: Option<&mut Tx>) -> bool {
        if let Some(existing_id) = self.find_by_path(&path) {
            self.error = None;
            if let Some(tx) = tx {
                self.activate_doc(existing_id, tx);
            } else {
                self.active = Some(existing_id);
                self.sync_explorer_selection_for(existing_id);
            }
            return true;
        }
        let doc = match Document::open(path.clone()) {
            Ok(doc) => doc,
            Err(e) => {
                self.error = Some(format!("Cannot open {} · {e}", path.display()));
                return false;
            }
        };
        self.install_document(doc, tx);
        true
    }

    fn install_document(&mut self, doc: Document, mut tx: Option<&mut Tx>) {
        let reuse = self.can_reuse_pristine_initial();
        if !reuse {
            if let Some(prev) = self.active_doc_mut() {
                prev.editor.blur();
            }
            if let Some(tx) = tx.as_deref_mut() {
                tx.blur();
            }
        }
        let id = if reuse {
            let slot = &mut self.docs[0];
            slot.editor
                .replace_document(doc.saved.clone(), HistoryMode::Reset);
            slot.doc = doc;
            slot.scroll.set((0., 0.));
            slot.pristine_initial = false;
            slot.id
        } else {
            let id = self.alloc_id();
            let source = doc.saved.clone();
            self.docs
                .push(OpenDocument::new(id, source, doc, self.mode, false));
            id
        };
        self.active = Some(id);
        self.pending = None;
        self.error = None;
        self.sync_explorer_selection_for(id);
        if let Some(tx) = tx {
            tx.scroll_to_instant_f64("page", 0., 0.);
            crate::view::reveal_tab(id, tx);
            self.focus_active(tx);
        }
    }

    fn open_pending(&mut self, action: Action, tx: &mut Tx) {
        if self.pending.is_none() {
            self.pending_focus = tx
                .focused()
                .filter(|k| *k != "explorer-input")
                .map(str::to_owned);
        }
        let default_key = match &action {
            Action::CloseTab(_) => "save-close",
            _ => "cancel",
        };
        self.pending = Some(action);
        self.error = None;
        tx.animated();
        tx.focus_when_shown(default_key, false);
    }

    fn restore_pending_focus(&mut self, tx: &mut Tx) {
        if let Some(key) = self.pending_focus.take()
            && key == "explorer-tree"
            && self.explorer.visible
            && self.workspace.is_some()
        {
            tx.focus(key, false);
            return;
        }
        self.focus_active(tx);
    }

    fn request_close_tab(&mut self, id: DocId, tx: &mut Tx) {
        self.clear_inline();
        let Some(doc) = self.doc_by_id(id) else {
            return;
        };
        if doc.dirty() {
            self.activate_doc(id, tx);
            self.open_pending(Action::CloseTab(id), tx);
        } else {
            self.force_close_tab(id, tx);
        }
    }

    fn request_close_active_tab(&mut self, tx: &mut Tx) {
        if let Some(id) = self.active {
            self.request_close_tab(id, tx);
        }
    }

    fn force_close_tab(&mut self, id: DocId, tx: &mut Tx) {
        let Some(idx) = self.docs.iter().position(|d| d.id == id) else {
            return;
        };
        if !self.cleanup_doc(id) {
            return;
        }
        // Closing the last or an inactive tab has no subsequent reveal.
        tx.instant();
        let was_active = self.active == Some(id);
        self.docs.remove(idx);
        self.pending = None;
        if was_active {
            if self.docs.is_empty() {
                self.active = None;
            } else {
                let next_idx = idx.min(self.docs.len() - 1);
                let next_id = self.docs[next_idx].id;
                self.activate_doc(next_id, tx);
            }
        }
    }

    fn save_and_close_pending(&mut self, tx: &mut Tx) {
        self.pending_focus = None;
        let Some(Action::CloseTab(id)) = self.pending.take() else {
            return;
        };
        let Some(path_opt) = self.doc_by_id(id).map(|d| d.doc.path.clone()) else {
            return;
        };
        if let Some(path) = path_opt {
            if self.save_doc_to(id, path) {
                self.force_close_tab(id, tx);
            }
        } else {
            self.active = Some(id);
            self.close_after_save = Some(id);
            self.pick(true, tx);
        }
    }

    fn open_workspace_now(&mut self, dir: PathBuf, close_docs: bool, persist_state: bool) -> bool {
        let (ws, scan_warn) = match Workspace::open(dir) {
            Ok(pair) => pair,
            Err(e) => {
                self.error = Some(e);
                return false;
            }
        };
        self.error = None;
        self.flush_session();
        let flush_warning = self.error.take();
        if close_docs {
            if !self.cleanup_all() {
                return false;
            }
            self.docs.clear();
            let id = self.alloc_id();
            self.docs.push(OpenDocument::new(
                id,
                "",
                Document::default(),
                self.mode,
                true,
            ));
            self.active = Some(id);
        }
        let cfg_warn = self.config.load_workspace(ws.root());
        let state_warn = if persist_state {
            self.config.save_last_workspace(Some(ws.root())).err()
        } else {
            None
        };
        self.nav.close();
        self.workspace = Some(ws);
        self.clear_inline();
        self.clear_drag();
        self.clear_settings_error();
        self.explorer.selected = None;
        self.error = None;
        self.apply_effective_config(true);
        for w in [flush_warning, scan_warn, cfg_warn, state_warn]
            .into_iter()
            .flatten()
        {
            self.push_error(w);
        }
        self.start_session(true);
        self.watcher = Default::default();
        self.reset_watches();
        true
    }

    fn close_workspace_now(&mut self, persist_state: bool, tx: Option<&mut Tx>) {
        self.error = None;
        self.flush_session();
        let ws_doc_ids: Vec<DocId> = self
            .workspace
            .as_ref()
            .map(|ws| {
                self.docs
                    .iter()
                    .filter(|d| d.doc.path.as_deref().is_some_and(|p| ws.contains_path(p)))
                    .map(|d| d.id)
                    .collect()
            })
            .unwrap_or_default();
        for &id in &ws_doc_ids {
            if !self.cleanup_doc(id) {
                return;
            }
        }
        let active_removed = self.active.is_some_and(|a| ws_doc_ids.contains(&a));
        let prev_active_idx = self
            .active
            .and_then(|a| self.docs.iter().position(|d| d.id == a))
            .unwrap_or(0);
        self.docs.retain(|d| !ws_doc_ids.contains(&d.id));
        if active_removed {
            if self.docs.is_empty() {
                self.active = None;
            } else {
                let next_idx = prev_active_idx.min(self.docs.len() - 1);
                let next_id = self.docs[next_idx].id;
                if let Some(tx) = tx {
                    self.activate_doc(next_id, tx);
                } else {
                    self.active = Some(next_id);
                }
            }
        }
        self.nav.close();
        self.workspace = None;
        self.clear_inline();
        self.clear_drag();
        self.clear_settings_error();
        self.explorer.selected = None;
        self.explorer.visible = false;
        self.config.clear_workspace();
        self.apply_effective_config(false);
        self.start_session(false);
        self.watcher = Default::default();
        self.reset_watches();
        if persist_state && let Err(e) = self.config.save_last_workspace(None) {
            self.error = Some(e);
        }
    }

    fn refresh_workspace(&mut self) {
        let Some(ws) = &mut self.workspace else {
            return;
        };
        match ws.refresh() {
            Ok(warn) => {
                if let Some(sel) = &self.explorer.selected
                    && ws.find_entry(sel).is_none()
                {
                    self.explorer.selected = None;
                }
                if let Some(inline) = &self.explorer.inline {
                    let target = match inline {
                        InlineOp::Rename { target, .. } | InlineOp::Move { target, .. } => target,
                    };
                    if ws.find_entry(target).is_none() {
                        self.explorer.inline = None;
                        self.explorer.input.focused = false;
                    }
                }
                if let Some(drag) = &self.explorer.dragging
                    && ws.find_entry(drag).is_none()
                {
                    self.explorer.dragging = None;
                    self.explorer.drop_target = None;
                    self.explorer.drag_expand = None;
                }
                if let Some(target) = &self.explorer.drop_target
                    && !target.as_os_str().is_empty()
                    && ws.find_entry(target).is_none()
                {
                    self.explorer.drop_target = None;
                    self.explorer.drag_expand = None;
                }
                self.error = warn;
            }
            Err(e) => self.error = Some(e),
        }
    }

    fn request(&mut self, action: Action, tx: &mut Tx) {
        self.menu = None;
        self.nav.close();
        self.recovery.dismiss_offers();
        self.clear_inline();
        self.error = None;
        let needs_confirm = match &action {
            Action::CloseTab(id) => self.doc_by_id(*id).is_some_and(OpenDocument::dirty),
            Action::OpenWorkspace(_) => self.any_dirty(),
            Action::CloseWorkspace => self.dirty_workspace_count() > 0,
            Action::DeleteEntry(_) | Action::MoveEntry { .. } => true,
            Action::Quit => self.any_dirty(),
        };
        if needs_confirm {
            self.open_pending(action, tx);
        } else {
            self.pending = Some(action);
            self.confirm_pending(tx);
        }
    }

    fn confirm_pending(&mut self, tx: &mut Tx) {
        self.pending_focus = None;
        let Some(action) = self.pending.take() else {
            return;
        };
        match action {
            Action::Quit => {
                self.flush_session();
                if self.cleanup_all() {
                    tx.quit();
                }
            }
            Action::CloseTab(id) => {
                self.force_close_tab(id, tx);
            }
            Action::OpenWorkspace(dir) => {
                if self.open_workspace_now(dir, true, true) {
                    tx.scroll_to_instant_f64("page", 0., 0.);
                    self.focus_active(tx);
                }
            }
            Action::CloseWorkspace => {
                self.close_workspace_now(true, Some(tx));
                self.focus_active(tx);
            }
            Action::DeleteEntry(rel) => {
                self.delete_entry_confirmed(rel, tx);
            }
            Action::MoveEntry { source, dest_dir } => {
                self.execute_move_entry(source, dest_dir, true, tx);
            }
        }
    }

    fn delete_entry_confirmed(&mut self, rel: PathBuf, tx: &mut Tx) {
        let (deleted_abs, durability_warning) = {
            let Some(ws) = &mut self.workspace else {
                return;
            };
            match ws.delete_entry(&rel) {
                Ok(res) => res,
                Err(e) => {
                    self.error = Some(e);
                    self.focus_active(tx);
                    return;
                }
            }
        };
        if let Some(w) = durability_warning {
            self.push_error(w);
        }
        if self
            .explorer
            .selected
            .as_ref()
            .is_some_and(|s| s == &rel || s.starts_with(&rel))
        {
            self.explorer.selected = None;
        }
        let affected: Vec<(DocId, bool)> = self
            .docs
            .iter()
            .filter(|d| {
                d.doc
                    .path
                    .as_deref()
                    .is_some_and(|p| workspace::path_affected_by_delete(p, &deleted_abs))
            })
            .map(|d| (d.id, d.dirty()))
            .collect();

        let mut close_ids = Vec::new();
        for (id, is_dirty) in affected {
            if is_dirty {
                if let Some(d) = self.doc_by_id_mut(id) {
                    d.external = false;
                    d.doc.clear_saved();
                }
                if let Some(due) = self.recovery.schedule(id, tx.clock()) {
                    tx.wake_at_key(rune::WakeKey::new(1), due);
                }
            } else {
                close_ids.push(id);
            }
        }
        for id in close_ids {
            self.force_close_tab(id, tx);
        }
        self.error = None;
        self.focus_active(tx);
    }

    fn save_doc_to(&mut self, id: DocId, path: PathBuf) -> bool {
        self.pending = None;
        self.error = None;
        if self.find_other_by_path(id, &path).is_some() {
            self.error = Some(format!(
                "Cannot save {} · File is already open in another tab. Choose a different name.",
                path.display()
            ));
            return false;
        }
        let Some(idx) = self.docs.iter().position(|d| d.id == id) else {
            return false;
        };
        let save_res = {
            let open = &mut self.docs[idx];
            open.doc.save(path.clone(), open.editor.source())
        };
        match save_res {
            Ok(()) => {
                self.docs[idx].external = false;
                self.docs[idx].pristine_initial = false;
                self.cleanup_doc(id);
                if let Some(ws) = &mut self.workspace
                    && let Some(rel) = ws.relative_path(&path)
                {
                    ws.expand_ancestors(&rel);
                    let _ = ws.refresh();
                    self.explorer.selected = Some(rel);
                }
                true
            }
            Err(e) => {
                let status = if !self.docs[idx].dirty() {
                    "No unsaved changes from baseline.".to_owned()
                } else {
                    match self.recovery.write(
                        id,
                        &self.docs[idx].doc,
                        self.docs[idx].editor.source(),
                    ) {
                        Ok(()) => "Unsaved. Recovery copy updated.".to_owned(),
                        Err(reason) => {
                            format!("Unsaved. No confirmed current recovery copy · {reason}.")
                        }
                    }
                };
                self.error = Some(format!(
                    "Cannot save {} · {e}. {status} Check the file and Save As a new name.",
                    path.display()
                ));
                false
            }
        }
    }

    fn pick(&mut self, save: bool, tx: &mut Tx) {
        if self.picking {
            return;
        }
        let target_id = if save {
            let Some(id) = self.active else {
                return;
            };
            Some(id)
        } else {
            None
        };
        self.recovery.dismiss_offers();
        self.picking = true;
        self.pending = None;
        let directory = self
            .active_doc()
            .and_then(|d| d.doc.path.as_ref())
            .and_then(|p| p.parent())
            .filter(|p| p.is_absolute())
            .map(Path::to_path_buf)
            .or_else(|| self.workspace.as_ref().map(|w| w.root().to_path_buf()));
        let options = FileDialogOptions {
            title: if save { "Save As" } else { "Open Markdown" }.into(),
            directory,
            file_name: save.then(|| "Untitled.md".into()),
            ..Default::default()
        }
        .filter("Markdown", &["md", "markdown", "mdown"])
        .filter("All files", &["*"]);
        let answer = move |s: &mut App, result: rune::FileDialogResult, tx: &mut Tx| {
            s.picking = false;
            let close_target = s.close_after_save.take();
            match result {
                Ok(Some(p)) if save => {
                    if let Some(id) = target_id
                        && s.save_doc_to(id, p)
                        && close_target == Some(id)
                    {
                        s.force_close_tab(id, tx);
                        return;
                    }
                }
                Ok(Some(p)) => {
                    s.open_file(p, Some(tx));
                    return;
                }
                Ok(None) => (),
                Err(e) => s.error = Some(format!("File dialog unavailable · {e}")),
            }
            s.focus_active(tx);
        };
        if save {
            tx.save_file(options, answer);
        } else {
            tx.open_file(options, answer);
        }
    }

    fn pick_workspace(&mut self, tx: &mut Tx) {
        if self.picking {
            return;
        }
        self.recovery.dismiss_offers();
        self.picking = true;
        self.pending = None;
        let directory = self
            .workspace
            .as_ref()
            .and_then(|w| w.root().parent().map(Path::to_path_buf));
        let options = FileDialogOptions {
            title: "Open Workspace Folder".into(),
            directory,
            ..Default::default()
        };
        tx.open_folder(
            options,
            |s: &mut App, result: rune::FileDialogResult, tx: &mut Tx| {
                s.picking = false;
                match result {
                    Ok(Some(dir)) => s.request(Action::OpenWorkspace(dir), tx),
                    Ok(None) => s.focus_active(tx),
                    Err(e) => {
                        s.error = Some(format!("Folder dialog unavailable · {e}"));
                        s.focus_active(tx);
                    }
                }
            },
        );
    }

    fn save(&mut self, tx: &mut Tx) {
        let Some(id) = self.active else {
            return;
        };
        if let Some(path) = self.doc_by_id(id).and_then(|d| d.doc.path.clone()) {
            self.save_doc_to(id, path);
        } else {
            self.pick(true, tx);
        }
    }

    fn search(&mut self, tx: &mut Tx) {
        tx.animated();
        if self.active.is_none() {
            return;
        }
        self.pending = None;
        self.explorer.inline = None;
        self.explorer.input.focused = false;
        if let Some(doc) = self.active_doc_mut() {
            doc.editor.open_search(tx);
        }
    }

    fn start_create_file(&mut self, tx: &mut Tx) {
        self.create_entry(false, tx);
    }

    fn start_create_dir(&mut self, tx: &mut Tx) {
        self.create_entry(true, tx);
    }

    fn create_entry(&mut self, folder: bool, tx: &mut Tx) {
        if self.pending.is_some() || self.picking {
            return;
        }
        self.clear_inline();
        let Some(ws) = &self.workspace else { return };
        let parent = self.selected_parent_dir(ws);
        let ws = self.workspace.as_mut().unwrap();
        match ws.create_untitled(&parent, folder) {
            Ok((rel, warning)) => {
                let path = ws.abs_path(&rel);
                self.explorer.selected = Some(rel);
                if folder {
                    self.start_rename_selected(tx);
                } else {
                    self.open_file(path, Some(tx));
                }
                if let Some(w) = warning {
                    self.push_error(w);
                }
            }
            Err(e) => self.error = Some(e),
        }
    }

    fn start_rename_selected(&mut self, tx: &mut Tx) {
        let Some(ws) = &self.workspace else {
            return;
        };
        let Some(sel) = self.explorer.selected.clone() else {
            return;
        };
        let Some(entry) = ws.find_entry(&sel) else {
            return;
        };
        let name = entry.name.clone();
        let is_dir = entry.is_dir;
        self.workspace.as_mut().unwrap().expand_ancestors(&sel);
        self.start_inline(
            InlineOp::Rename {
                target: sel,
                is_dir,
            },
            &name,
            tx,
        );
    }

    fn start_move_selected(&mut self, tx: &mut Tx) {
        let Some(ws) = &self.workspace else {
            return;
        };
        let Some(sel) = self.explorer.selected.clone() else {
            return;
        };
        let Some(entry) = ws.find_entry(&sel) else {
            return;
        };
        let parent = sel
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let is_dir = entry.is_dir;
        self.start_inline(
            InlineOp::Move {
                target: sel,
                is_dir,
            },
            &parent,
            tx,
        );
    }

    fn request_delete_selected(&mut self, tx: &mut Tx) {
        let Some(sel) = self.explorer.selected.clone() else {
            return;
        };
        self.request(Action::DeleteEntry(sel), tx);
    }

    fn selected_parent_dir(&self, ws: &Workspace) -> PathBuf {
        let Some(sel) = &self.explorer.selected else {
            return PathBuf::new();
        };
        match ws.find_entry(sel) {
            Some(entry) if entry.is_dir => entry.rel.clone(),
            Some(_) => sel.parent().map(Path::to_path_buf).unwrap_or_default(),
            None => PathBuf::new(),
        }
    }

    fn start_inline(&mut self, op: InlineOp, initial: &str, tx: &mut Tx) {
        self.pending = None;
        self.error = None;
        self.explorer.visible = true;
        let end = if matches!(op, InlineOp::Rename { is_dir: false, .. }) {
            initial.rfind('.').unwrap_or(initial.len())
        } else {
            initial.len()
        };
        self.explorer.inline = Some(op);
        self.explorer.input.replace_text(initial);
        self.explorer.input.set_selection(0, end);
        tx.focus_when_shown("explorer-input", false);
        tx.scroll_center_unless_visible_in_instant("explorer-scroll", "explorer-input");
    }

    fn cancel_inline(&mut self, tx: &mut Tx) {
        self.explorer.inline = None;
        self.explorer.input.focused = false;
        self.focus_active(tx);
    }

    fn commit_inline(&mut self, tx: &mut Tx) {
        let Some(op) = self.explorer.inline.take() else {
            return;
        };
        let raw = self.explorer.input.text.clone();
        self.explorer.input.focused = false;
        if self.workspace.is_none() {
            return;
        }
        match op {
            InlineOp::Rename { ref target, .. } if target.file_name() == Some(raw.as_ref()) => {
                self.focus_active(tx);
            }
            InlineOp::Rename { target, .. } => {
                let res = {
                    let Some(ws) = &mut self.workspace else {
                        return;
                    };
                    ws.rename_entry(&target, &raw)
                };
                match res {
                    Ok((old_abs, new_abs, new_rel, warning)) => {
                        self.remap_open_documents(&old_abs, &new_abs, tx);
                        self.explorer.selected = Some(new_rel);
                        self.error = warning;
                    }
                    Err(e) => self.error = Some(e),
                }
                self.focus_active(tx);
            }
            InlineOp::Move { target, .. } => {
                self.request_move_entry(target, &raw, tx);
            }
        }
    }

    fn remap_open_documents(&mut self, old_abs: &Path, new_abs: &Path, tx: &mut Tx) {
        let mut rescheduled = false;
        for open in &mut self.docs {
            if let Some(doc_path) = open.doc.path.clone()
                && let Some(updated) = workspace::remap_path_after_move(&doc_path, old_abs, new_abs)
            {
                open.doc.path = Some(updated);
                if open.dirty() && self.recovery.schedule(open.id, tx.clock()).is_some() {
                    rescheduled = true;
                }
            }
        }
        if rescheduled && let Some(due) = self.recovery.next_due() {
            tx.wake_at_key(rune::WakeKey::new(1), due);
        }
    }

    fn activate_row(&mut self, rel: PathBuf, tx: &mut Tx) {
        self.clear_inline();
        let Some(ws) = &mut self.workspace else {
            return;
        };
        let Some(entry) = ws.find_entry(&rel) else {
            return;
        };
        let is_dir = entry.is_dir;
        self.explorer.selected = Some(rel.clone());
        if is_dir {
            ws.toggle_dir(&rel);
            tx.focus("explorer-tree", false);
        } else {
            let abs = ws.abs_path(&rel);
            self.open_file(abs, Some(tx));
        }
    }

    fn explorer_key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        let Some(ws) = &mut self.workspace else {
            return false;
        };
        let rows = ws.visible_rows();
        match event.key {
            Key::Down => {
                if rows.is_empty() {
                    return true;
                }
                let next = match &self.explorer.selected {
                    Some(sel) => rows
                        .iter()
                        .position(|r| &r.rel == sel)
                        .map_or(0, |i| (i + 1).min(rows.len() - 1)),
                    None => 0,
                };
                self.explorer.selected = Some(rows[next].rel.clone());
                tx.scroll_into_view_in("explorer-scroll", format!("tree-row-{next}"));
                true
            }
            Key::Up => {
                if rows.is_empty() {
                    return true;
                }
                let prev = match &self.explorer.selected {
                    Some(sel) => rows
                        .iter()
                        .position(|r| &r.rel == sel)
                        .map_or(0, |i| i.saturating_sub(1)),
                    None => rows.len() - 1,
                };
                self.explorer.selected = Some(rows[prev].rel.clone());
                tx.scroll_into_view_in("explorer-scroll", format!("tree-row-{prev}"));
                true
            }
            Key::Right => {
                let Some(sel) = self.explorer.selected.clone() else {
                    return true;
                };
                if let Some(entry) = ws.find_entry(&sel)
                    && entry.is_dir
                {
                    if !ws.is_expanded(&sel) {
                        ws.expand(&sel);
                    } else if let Some(first) = entry.children.first() {
                        self.explorer.selected = Some(first.rel.clone());
                    }
                }
                true
            }
            Key::Left => {
                let Some(sel) = self.explorer.selected.clone() else {
                    return true;
                };
                if ws.is_expanded(&sel) {
                    ws.collapse(&sel);
                } else if let Some(parent) = sel.parent().filter(|p| !p.as_os_str().is_empty()) {
                    self.explorer.selected = Some(parent.to_path_buf());
                }
                true
            }
            Key::Enter => {
                if let Some(sel) = self.explorer.selected.clone() {
                    self.activate_row(sel, tx);
                }
                true
            }
            Key::Function(2) => {
                self.start_rename_selected(tx);
                true
            }
            Key::Delete => {
                self.request_delete_selected(tx);
                true
            }
            _ => false,
        }
    }

    fn escape(&mut self, tx: &mut Tx) {
        if self.explorer.inline.is_some() {
            self.cancel_inline(tx);
            return;
        }
        if self.pending.take().is_some() {
            tx.animated();
            tx.cancel_quit();
            self.restore_pending_focus(tx);
            return;
        } else if self.error.take().is_none() {
            if self.recovery.has_offers() {
                self.recovery.dismiss_offers();
            } else if let Some(doc) = self.active_doc_mut()
                && doc.editor.search().is_open()
            {
                tx.animated();
                doc.editor.close_search(tx);
                return;
            }
        }
        self.focus_active(tx);
    }

    // Rune previews require a focused descendant. The empty shell and a
    // click on read-only preview text can leave the window without one.
    fn unfocused_shortcut(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        tx.focused().is_none()
            && (self.nav.panel.is_some()
                || matches!(
                    event.key,
                    Key::Command(_) | Key::Escape | Key::Function(5 | 6)
                )
                || platform::is_tab_cycle_shortcut(event))
            && self.key(event, tx)
    }

    fn pending_key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        if self.pending.is_none() {
            return false;
        }
        match &event.key {
            Key::Escape => {
                self.escape(tx);
                true
            }
            Key::Command('d')
                if event.mods.shift && !matches!(self.pending, Some(Action::MoveEntry { .. })) =>
            {
                self.confirm_pending(tx);
                true
            }
            Key::Tab | Key::Enter | Key::Left | Key::Right => false,
            Key::Text(s) if s == " " => false,
            Key::Command(_) | Key::Function(_) => true,
            _ => false,
        }
    }

    fn key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        if self.menu.is_some() {
            return false;
        }
        let active_composing = self
            .active_doc()
            .is_some_and(|d| d.editor.is_composing() || d.editor.search().is_composing());
        if active_composing || self.explorer.input.is_composing() {
            return false;
        }
        if self.explorer.inline.is_some() && self.explorer.input.focused {
            return match event.key {
                Key::Enter => {
                    self.commit_inline(tx);
                    true
                }
                Key::Escape => {
                    self.cancel_inline(tx);
                    true
                }
                _ => false,
            };
        }
        if self.pending.is_some() {
            return self.pending_key(event, tx);
        }
        if event.key == Key::Command(',') && !event.mods.shift {
            self.open_settings(tx);
            return true;
        }
        if self.nav.panel.is_some() {
            return self.navigation_key(event, tx);
        }
        let shift = event.mods.shift;
        if platform::is_tab_cycle_shortcut(event) {
            self.cycle_tab(if shift { -1 } else { 1 }, tx);
            return true;
        }
        match event.key {
            Key::Command('r') if !shift && self.recovery.has_offers() && self.error.is_none() => {
                self.recover_one(tx)
            }
            Key::Command('d') if shift && self.recovery.has_offers() && self.error.is_none() => {
                self.forget(tx)
            }
            Key::Command('n') if !shift && self.workspace.is_some() => self.start_create_file(tx),
            Key::Function(2) if self.workspace.is_some() && self.explorer.selected.is_some() => {
                self.start_rename_selected(tx)
            }
            Key::Command('t') | Key::Command('n') if !shift => {
                self.new_tab(tx);
            }
            Key::Command('o') if shift => self.pick_workspace(tx),
            Key::Command('o') => self.pick(false, tx),
            Key::Command('w') if shift && self.workspace.is_some() => {
                self.request(Action::CloseWorkspace, tx)
            }
            Key::Command('w') if !shift => self.request_close_active_tab(tx),
            Key::Command('b') if shift => self.toggle_sidebar(tx),
            Key::Command('s') if shift => self.pick(true, tx),
            Key::Command('s') => self.save(tx),
            Key::Command('q') if !shift => self.request(Action::Quit, tx),
            Key::Command('p') if !shift && !event.mods.alt => {
                self.navigate(search::Kind::Files, tx)
            }
            Key::Command('f') if shift && !event.mods.alt => {
                self.navigate(search::Kind::Content, tx)
            }
            Key::Command('f') if !shift => self.search(tx),
            Key::Command('e') if !shift => self.toggle_mode(tx),
            Key::Command('l') if shift => self.set_dark(Some(false), tx),
            Key::Command('k') if shift => self.set_dark(Some(true), tx),
            Key::Command('d') if shift && self.pending.is_some() => self.confirm_pending(tx),
            Key::Command('j') if shift => self.set_dark(None, tx),
            Key::Function(5) if shift => {
                if !tx.key_repeat() {
                    tx.instant();
                    self.load_themes();
                    if let Some(doc) = self.active_doc() {
                        doc.editor.follow_caret(tx);
                    }
                }
            }
            Key::Function(5) => self.refresh_files(tx),
            Key::Function(6) if self.explorer.visible && self.workspace.is_some() => {
                if tx.focused() == Some("explorer-tree") {
                    self.focus_active(tx);
                } else {
                    if self.explorer.selected.is_none()
                        && let Some(first) = self
                            .workspace
                            .as_ref()
                            .and_then(|ws| ws.visible_rows().into_iter().next())
                    {
                        self.explorer.selected = Some(first.rel);
                    }
                    tx.focus("explorer-tree", true);
                }
            }
            Key::Escape
                if self.explorer.inline.is_some()
                    || self.recovery.has_offers()
                    || self
                        .active_doc()
                        .is_some_and(|d| d.editor.search().is_open())
                    || self.pending.is_some()
                    || self.error.is_some() =>
            {
                self.escape(tx)
            }
            Key::Escape if tx.focused() == Some("explorer-tree") => {
                self.focus_active(tx);
            }
            _ if tx.focused() == Some("explorer-tree")
                && self.explorer.visible
                && self.workspace.is_some() =>
            {
                return self.explorer_key(event, tx);
            }
            _ => {
                return self
                    .active_doc_mut()
                    .is_some_and(|d| d.editor.handle_search_key(event, tx));
            }
        }
        true
    }
}

fn initial() -> App {
    let mut app = App::default();
    let (config, cfg_warn) = ConfigStore::from_xdg();
    app.config = config;
    app.apply_effective_config(false);
    let theme_warning = app.error.take();

    let mut cli_path: Option<PathBuf> = None;
    let mut args = std::env::args_os().skip(1);
    if let Some(path) = args.next() {
        if path == "--" {
            if let Some(file) = args.next() {
                cli_path = Some(file.into());
            }
        } else if !path.as_encoded_bytes().starts_with(b"--") {
            cli_path = Some(path.into());
        }
    }

    if let Some(path) = cli_path {
        if path.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            app.open_workspace_now(path, false, true);
        } else {
            app.open_file(std::path::absolute(&path).unwrap_or(path), None);
            app.start_session(false);
        }
    } else if app
        .config
        .effective()
        .reopen_workspace
        .unwrap_or(app.config.effective().restore)
    {
        match app.config.load_last_workspace() {
            Ok(Some(ws_path)) => {
                if std::fs::canonicalize(&ws_path).is_ok_and(|resolved| resolved != ws_path) {
                    app.push_error(
                        "Saved workspace now points elsewhere · Open the folder explicitly".into(),
                    );
                } else {
                    app.open_workspace_now(ws_path, false, false);
                }
            }
            Ok(None) => app.start_session(true),
            Err(e) => app.push_error(e),
        }
    } else if app.config.effective().restore {
        app.start_session(true);
    }

    if app.workspace.is_none()
        && let Some(w) = theme_warning
    {
        app.push_error(w);
    }
    if let Some(w) = cfg_warn {
        app.push_error(w);
    }
    if let Err(e) = app.recovery.start() {
        app.push_error(format!("Draft recovery · {e}"));
    }
    app
}

fn main() {
    let mut spec = AppSpec::new("Runic", (860., 720.), initial, view::view);
    spec.poll = Some(App::poll);
    spec.min_size = Some((580., 320.));
    rune::App::new(spec)
        .menu_item(
            rune::MenuItem::new("Settings…", App::open_settings)
                .key_equivalent("mod+,".parse().expect("settings shortcut")),
        )
        .on_key_capture(App::unfocused_shortcut)
        .blur_policy(rune::BlurPolicy::Auto)
        .on_open_files(|s, paths, tx| {
            for path in paths {
                if path.symlink_metadata().is_ok_and(|m| m.is_dir()) {
                    s.request(Action::OpenWorkspace(path.clone()), tx);
                } else {
                    s.open_file(
                        std::path::absolute(path).unwrap_or_else(|_| path.clone()),
                        Some(tx),
                    );
                }
            }
        })
        .on_close_request(|s, tx| {
            if s.any_dirty() {
                s.request(Action::Quit, tx);
                CloseResponse::Defer
            } else {
                s.flush_session();
                CloseResponse::Close
            }
        })
        .on_quit_request(|s, tx| {
            if s.any_dirty() {
                s.request(Action::Quit, tx);
                QuitResponse::Defer
            } else {
                s.flush_session();
                QuitResponse::Quit
            }
        })
        .run();
}

#[cfg(test)]
mod tests;
