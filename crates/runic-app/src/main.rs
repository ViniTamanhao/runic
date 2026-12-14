mod document;
mod recovery;
mod view;
use document::Document;
use rune::{AppSpec, CloseResponse, FileDialogOptions, Key, KeyEvent, QuitResponse, TextEdit, Tx};
use runic_edit::{Mode, search};
use std::{ops::Range, path::PathBuf};

#[derive(Default)]
struct Find {
    query: TextEdit,
    sensitive: bool,
    hits: Vec<Range<usize>>,
    index: usize,
}

enum Action {
    New,
    Open(PathBuf),
    Quit,
}

#[derive(Default)]
struct App {
    edit: TextEdit,
    doc: Document,
    mode: Mode,
    dark: Option<bool>,
    find: Option<Find>,
    pending: Option<Action>,
    error: Option<String>,
    picking: bool,
    recovery: recovery::Recovery,
    cache: runic_edit::ParseCache,
}

impl App {
    fn changed(&mut self, tx: &mut Tx) {
        self.pending = None;
        self.recovery.offer = None;
        self.refresh(tx);
        if !self.dirty() {
            self.cleanup();
        } else if let Some(due) = self.recovery.schedule(tx.clock()) {
            tx.wake_at_key(rune::WakeKey::new(1), due);
        }
    }

