mod document;
mod recovery;
mod view;
use document::Document;
use rune::{AppSpec, CloseResponse, FileDialogOptions, Key, KeyEvent, QuitResponse, Tx};
use runic_edit::{Editor, HistoryMode};
use std::path::PathBuf;

enum Action {
    New,
    Open(PathBuf),
    Quit,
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
        self.doc = doc;
        self.error = None;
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
        self.editor.focus(tx);
    }

    fn save_to(&mut self, path: PathBuf) {
        self.pending = None;
        self.error = None;
        match self.doc.save(path.clone(), self.editor.source()) {
            Ok(()) => {
                self.cleanup();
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

    fn save(&mut self, tx: &mut Tx) {
        if let Some(path) = self.doc.path.clone() {
            self.save_to(path);
        } else {
            self.pick(true, tx);
        }
    }

    fn search(&mut self, tx: &mut Tx) {
        self.pending = None;
        self.editor.open_search(tx);
    }

    fn escape(&mut self, tx: &mut Tx) {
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
        if self.editor.is_composing() || self.editor.search().is_composing() {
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
            Key::Command('e') if !shift => {
                self.editor.toggle_mode_and_follow(tx);
            }
            Key::Command('l') if shift => self.dark = Some(false),
            Key::Command('k') if shift => self.dark = Some(true),
            Key::Command('d') if shift && self.pending.is_some() => self.discard(tx),
            Key::Escape
                if self.recovery.offer.is_some()
                    || self.editor.search().is_open()
                    || self.pending.is_some()
                    || self.error.is_some() =>
            {
                self.escape(tx)
            }
            _ => return self.editor.handle_search_key(event, tx),
        }
        true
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
