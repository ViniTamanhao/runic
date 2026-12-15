mod config;
mod document;
mod recovery;
mod view;
mod workspace;

use config::{ConfigStore, ModePreference, ThemePreference};
use document::Document;
use rune::{AppSpec, CloseResponse, FileDialogOptions, Key, KeyEvent, QuitResponse, TextEdit, Tx};
use runic_edit::{Editor, HistoryMode, Mode};
use std::path::{Path, PathBuf};
use workspace::Workspace;

enum Action {
    New,
    Open(PathBuf),
    OpenWorkspace(PathBuf),
    CloseWorkspace,
    DeleteEntry(PathBuf),
    Quit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum InlineOp {
    CreateFile { parent: PathBuf },
    CreateDir { parent: PathBuf },
    Rename { target: PathBuf, is_dir: bool },
    Move { target: PathBuf, is_dir: bool },
}

#[derive(Default)]
struct Explorer {
    visible: bool,
    selected: Option<PathBuf>,
    inline: Option<InlineOp>,
    input: TextEdit,
}

#[derive(Default)]
struct App {
    editor: Editor,
    doc: Document,
    dark: Option<bool>,
    pending: Option<Action>,
    error: Option<String>,
    picking: bool,
    recovery: recovery::Recovery,
    config: ConfigStore,
    workspace: Option<Workspace>,
    explorer: Explorer,
}

impl App {
    fn changed(&mut self, tx: &mut Tx) {
        self.pending = None;
        self.recovery.offer = None;
        if !self.dirty() {
            self.cleanup();
        } else if let Some(due) = self.recovery.schedule(tx.clock()) {
            tx.wake_at_key(rune::WakeKey::new(1), due);
        }
    }

    fn poll(&mut self, now: f64, _: &mut Tx) -> bool {
        if self.recovery.due.is_some_and(|due| now >= due)
            && let Err(e) = self.recovery.write(&self.doc, self.editor.source())
        {
            self.error = Some(format!("Draft update failed · {e}. Save your edits now."));
            return true;
        }
        false
    }

    fn cleanup(&mut self) -> bool {
        if let Err(e) = self.recovery.clear() {
            self.error = Some(format!(
                "Draft cleanup failed · {e}. An old copy may reappear."
            ));
            return false;
        }
        true
    }

    fn recover(&mut self, tx: &mut Tx) {
        if self.dirty() || self.picking {
            return;
        }
        if let Some((doc, text)) = self.recovery.accept() {
            self.error = doc.path.as_ref().filter(|p| !doc.unchanged(p)).map(|_| {
                "Original changed or unavailable. Recovered edits are unsaved. Use Save As with a new name.".into()
            });
            self.doc = doc;
            self.editor.replace_document(text, HistoryMode::Reset);
            self.pending = None;
            self.editor.focus(tx);
            tx.scroll_to_instant("page", 0., 0.);
        }
    }

    fn forget(&mut self, tx: &mut Tx) {
        if self.recovery.offer.is_some()
            && let Err(e) = self.recovery.reject()
        {
            self.error = Some(format!("Draft recovery · {e}"));
        }
        self.editor.focus(tx);
    }