    fn poll(&mut self, now: f64, _: &mut Tx) -> bool {
        if self.recovery.due.is_some_and(|due| now >= due)
            && let Err(e) = self.recovery.write(&self.doc, &self.edit.text)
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
            self.edit = TextEdit::new(text);
            self.find = None;
            self.pending = None;
            tx.focus("editor", false);
            tx.scroll_to_instant("page", 0., 0.);
        }
    }

    fn forget(&mut self, tx: &mut Tx) {
        if self.recovery.offer.is_some()
            && let Err(e) = self.recovery.reject()
        {
            self.error = Some(format!("Draft recovery · {e}"));
        }
        tx.focus("editor", false);
    }

    fn dirty(&self) -> bool {
        self.doc.dirty(&self.edit.text)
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
        self.edit = TextEdit::new(doc.saved.clone());
        self.edit.set_caret(0);
        self.doc = doc;
        self.error = None;
        self.find = None;
    }

    fn request(&mut self, action: Action, tx: &mut Tx) {
        if self.picking && matches!(action, Action::New) {
            return;
        }
        self.recovery.offer = None;
        self.error = None;
        self.pending = Some(action);
        if !self.dirty() {
            self.discard(tx);
        }
    }

    fn discard(&mut self, tx: &mut Tx) {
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
        }
        tx.scroll_to_instant("page", 0., 0.);
        tx.focus("editor", false);
    }

    fn save_to(&mut self, path: PathBuf) {
        self.pending = None;
        self.error = None;
        match self.doc.save(path.clone(), &self.edit.text) {
            Ok(()) => {
                self.cleanup();
            }
            Err(e) => {
                let status = if !self.dirty() {
                    "No unsaved changes from baseline.".to_owned()
                } else {
                    match self.recovery.write(&self.doc, &self.edit.text) {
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
        let options = FileDialogOptions {
            title: if save { "Save As" } else { "Open Markdown" }.into(),
            directory: self
                .doc
                .path
                .as_ref()
                .and_then(|p| p.parent())
                .filter(|p| p.is_absolute())
                .map(Into::into),
            file_name: save.then(|| "Untitled.md".into()),
            ..Default::default()
        }
        .filter("Markdown", &["md", "markdown", "mdown"])
        .filter("All files", &["*"]);
        let answer = move |s: &mut App, result: rune::FileDialogResult, tx: &mut Tx| {
            s.picking = false;
            tx.focus("editor", false);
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

    fn save(&mut self, tx: &mut Tx) {
        if let Some(path) = self.doc.path.clone() {
            self.save_to(path);
        } else {
            self.pick(true, tx);
        }
    }

    fn search(&mut self, tx: &mut Tx) {
        self.pending = None;
        let f = self.find.get_or_insert_with(Find::default);
        f.query.set_selection(0, f.query.text.len());
        tx.focus_when_shown("query", false);
    }

    fn refresh(&mut self, tx: &mut Tx) {
        if let Some(f) = &mut self.find {
            f.hits = search::matches(&self.edit.text, &f.query.text, f.sensitive);
            f.index = 0;
            if f.query.focused {
                Self::reveal(tx);
            }
        }
    }

    fn reveal(tx: &mut Tx) {
        tx.read_highlights_after_layout("page", ["current"], |_: &mut App, b, tx| {
            if let (Some(rect), Some(hit)) = (b.viewport_rect, &b.highlights[0])
                && (hit.top() < 0. || hit.bottom() > rect[3])
            {
                tx.scroll_to_instant(
                    "page",
                    0.,
                    (b.scroll_offset[1] + hit.top() - rect[3] * 0.35).max(0.),
                );
            }
        });
    }

    fn step(&mut self, back: bool, tx: &mut Tx) {
        if let Some(f) = &mut self.find {
            let n = f.hits.len();
            if n > 0 {
                f.index = (f.index + if back { n - 1 } else { 1 }) % n;
                Self::reveal(tx);
            }
        } else {
            self.search(tx);
        }
    }

    fn escape(&mut self, tx: &mut Tx) {
        if self.pending.take().is_some() {
            tx.cancel_quit();
        } else if self.error.take().is_none()
            && self.recovery.offer.take().is_none()
            && let Some(f) = self.find.take()
            && f.query.focused
            && let Some(hit) = f.hits.get(f.index)
        {
            self.edit.set_caret(hit.start);
        }
        tx.focus("editor", false);
    }

    fn toggle(&mut self) {
        self.mode = if self.mode == Mode::Source {
            Mode::Hybrid
        } else {
            Mode::Source
        };
    }

    fn key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        if self.edit.is_composing() || self.find.as_ref().is_some_and(|f| f.query.is_composing()) {
            return false;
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
            Key::Command('o') if !shift => self.pick(false, tx),
            Key::Command('s') if shift => self.pick(true, tx),
            Key::Command('s') => self.save(tx),
            Key::Command('q') if !shift => self.request(Action::Quit, tx),
            Key::Command('f') if !shift => self.search(tx),
            Key::Command('e') if !shift => self.toggle(),
            Key::Command('l') if shift => self.dark = Some(false),
            Key::Command('k') if shift => self.dark = Some(true),
            Key::Command('g') | Key::Function(3) => self.step(shift, tx),
            Key::Command('d') if shift && self.pending.is_some() => self.discard(tx),
            Key::Command('i') if self.find.as_ref().is_some_and(|f| f.query.focused) => {
                self.case(tx)
            }
            Key::Enter if self.find.as_ref().is_some_and(|f| f.query.focused) => {
                self.step(shift, tx)
            }
            Key::Escape
                if self.recovery.offer.is_some()
                    || self.find.is_some()
                    || self.pending.is_some()
                    || self.error.is_some() =>
            {
                self.escape(tx)
            }
            _ => return false,
        }
        true
    }

    fn case(&mut self, tx: &mut Tx) {
        if let Some(f) = &mut self.find {
            f.sensitive = !f.sensitive;
            self.refresh(tx);
        }
    }
}

fn initial() -> App {
    let mut app = App::default();
    let mut args = std::env::args_os().skip(1);
    if let Some(path) = args.next() {
        if path == "--" {
            if let Some(file) = args.next() {
                app.load(Some(file.into()));
            }
        } else if !path.as_encoded_bytes().starts_with(b"--") {
            app.load(Some(path.into()));
        }
    }
    if let Err(e) = app.recovery.start() {
        let previous = app.error.take().unwrap_or_default();
        app.error = Some(format!("{previous} Draft recovery · {e}"));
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
