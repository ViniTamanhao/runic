use super::{Action, App};
use rune::{Curve, Cx, El, TextHighlight, Tx, col, row, text, text_input};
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
        .child(button("find", "Find", state.find.is_some(), App::search))
        .child(button(
            "hybrid",
            "Hybrid",
            state.mode == Mode::Hybrid,
            |s, _| s.mode = Mode::Hybrid,
        ))
        .child(button(
            "source",
            "Source",
            state.mode == Mode::Source,
            |s, _| s.mode = Mode::Source,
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
        .on_mount(|_: &mut App, tx| tx.focus("editor", false))
        .on_key_preview(App::key)
        .child(header);
    let mut field = state
        .cache
        .editor(&state.edit, |s: &mut App| &mut s.edit, state.mode, t)
        .key("editor")
        .label("Markdown source")
        .w_full()
        .max_w(Theme::WIDTH)
        .grow(1.)
        .padding(Theme::GUTTER)
        .placeholder("Start writing…", t.secondary)
        .on_input_change(App::changed);
    if let Some(f) = &state.find {
        let total = f.hits.len();
        let count = if total == 0 { 0 } else { f.index + 1 };
        root = root.child(
            bar()
                .child(
                    text_input(&f.query, Theme::LABEL)
                        .key("query")
                        .label("Find in document")
                        .placeholder("Find in document", t.secondary)
                        .single_line()
                        .grow(1.)
                        .min_w(0.)
                        .px(10.)
                        .py(6.)
                        .fill(t.wash)
                        .radius(Theme::RADIUS)
                        .color(t.ink)
                        .caret(t.caret, t.selection)
                        .on_edit(|s: &mut App| &mut s.find.as_mut().unwrap().query)
                        .on_input_change(App::refresh),
                )
                .child(
                    text(format!("{count} / {total}"))
                        .px(8.)
                        .font(Theme::LABEL)
                        .color(t.secondary),
                )
                .child(button("case", "Match case", f.sensitive, App::case))
                .child(button("prev", "Previous", false, |s, tx| s.step(true, tx)))
                .child(button("next", "Next", false, |s, tx| s.step(false, tx)))
                .child(button("close", "Close", false, App::escape)),
        );
        field = field.text_highlights(f.hits.iter().enumerate().map(|(i, r)| {
            if i == f.index {
                TextHighlight::new(r.clone(), t.accent.alpha(0.42)).key("current")
            } else {
                TextHighlight::new(r.clone(), t.code.alpha(0.22))
            }
        }));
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