    fn dirty(&self) -> bool {
        self.doc.dirty(self.editor.source())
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

    fn apply_effective_config(&mut self, update_sidebar: bool) {
        let eff = self.config.effective();
        self.dark = eff.theme.to_dark_override();
        self.editor.set_mode(eff.mode.to_mode());
        if update_sidebar {
            self.explorer.visible = self.workspace.is_some() && eff.sidebar_visible;
        }
    }

    fn set_dark(&mut self, dark: Option<bool>) {
        self.dark = dark;
        let pref = ThemePreference::from_dark_override(dark);
        if let Err(e) = self
            .config
            .update_preference(self.workspace.is_some(), |layer| layer.theme = Some(pref))
        {
            self.error = Some(e);
        }
    }

    fn set_mode(&mut self, mode: Mode, tx: &mut Tx) {
        self.editor.set_mode_and_follow(mode, tx);
        let pref = ModePreference::from_mode(mode);
        if let Err(e) = self
            .config
            .update_preference(self.workspace.is_some(), |layer| layer.mode = Some(pref))
        {
            self.error = Some(e);
        }
    }

    fn toggle_mode(&mut self, tx: &mut Tx) {
        self.editor.toggle_mode_and_follow(tx);
        let pref = ModePreference::from_mode(self.editor.mode());
        if let Err(e) = self
            .config
            .update_preference(self.workspace.is_some(), |layer| layer.mode = Some(pref))
        {
            self.error = Some(e);
        }
    }

    fn toggle_sidebar(&mut self, tx: &mut Tx) {
        self.explorer.visible = !self.explorer.visible;
        if !self.explorer.visible {
            self.explorer.inline = None;
            self.explorer.input.focused = false;
            self.editor.focus(tx);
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

    fn load(&mut self, path: Option<PathBuf>) {
        let doc = match path {
            Some(path) => match Document::open(path.clone()) {
                Ok(doc) => doc,
                Err(e) => {
                    self.error = Some(format!("Cannot open {} · {e}", path.display()));
                    return;
                }
            },
            None => Document::default(),
        };
        if !self.cleanup() {
            return;
        }
        self.editor
            .replace_document(doc.saved.clone(), HistoryMode::Reset);
        if let Some(ws) = &mut self.workspace
            && let Some(p) = &doc.path
            && let Some(rel) = ws.relative_path(p)
        {
            ws.expand_ancestors(&rel);
            self.explorer.selected = Some(rel);
        }
        self.doc = doc;
        self.error = None;
    }

    fn open_workspace_now(&mut self, dir: PathBuf, close_doc: bool, persist_state: bool) -> bool {
        let (ws, scan_warn) = match Workspace::open(dir) {
            Ok(pair) => pair,
            Err(e) => {
                self.error = Some(e);
                return false;
            }
        };
        if close_doc {
            if !self.cleanup() {
                return false;
            }
            self.editor
                .replace_document(String::new(), HistoryMode::Reset);
            self.doc = Document::default();
        }
        let cfg_warn = self.config.load_workspace(ws.root());
        let state_warn = if persist_state {
            self.config.save_last_workspace(Some(ws.root())).err()
        } else {
            None
        };
        self.workspace = Some(ws);
        self.explorer.inline = None;
        self.explorer.input.focused = false;
        self.explorer.selected = None;
        self.apply_effective_config(true);
        self.error = None;
        for w in [scan_warn, cfg_warn, state_warn].into_iter().flatten() {
            self.push_error(w);
        }
        true
    }

    fn close_workspace_now(&mut self, persist_state: bool) {
        let doc_in_ws = self
            .workspace
            .as_ref()
            .zip(self.doc.path.as_ref())
            .is_some_and(|(ws, p)| ws.contains_path(p));
        if doc_in_ws {
            if !self.cleanup() {
                return;
            }
            self.editor
                .replace_document(String::new(), HistoryMode::Reset);
            self.doc = Document::default();
        }
        self.workspace = None;
        self.explorer.inline = None;
        self.explorer.input.focused = false;
        self.explorer.selected = None;
        self.explorer.visible = false;
        self.config.clear_workspace();
        self.apply_effective_config(false);
        self.error = None;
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
                self.error = warn;
            }
            Err(e) => self.error = Some(e),
        }
    }

    fn request(&mut self, action: Action, tx: &mut Tx) {
        if self.picking && matches!(action, Action::New) {
            return;
        }
        self.recovery.offer = None;
        self.explorer.inline = None;
        self.explorer.input.focused = false;
        self.error = None;
        let needs_confirm = matches!(action, Action::DeleteEntry(_)) || self.dirty();
        self.pending = Some(action);
        if !needs_confirm {
            self.confirm_pending(tx);
        }
    }

    fn confirm_pending(&mut self, tx: &mut Tx) {
        let Some(action) = self.pending.take() else {
            return;
        };
        match action {
            Action::Quit => {
                if self.cleanup() {
                    tx.quit();
                }
                return;
            }
            Action::Open(path) => self.load(Some(path)),
            Action::New => self.load(None),
            Action::OpenWorkspace(dir) => {
                if self.open_workspace_now(dir, true, true) {
                    tx.scroll_to_instant("page", 0., 0.);
                }
            }
            Action::CloseWorkspace => {
                self.close_workspace_now(true);
                tx.scroll_to_instant("page", 0., 0.);
            }
            Action::DeleteEntry(rel) => {
                self.delete_entry_confirmed(rel, tx);
                return;
            }
        }
        tx.scroll_to_instant("page", 0., 0.);
        self.editor.focus(tx);
    }

    fn delete_entry_confirmed(&mut self, rel: PathBuf, tx: &mut Tx) {
        let Some(ws) = &mut self.workspace else {
            return;
        };
        match ws.delete_entry(&rel) {
            Ok(deleted_abs) => {
                if self
                    .explorer
                    .selected
                    .as_ref()
                    .is_some_and(|s| s == &rel || s.starts_with(&rel))
                {
                    self.explorer.selected = None;
                }
                if self
                    .doc
                    .path
                    .as_ref()
                    .is_some_and(|p| workspace::path_affected_by_delete(p, &deleted_abs))
                {
                    if self.dirty() {
                        // Preserve unsaved edits as an untitled buffer.
                        self.doc.path = None;
                        self.doc.stamp = None;
                        self.doc.saved.clear();
                        if let Some(due) = self.recovery.schedule(tx.clock()) {
                            tx.wake_at_key(rune::WakeKey::new(1), due);
                        }
                    } else if self.cleanup() {
                        self.editor
                            .replace_document(String::new(), HistoryMode::Reset);
                        self.doc = Document::default();
                        tx.scroll_to_instant("page", 0., 0.);
                    }
                }
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
        self.editor.focus(tx);
    }

    fn save_to(&mut self, path: PathBuf) {
        self.pending = None;
        self.error = None;
        match self.doc.save(path.clone(), self.editor.source()) {
            Ok(()) => {
                self.cleanup();
                if let Some(ws) = &mut self.workspace
                    && let Some(rel) = ws.relative_path(&path)
                {
                    ws.expand_ancestors(&rel);
                    let _ = ws.refresh();
                    self.explorer.selected = Some(rel);
                }
            }
            Err(e) => {
                let status = if !self.dirty() {
                    "No unsaved changes from baseline.".to_owned()
                } else {
                    match self.recovery.write(&self.doc, self.editor.source()) {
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
            }
        }
    }

    fn pick(&mut self, save: bool, tx: &mut Tx) {
        if self.picking {
            return;
        }
        self.recovery.offer = None;
        self.picking = true;
        self.pending = None;
        let directory = self
            .doc
            .path
            .as_ref()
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
            s.editor.focus(tx);
            match result {
                Ok(Some(p)) if save => s.save_to(p),
                Ok(Some(p)) => s.request(Action::Open(p), tx),
                Ok(None) => (),
                Err(e) => s.error = Some(format!("File dialog unavailable · {e}")),
            }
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
        self.recovery.offer = None;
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
                s.editor.focus(tx);
                match result {
                    Ok(Some(dir)) => s.request(Action::OpenWorkspace(dir), tx),
                    Ok(None) => (),
                    Err(e) => s.error = Some(format!("Folder dialog unavailable · {e}")),
                }
            },
        );
    }

    fn save(&mut self, tx: &mut Tx) {
        if let Some(path) = self.doc.path.clone() {
            self.save_to(path);
        } else {
            self.pick(true, tx);
        }
    }

    fn search(&mut self, tx: &mut Tx) {
        self.pending = None;
        self.explorer.inline = None;
        self.explorer.input.focused = false;
        self.editor.open_search(tx);
    }

    fn start_create_file(&mut self, tx: &mut Tx) {
        let Some(ws) = &self.workspace else {
            return;
        };
        let parent = self.selected_parent_dir(ws);
        self.start_inline(InlineOp::CreateFile { parent }, "", tx);
    }

    fn start_create_dir(&mut self, tx: &mut Tx) {
        let Some(ws) = &self.workspace else {
            return;
        };
        let parent = self.selected_parent_dir(ws);
        self.start_inline(InlineOp::CreateDir { parent }, "", tx);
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
        self.explorer.inline = Some(op);
        self.explorer.input.replace_text(initial);
        self.explorer.input.set_selection(0, initial.len());
        tx.focus_when_shown("explorer-input", false);
    }

    fn cancel_inline(&mut self, tx: &mut Tx) {
        self.explorer.inline = None;
        self.explorer.input.focused = false;
        self.editor.focus(tx);
    }

    fn commit_inline(&mut self, tx: &mut Tx) {
        let Some(op) = self.explorer.inline.take() else {
            return;
        };
        let raw = self.explorer.input.text.clone();
        self.explorer.input.focused = false;
        let Some(ws) = &mut self.workspace else {
            return;
        };
        match op {
            InlineOp::CreateFile { parent } => match ws.create_file(&parent, &raw) {
                Ok(rel) => {
                    let abs = ws.abs_path(&rel);
                    self.explorer.selected = Some(rel);
                    self.error = None;
                    self.request(Action::Open(abs), tx);
                    return;
                }
                Err(e) => self.error = Some(e),
            },
            InlineOp::CreateDir { parent } => match ws.create_dir(&parent, &raw) {
                Ok(rel) => {
                    ws.expand(&rel);
                    self.explorer.selected = Some(rel);
                    self.error = None;
                }
                Err(e) => self.error = Some(e),
            },
            InlineOp::Rename { target, .. } => match ws.rename_entry(&target, &raw) {
                Ok((old_abs, new_abs, new_rel)) => {
                    self.remap_active_document(&old_abs, &new_abs, tx);
                    self.explorer.selected = Some(new_rel);
                    self.error = None;
                }
                Err(e) => self.error = Some(e),
            },
            InlineOp::Move { target, .. } => match ws.move_entry(&target, &raw) {
                Ok((old_abs, new_abs, new_rel)) => {
                    self.remap_active_document(&old_abs, &new_abs, tx);
                    self.explorer.selected = Some(new_rel);
                    self.error = None;
                }
                Err(e) => self.error = Some(e),
            },
        }
        self.editor.focus(tx);
    }

    fn remap_active_document(&mut self, old_abs: &Path, new_abs: &Path, tx: &mut Tx) {
        if let Some(doc_path) = self.doc.path.clone()
            && let Some(updated) = workspace::remap_path_after_move(&doc_path, old_abs, new_abs)
        {
            self.doc.path = Some(updated);
            if self.dirty()
                && let Some(due) = self.recovery.schedule(tx.clock())
            {
                tx.wake_at_key(rune::WakeKey::new(1), due);
            }
        }
    }

    fn activate_row(&mut self, rel: PathBuf, tx: &mut Tx) {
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
            self.request(Action::Open(abs), tx);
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
            tx.cancel_quit();
        } else if self.error.take().is_none()
            && self.recovery.offer.take().is_none()
            && self.editor.search().is_open()
        {
            self.editor.close_search(tx);
            return;
        }
        self.editor.focus(tx);
    }

    fn key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        if self.editor.is_composing()
            || self.editor.search().is_composing()
            || self.explorer.input.is_composing()
        {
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
        let shift = event.mods.shift;
        match event.key {
            Key::Command('r')
                if !shift && self.recovery.offer.is_some() && self.error.is_none() =>
            {
                self.recover(tx)
            }
            Key::Command('d') if shift && self.recovery.offer.is_some() && self.error.is_none() => {
                self.forget(tx)
            }
            Key::Command('n') if !shift => self.request(Action::New, tx),
            Key::Command('o') if shift => self.pick_workspace(tx),
            Key::Command('o') => self.pick(false, tx),
            Key::Command('w') if shift && self.workspace.is_some() => {
                self.request(Action::CloseWorkspace, tx)
            }
            Key::Command('b') if shift => self.toggle_sidebar(tx),
            Key::Command('s') if shift => self.pick(true, tx),
            Key::Command('s') => self.save(tx),
            Key::Command('q') if !shift => self.request(Action::Quit, tx),
            Key::Command('f') if !shift => self.search(tx),
            Key::Command('e') if !shift => self.toggle_mode(tx),
            Key::Command('l') if shift => self.set_dark(Some(false)),
            Key::Command('k') if shift => self.set_dark(Some(true)),
            Key::Command('d') if shift && self.pending.is_some() => self.confirm_pending(tx),
            Key::Function(5) if self.workspace.is_some() => self.refresh_workspace(),
            Key::Function(6) if self.explorer.visible && self.workspace.is_some() => {
                if tx.focused() == Some("explorer-tree") {
                    self.editor.focus(tx);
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
                    || self.recovery.offer.is_some()
                    || self.editor.search().is_open()
                    || self.pending.is_some()
                    || self.error.is_some() =>
            {
                self.escape(tx)
            }
            Key::Escape if tx.focused() == Some("explorer-tree") => {
                self.editor.focus(tx);
            }
            _ if tx.focused() == Some("explorer-tree")
                && self.explorer.visible
                && self.workspace.is_some() =>
            {
                return self.explorer_key(event, tx);
            }
            _ => return self.editor.handle_search_key(event, tx),
        }
        true
    }
}

fn initial() -> App {
    let mut app = App::default();
    let (config, cfg_warn) = ConfigStore::from_xdg();
    app.config = config;
    app.apply_effective_config(false);
    if let Some(w) = cfg_warn {
        app.push_error(w);
    }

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
            app.load(Some(path));
        }
    } else {
        match app.config.load_last_workspace() {
            Ok(Some(ws_path)) => {
                if !app.open_workspace_now(ws_path, false, false) {
                    // Keep standalone mode cleanly; error banner explains why reopening failed.
                }
            }
            Ok(None) => (),
            Err(e) => app.push_error(e),
        }
    }

    if let Err(e) = app.recovery.start() {
        app.push_error(format!("Draft recovery · {e}"));
    }
    app
}

fn main() {
    let mut spec = AppSpec::new("Runic.md", (860., 720.), initial, view::view);
    spec.poll = Some(App::poll);
    spec.min_size = Some((580., 320.));
    rune::App::new(spec)
        .on_close_request(|s, tx| {
            if s.dirty() {
                s.request(Action::Quit, tx);
                CloseResponse::Defer
            } else {
                CloseResponse::Close
            }
        })
        .on_quit_request(|s, tx| {
            if s.dirty() {
                s.request(Action::Quit, tx);
                QuitResponse::Defer
            } else {
                QuitResponse::Quit
            }
        })
        .run();
}

#[cfg(test)]
mod tests;
