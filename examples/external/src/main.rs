//! Independent two-editor Rune host. Each pane routes input to its own editor.
use rune::{AppSpec, Cx, El, Key, KeyEvent, Tx, col, row, text};
use runic_edit::{Command, Editor, EditorConfig, Mode, Theme};

struct Pane {
    editor: Editor,
    changes: u64,
}

impl Pane {
    fn new(name: &str, source: &str, mode: Mode, dark: bool) -> Self {
        let config = EditorConfig {
            label: name.into(),
            placeholder: format!("Write in {name}…"),
            padding: 24.,
            max_width: Some(560.),
            ..EditorConfig::named(name)
        };
        let mut editor = Editor::with_config(source, config);
        editor.set_mode(mode);
        let mut theme = Theme::new(dark);
        if !dark {
            theme.body = theme.body.mono();
            theme.paper = rune::Color::srgb(0xedfaff);
            theme.accent = rune::Color::srgb(0x00496b);
            theme.radius = 2.;
        }
        editor.set_theme(Some(theme));
        Self { editor, changes: 0 }
    }

    fn key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        let ed = &mut self.editor;
        if ed.is_composing() || ed.search().is_composing() {
            return false;
        }
        if ed.handle_search_key(event, tx) {
            return true;
        }
        let before = ed.revision();
        match event.key {
            Key::Command('f') => ed.open_search(tx),
            Key::Command('e') => {
                ed.toggle_mode_and_follow(tx);
            }
            Key::Command('1') if event.mods.shift && ed.is_focused() => {
                if !tx.key_repeat() {
                    ed.execute(Command::SetHeading(1));
                }
            }
            Key::Command('j') if ed.is_focused() => ed.insert("\n- [ ] "),
            _ => return false,
        }
        if ed.revision() != before {
            self.changes += 1;
            ed.follow_caret(tx);
        }
        true
    }
}

type Host = [Pane; 2];

fn pane<const I: usize>(host: &Host) -> El {
    let pane = &host[I];
    let ed = &pane.editor;
    let theme = ed.theme(false);
    let access: fn(&mut Host) -> &mut Editor = |s: &mut Host| &mut s[I].editor;
    let mode = match ed.mode() {
        Mode::Hybrid => "Live Preview",
        Mode::Source => "Markdown",
    };
    let status = format!(
        "{mode}    ·    {} bytes    ·    {} changes",
        ed.source().len(),
        pane.changes
    );
    let mut column = col().w(0.).grow(1.).h_full().fill(theme.paper).child(
        text(status)
            .font(theme.label)
            .color(theme.accent)
            .px(24.)
            .py(16.)
            .fill(theme.wash)
            .w_full(),
    );
    if ed.search().is_open() {
        let current = ed.search().current_index().map_or(0, |i| i + 1);
        column = column.child(
            row()
                .w_full()
                .center_y()
                .px(16.)
                .py(6.)
                .child(ed.search_input(access, theme))
                .child(
                    text(format!("{current} / {}", ed.search().matches().len()))
                        .font(theme.label)
                        .color(theme.ink)
                        .px(8.),
                ),
        );
    }
    column.child(
        col()
            .key(ed.config().scroll_viewport.clone().unwrap())
            .w_full()
            .grow(1.)
            .min_h(0.)
            .items_center()
            .scroll(Default::default())
            .child(
                ed.view(access, theme)
                    .on_change(|s, _| s[I].changes += 1)
                    .build(),
            ),
    )
}

fn host() -> Host {
    [
        Pane::new(
            "Draft",
            "# Field notes\n\nThe **morning train** leaves at *six*. Meet at the café across from the station.\n\n> Follow the river to the old bridge.\n\n## Packing list\n\n- [ ] Camera\n- [ ] Train tickets",
            Mode::Hybrid,
            false,
        ),
        Pane::new(
            "Notes",
            "# Scratchpad\n\nEach pane has its **own history**.\n\n## Shortcuts\n\n- Ctrl+E switches modes\n- Ctrl+B toggles bold\n- Ctrl+J inserts a task\n- Ctrl+F opens Find\n- Enter moves to the next match\n- Esc returns to the text",
            Mode::Source,
            true,
        ),
    ]
}

fn view(host: &Host, _: &mut Cx<Host>) -> El {
    row()
        .w_full()
        .h_full()
        .on_mount(|s: &mut Host, tx| s[0].editor.focus(tx))
        .on_key_preview(|s: &mut Host, ev, tx| {
            s.iter_mut()
                .find(|p| p.editor.is_focused() || p.editor.search().is_query_focused())
                .is_some_and(|p| p.key(ev, tx))
        })
        .child(pane::<0>(host))
        .child(pane::<1>(host))
}

fn main() {
    rune::run(AppSpec::new("Two editors", (940., 480.), host, view));
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Mods, Runtime};

    #[test]
    fn independent_theme() {
        let pane = Pane::new("Custom", "é", Mode::Source, false);
        assert_eq!(pane.editor.theme(true).body.family, rune::Family::Mono);
        assert!(pane.editor.theme(true).readable());
    }

    #[test]
    fn only_the_focused_pane_receives_edits() {
        let mut rt = Runtime::new(host(), view, (940., 480.), Env::new(false, 1.));
        rt.frame(0.);
        rt.update(|s, tx| {
            s[1].editor.focus(tx);
            s[1].editor.set_selection(2, 12);
        });
        rt.frame(0.);
        let primary = if cfg!(target_os = "macos") {
            Mods::CMD
        } else {
            Mods::CMD | Mods::CTRL
        };
        for ch in ['b', 'j', 'z', 'z'] {
            rt.key(KeyEvent {
                key: Key::Command(ch),
                mods: primary,
            });
            rt.frame(0.);
            if ch == 'b' {
                assert!(rt.state[1].editor.source().starts_with("# **Scratchpad**"));
            }
            if ch == 'j' {
                assert!(rt.state[1].editor.source().contains("- [ ] "));
            }
        }
        assert_eq!(rt.state[1].editor.source(), host()[1].editor.source());
        assert_eq!(rt.state[1].changes, 4);
        assert_eq!(rt.state[1].editor.revision(), 4);
        assert_eq!(rt.state[0].changes, 0);
        assert!(!rt.state[0].editor.can_undo());
        assert_eq!(rt.state[0].editor.mode(), Mode::Hybrid);
    }
}
