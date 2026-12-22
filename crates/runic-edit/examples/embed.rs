//! Minimal standalone host embedding `runic-edit` without `runic-app`.
//!
//! Run with `just example` from the development shell.
use rune::{AppSpec, Cx, El, Key, KeyEvent, Tx, col, row, text};
use runic_edit::{Command, Editor, Mode, Theme};

const SAMPLE: &str = "\
# Embedded Runic Editor

This host depends only on **runic-edit** and *Rune*.

- [ ] Press `Ctrl+B`, `Ctrl+I`, `Ctrl+K`, `` Ctrl+` `` or `Ctrl+1..6`
- [ ] Toggle **Live Preview** and **Markdown** with `Ctrl+E`
- [ ] Search with `Ctrl+F` (`Alt+C` toggles case)

> Inactive syntax is concealed from layout and reveals when edited.

```rust
let mut editor = Editor::new(\"# Hello\");
editor.execute(Command::ToggleBold);
```
";

struct Host {
    editor: Editor,
    changes: usize,
}

impl Host {
    fn new() -> Self {
        Self {
            editor: Editor::new(SAMPLE),
            changes: 0,
        }
    }

    fn on_change(&mut self, _: &mut Tx) {
        self.changes += 1;
    }

    fn on_key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        if self.editor.handle_search_key(event, tx) {
            return true;
        }
        if self.editor.is_composing() || self.editor.search().is_composing() {
            return false;
        }
        match event.key {
            Key::Command('f') if !event.mods.shift => {
                self.editor.open_search(tx);
                true
            }
            Key::Command('e') if !event.mods.shift => {
                self.editor.toggle_mode_and_follow(tx);
                true
            }
            _ => false,
        }
    }
}

fn view(host: &Host, cx: &mut Cx<Host>) -> El {
    let t = Theme::new(cx.system_dark());
    let btn = |key: &'static str, label: &'static str, active: bool, f: fn(&mut Host, &mut Tx)| {
        row()
            .key(key)
            .role("button")
            .label(label)
            .checked(active)
            .preserve_focus_on_press(true)
            .px(8.)
            .py(5.)
            .radius(Theme::RADIUS)
            .fill(if active {
                t.accent.alpha(0.14)
            } else {
                t.paper
            })
            .hover_fill(t.accent.alpha(0.2))
            .child(text(label).font(Theme::LABEL).color(if active {
                t.accent
            } else {
                t.secondary
            }))
            .on_press(f)
    };

    let status = format!(
        "rev {} · {} bytes · {} changes",
        host.editor.revision(),
        host.editor.source().len(),
        host.changes
    );

    let header = row()
        .w_full()
        .px(14.)
        .py(8.)
        .center_y()
        .gap(4.)
        .child(text(status).font(Theme::LABEL).color(t.secondary).grow(1.))
        .child(btn("bold", "Bold", false, |s, tx| {
            if s.editor.execute(Command::ToggleBold) {
                s.on_change(tx);
            }
        }))
        .child(btn("italic", "Italic", false, |s, tx| {
            if s.editor.execute(Command::ToggleItalic) {
                s.on_change(tx);
            }
        }))
        .child(btn("code", "Code", false, |s, tx| {
            if s.editor.execute(Command::ToggleInlineCode) {
                s.on_change(tx);
            }
        }))
        .child(btn("task", "Task", false, |s, tx| {
            if s.editor.execute(Command::ToggleTask) {
                s.on_change(tx);
            }
        }))
        .child(btn(
            "find",
            "Find",
            host.editor.search().is_open(),
            |s, tx| s.editor.open_search(tx),
        ))
        .child(btn(
            "hybrid",
            "Live Preview",
            host.editor.mode() == Mode::Hybrid,
            |s, tx| s.editor.set_mode_and_follow(Mode::Hybrid, tx),
        ))
        .child(btn(
            "source",
            "Markdown",
            host.editor.mode() == Mode::Source,
            |s, tx| s.editor.set_mode_and_follow(Mode::Source, tx),
        ));

    let mut root = col()
        .key("embed-shell")
        .w_full()
        .h_full()
        .fill(t.paper)
        .on_mount(|s: &mut Host, tx| s.editor.focus(tx))
        .on_key_preview(Host::on_key)
        .child(header);

    if host.editor.search().is_open() {
        let total = host.editor.search().matches().len();
        let cur = host.editor.search().current_index().map_or(0, |i| i + 1);
        root = root.child(
            row()
                .w_full()
                .px(14.)
                .py(6.)
                .center_y()
                .gap(4.)
                .child(host.editor.search_input(|s: &mut Host| &mut s.editor, t))
                .child(
                    text(format!("{cur} / {total}"))
                        .px(6.)
                        .font(Theme::LABEL)
                        .color(t.secondary),
                )
                .child(btn(
                    "case",
                    "Match case",
                    host.editor.search().case_sensitive(),
                    |s, tx| s.editor.toggle_search_case(tx),
                ))
                .child(btn("prev", "Prev", false, |s, tx| s.editor.prev_match(tx)))
                .child(btn("next", "Next", false, |s, tx| s.editor.next_match(tx)))
                .child(btn("close", "Close", false, |s, tx| {
                    s.editor.close_search(tx)
                })),
        );
    }

    root.child(
        col()
            .key("page")
            .w_full()
            .grow(1.)
            .min_h(0.)
            .items_center()
            .scroll(Default::default())
            .child(
                host.editor
                    .view(|s: &mut Host| &mut s.editor, t)
                    .on_change(Host::on_change)
                    .build(),
            ),
    )
}

fn main() {
    rune::run(AppSpec::new(
        "Runic Embed Example",
        (800., 620.),
        Host::new,
        view,
    ));
}
