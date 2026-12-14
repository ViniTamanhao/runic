use super::{Action, App};
use rune::{Curve, Cx, El, Tx, col, row, text};
use runic_edit::{Mode, Theme};

pub(super) fn view(state: &App, cx: &mut Cx<App>) -> El {
    let dark = state.dark.unwrap_or_else(|| cx.system_dark());
    let t = Theme::new(dark);
    let motion = Curve::linear(if cx.is_reduced_motion() {
        0.
    } else {
        Theme::HOVER_SECONDS
    });
    let button =
        |key: &'static str, name: &'static str, active: bool, action: fn(&mut App, &mut Tx)| {
            row()
                .key(key)
                .role("button")
                .label(name)
                .checked(active)
                .preserve_focus_on_press(true)
                .px(8.)
                .py(6.)
                .radius(Theme::RADIUS)
                .fill(if active {
                    t.accent.alpha(0.12)
                } else {
                    t.paper
                })
                .hover_fill(t.accent.alpha(0.18))
                .hover_motion(motion, motion)
                .child(text(name).font(Theme::LABEL).color(if active {
                    t.accent
                } else {
                    t.secondary
                }))
                .on_press(action)
        };
    let bar = || row().w_full().px(16.).py(9.).center_y().gap(2.);
    let name = state
        .doc
        .path
        .as_ref()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Untitled".into());
    let mut header = bar()
        .child(
            text(if state.dirty() {
                format!("●  {name}")
            } else {
                name
            })
            .font(Theme::LABEL)
            .color(t.accent)
            .single_line()
            .truncate_fade()
            .min_w(0.)
            .grow(1.),
        )
        .child(button("new", "New", false, |s, tx| {
            s.request(Action::New, tx)
        }))
        .child(button("open", "Open", false, |s, tx| s.pick(false, tx)))
        .child(button("save", "Save", false, App::save))
        .child(button("save-as", "Save As", false, |s, tx| {
            s.pick(true, tx)
        }))
        .child(button(
            "find",
            "Find",
            state.editor.search().is_open(),
            App::search,
        ))
        .child(button(
            "hybrid",
            "Live Preview",
            state.editor.mode() == Mode::Hybrid,
            |s, tx| s.editor.set_mode_and_follow(Mode::Hybrid, tx),
        ))
        .child(button(
            "source",
            "Markdown",
            state.editor.mode() == Mode::Source,
            |s, tx| s.editor.set_mode_and_follow(Mode::Source, tx),
        ));
    header = header.child(button(
        "theme",
        if dark { "Light" } else { "Dark" },
        false,
        if dark {
            |s, _| s.dark = Some(false)
        } else {
            |s, _| s.dark = Some(true)
        },
    ));
    let mut root = col()
        .key("shell")
        .w_full()
        .h_full()
        .fill(t.paper)
        .on_mount(|s: &mut App, tx| s.editor.focus(tx))
        .on_key_preview(App::key)
        .child(header);
    if state.editor.search().is_open() {
        let search = state.editor.search();
        let total = search.matches().len();
        let count = search.current_index().map_or(0, |i| i + 1);
        root = root.child(
            bar()
                .child(state.editor.search_input(|s: &mut App| &mut s.editor, t))
                .child(
                    text(format!("{count} / {total}"))
                        .px(8.)
                        .font(Theme::LABEL)
                        .color(t.secondary),
                )
                .child(button(
                    "case",
                    "Match case",
                    search.case_sensitive(),
                    |s, tx| s.editor.toggle_search_case(tx),
                ))
                .child(button("prev", "Previous", false, |s, tx| {
                    s.editor.prev_match(tx)
                }))
                .child(button("next", "Next", false, |s, tx| {
                    s.editor.next_match(tx)
                }))
                .child(button("close", "Close", false, App::escape)),
        );
    }
    if let Some(action) = &state.pending {
        let message = match action {
            Action::New => "Discard unsaved edits and start a new document?",
            Action::Open(_) => "Discard unsaved edits and open the selected file?",
            Action::Quit => "Discard unsaved edits and quit?",
        };
        root = root.child(
            bar()
                .child(text(message).font(Theme::LABEL).color(t.ink).grow(1.))
                .child(button("cancel", "Cancel", true, App::escape))
                .child(button("discard", "Discard", false, App::discard)),
        );
    } else if let Some(error) = &state.error {
        root = root.child(
            bar()
                .child(
                    text(error.clone())
                        .font(Theme::LABEL)
                        .color(t.code)
                        .grow(1.)
                        .min_w(0.),
                )
                .child(button("dismiss", "Dismiss", false, App::escape)),
        );
    } else if let Some(draft) = &state.recovery.offer {
        let name = draft
            .doc
            .path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "Untitled".into());
        root = root.child(
            bar()
                .fill(t.wash)
                .child(
                    text(format!(
                        "Interrupted draft · {name} · {} bytes",
                        draft.text.len()
                    ))
                    .font(Theme::LABEL)
                    .color(t.ink)
                    .grow(1.)
                    .min_w(0.),
                )
                .child(button("recover", "Recover", true, App::recover))
                .child(button("later", "Later", false, App::escape))
                .child(button("forget", "Discard", false, App::forget)),
        );
    }
    let field = state
        .editor
        .view(|s: &mut App| &mut s.editor, t)
        .on_change(App::changed)
        .build();
    root.child(
        col()
            .key("page")
            .w_full()
            .grow(1.)
            .min_h(0.)
            .items_center()
            .scroll(Default::default())
            .child(field),
    )
}
