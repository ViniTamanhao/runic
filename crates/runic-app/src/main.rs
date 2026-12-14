mod document;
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
}

impl App {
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
        self.edit = TextEdit::new(doc.saved.clone());
        self.edit.set_caret(0);
        self.doc = doc;
        self.error = None;
        self.find = None;
    }

    fn request(&mut self, action: Action, tx: &mut Tx) {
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
                tx.quit();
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
        self.error = self
            .doc
            .save(path.clone(), &self.edit.text)
            .err()
            .map(|e| format!("Cannot save {} · {e}", path.display()));
    }

    fn pick(&mut self, save: bool, tx: &mut Tx) {
        if self.picking {
            return;
        }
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
                if self.find.is_some() || self.pending.is_some() || self.error.is_some() =>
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
    app
}

fn main() {
    let mut spec = AppSpec::new("Runic.md", (860., 720.), initial, view::view);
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
