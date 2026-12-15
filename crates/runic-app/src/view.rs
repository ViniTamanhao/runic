use super::{Action, App, InlineOp};
use rune::{Curve, Cx, El, TextStyle, Tx, col, row, text, text_input};
use runic_edit::{Mode, Theme};

const SIDEBAR_WIDTH: f32 = 240.;
const SMALL_LABEL: TextStyle = TextStyle::new(12., 500.);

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
    let doc_name = state
        .doc
        .path
        .as_ref()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Untitled".into());
    let title = match (&state.workspace, state.dirty()) {
        (Some(ws), true) => format!("{}  /  ●  {doc_name}", ws.name()),
        (Some(ws), false) => format!("{}  /  {doc_name}", ws.name()),
        (None, true) => format!("●  {doc_name}"),
        (None, false) => doc_name,
    };
    let mut header = bar()
        .border_sides([0., 0., 1., 0.], t.secondary.alpha(0.12))
        .child(button(
            "sidebar",
            "Files",
            state.explorer.visible,
            App::toggle_sidebar,
        ))
        .child(
            text(title)
                .px(6.)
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
            |s, tx| s.set_mode(Mode::Hybrid, tx),
        ))
        .child(button(
            "source",
            "Markdown",
            state.editor.mode() == Mode::Source,
            |s, tx| s.set_mode(Mode::Source, tx),
        ));
    header = header.child(button(
        "theme",
        if dark { "Light" } else { "Dark" },
        false,
        if dark {
            |s, _| s.set_dark(Some(false))
        } else {
            |s, _| s.set_dark(Some(true))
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
        let (message, confirm_label) = match action {
            Action::New => (
                "Discard unsaved edits and start a new document?".to_owned(),
                "Discard",
            ),
            Action::Open(_) => (
                "Discard unsaved edits and open the selected file?".to_owned(),
                "Discard",
            ),
            Action::OpenWorkspace(_) => (
                "Discard unsaved edits and switch workspace?".to_owned(),
                "Discard",
            ),
            Action::CloseWorkspace => (
                "Discard unsaved edits and close the workspace?".to_owned(),
                "Discard",
            ),
            Action::DeleteEntry(rel) => {
                let affects_dirty = state.dirty()
                    && state
                        .workspace
                        .as_ref()
                        .zip(state.doc.path.as_ref())
                        .is_some_and(|(ws, p)| {
                            crate::workspace::path_affected_by_delete(p, &ws.abs_path(rel))
                        });
                let msg = if affects_dirty {
                    format!(
                        "Delete {} from disk? Unsaved edits will stay open as Untitled.",
                        rel.display()
                    )
                } else {
                    format!("Delete {} from disk? This cannot be undone.", rel.display())
                };
                (msg, "Delete")
            }
            Action::Quit => ("Discard unsaved edits and quit?".to_owned(), "Discard"),
        };
        root = root.child(
            bar()
                .child(text(message).font(Theme::LABEL).color(t.ink).grow(1.))
                .child(button("cancel", "Cancel", true, App::escape))
                .child(button(
                    "discard",
                    confirm_label,
                    false,
                    App::confirm_pending,
                )),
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
    let page = col()
        .key("page")
        .grow(1.)
        .min_w(0.)
        .h_full()
        .items_center()
        .scroll(Default::default())
        .child(field);

    let mut body = row().w_full().grow(1.).min_h(0.);
    if state.explorer.visible {
        body = body.child(sidebar_view(state, t, motion));
    }
    root.child(body.child(page))
}

fn sidebar_view(state: &App, t: Theme, motion: Curve) -> El {
    let tool_btn = |key: &'static str, name: &'static str, action: fn(&mut App, &mut Tx)| {
        row()
            .key(key)
            .role("button")
            .label(name)
            .preserve_focus_on_press(true)
            .px(6.)
            .py(4.)
            .radius(Theme::RADIUS)
            .fill(t.wash)
            .hover_fill(t.accent.alpha(0.16))
            .hover_motion(motion, motion)
            .child(text(name).font(SMALL_LABEL).color(t.secondary))
            .on_press(action)
    };

    let mut panel = col()
        .key("explorer")
        .w(SIDEBAR_WIDTH)
        .shrink_by(0.)
        .h_full()
        .fill(t.wash)
        .border_sides([0., 1., 0., 0.], t.secondary.alpha(0.18));

    let Some(ws) = &state.workspace else {
        return panel
            .child(
                row()
                    .w_full()
                    .px(12.)
                    .py(10.)
                    .center_y()
                    .border_sides([0., 0., 1., 0.], t.secondary.alpha(0.12))
                    .child(
                        text("Workspace")
                            .font(Theme::LABEL)
                            .color(t.ink)
                            .grow(1.)
                            .min_w(0.),
                    ),
            )
            .child(
                col()
                    .w_full()
                    .px(12.)
                    .py(16.)
                    .gap(10.)
                    .child(
                        text("No workspace open. Open a local folder to browse Markdown notes.")
                            .font(SMALL_LABEL)
                            .color(t.secondary),
                    )
                    .child(
                        row()
                            .key("ws-open-empty")
                            .role("button")
                            .label("Open Workspace")
                            .preserve_focus_on_press(true)
                            .px(10.)
                            .py(6.)
                            .radius(Theme::RADIUS)
                            .fill(t.accent.alpha(0.14))
                            .hover_fill(t.accent.alpha(0.22))
                            .hover_motion(motion, motion)
                            .child(text("Open Workspace").font(Theme::LABEL).color(t.accent))
                            .on_press(App::pick_workspace),
                    ),
            );
    };

    // Workspace header with name, switch and close.
    panel = panel.child(
        row()
            .w_full()
            .px(10.)
            .py(8.)
            .center_y()
            .gap(2.)
            .border_sides([0., 0., 1., 0.], t.secondary.alpha(0.12))
            .child(
                text(ws.name().to_owned())
                    .key("ws-name")
                    .font(Theme::LABEL)
                    .color(t.ink)
                    .single_line()
                    .truncate_fade()
                    .min_w(0.)
                    .grow(1.),
            )
            .child(tool_btn("ws-open", "Switch", App::pick_workspace))
            .child(tool_btn("ws-close", "Close", |s, tx| {
                s.request(Action::CloseWorkspace, tx)
            })),
    );

    // Primary file-management toolbar.
    panel = panel.child(
        row()
            .w_full()
            .px(8.)
            .py(6.)
            .gap(2.)
            .border_sides([0., 0., 1., 0.], t.secondary.alpha(0.10))
            .child(tool_btn("ws-new-file", "+ File", App::start_create_file))
            .child(tool_btn("ws-new-dir", "+ Folder", App::start_create_dir))
            .child(tool_btn("ws-refresh", "Refresh", |s, _| {
                s.refresh_workspace()
            })),
    );

    // Contextual selection actions.
    if state.explorer.selected.is_some() {
        panel = panel.child(
            row()
                .w_full()
                .px(8.)
                .py(4.)
                .gap(2.)
                .border_sides([0., 0., 1., 0.], t.secondary.alpha(0.10))
                .child(tool_btn("ws-rename", "Rename", App::start_rename_selected))
                .child(tool_btn("ws-move", "Move", App::start_move_selected))
                .child(tool_btn(
                    "ws-delete",
                    "Delete",
                    App::request_delete_selected,
                )),
        );
    }

    // Inline prompt for create / rename / move.
    if let Some(op) = &state.explorer.inline {
        let (prompt, placeholder) = match op {
            InlineOp::CreateFile { parent } => (
                if parent.as_os_str().is_empty() {
                    "New Markdown file".to_owned()
                } else {
                    format!("New file in {}", parent.display())
                },
                "note.md",
            ),
            InlineOp::CreateDir { parent } => (
                if parent.as_os_str().is_empty() {
                    "New folder".to_owned()
                } else {
                    format!("New folder in {}", parent.display())
                },
                "folder",
            ),
            InlineOp::Rename { target, .. } => (format!("Rename {}", target.display()), "new-name"),
            InlineOp::Move { target, .. } => (
                format!("Move {} to folder", target.display()),
                "subfolder (empty = root)",
            ),
        };
        panel = panel.child(
            col()
                .w_full()
                .px(8.)
                .py(6.)
                .gap(4.)
                .border_sides([0., 0., 1., 0.], t.secondary.alpha(0.12))
                .child(
                    text(prompt)
                        .font(SMALL_LABEL)
                        .color(t.secondary)
                        .single_line()
                        .truncate_fade(),
                )
                .child(
                    text_input(&state.explorer.input, Theme::LABEL)
                        .key("explorer-input")
                        .label("Workspace entry name")
                        .placeholder(placeholder, t.secondary)
                        .single_line()
                        .w_full()
                        .px(8.)
                        .py(5.)
                        .fill(t.paper)
                        .radius(Theme::RADIUS)
                        .color(t.ink)
                        .caret(t.caret, t.selection)
                        .on_edit(|s: &mut App| &mut s.explorer.input),
                )
                .child(
                    row()
                        .gap(4.)
                        .child(tool_btn("ws-inline-ok", "Confirm", App::commit_inline))
                        .child(tool_btn("ws-inline-cancel", "Cancel", App::cancel_inline)),
                ),
        );
    }

    // Workspace tree.
    let active_rel = state.doc.path.as_ref().and_then(|p| ws.relative_path(p));
    let rows = ws.visible_rows();

    let mut list = col()
        .key("explorer-scroll")
        .w_full()
        .grow(1.)
        .min_h(0.)
        .px(6.)
        .py(6.)
        .gap(1.)
        .scroll(Default::default());

    if rows.is_empty() {
        list = list.child(
            col()
                .w_full()
                .px(8.)
                .py(12.)
                .gap(4.)
                .child(
                    text("No Markdown files")
                        .font(Theme::LABEL)
                        .color(t.secondary),
                )
                .child(
                    text("Use + File or + Folder to begin.")
                        .font(SMALL_LABEL)
                        .color(t.secondary),
                ),
        );
    } else {
        for (idx, item) in rows.into_iter().enumerate() {
            let is_active = !item.is_dir && active_rel.as_ref() == Some(&item.rel);
            let is_selected = state.explorer.selected.as_ref() == Some(&item.rel);
            let prefix = if item.is_dir {
                if item.expanded { "▾ " } else { "▸ " }
            } else {
                "  "
            };
            let display = if item.unreadable {
                format!("{prefix}{} (unreadable)", item.name)
            } else {
                format!("{prefix}{}", item.name)
            };
            let fill = if is_active {
                t.accent.alpha(0.16)
            } else if is_selected {
                t.accent.alpha(0.08)
            } else {
                t.wash
            };
            let fg = if item.unreadable {
                t.code
            } else if is_active {
                t.accent
            } else {
                t.ink
            };
            let rel = item.rel.clone();
            let indent = 8. + (item.depth as f32) * 14.;
            list = list.child(
                row()
                    .key(format!("tree-row-{idx}"))
                    .role("treeitem")
                    .label(item.name)
                    .checked(is_active || is_selected)
                    .preserve_focus_on_press(true)
                    .w_full()
                    .pl(indent)
                    .pr(8.)
                    .py(5.)
                    .radius(Theme::RADIUS)
                    .fill(fill)
                    .hover_fill(t.accent.alpha(0.14))
                    .hover_motion(motion, motion)
                    .child(
                        text(display)
                            .font(Theme::LABEL)
                            .color(fg)
                            .single_line()
                            .truncate_fade()
                            .min_w(0.)
                            .grow(1.),
                    )
                    .on_press(move |s: &mut App, tx: &mut Tx| s.activate_row(rel.clone(), tx)),
            );
        }
    }

    let tree = col()
        .key("explorer-tree")
        .role("tree")
        .label("Workspace files")
        .focusable(true)
        .focus_ring(1.5, -1.5, t.accent.alpha(0.6))
        .w_full()
        .grow(1.)
        .min_h(0.)
        .child(list);

    panel.child(tree)
}
