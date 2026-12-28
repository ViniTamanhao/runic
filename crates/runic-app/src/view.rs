use super::{Action, App, DragEntry, InlineOp, icons, themes::Effects};
use rune::{Anim, Cx, DragAutoScroll, El, ScrollPos, Tx, col, icon, memo, row, text, text_input};
use runic_edit::{Mode, Theme};
use std::{
    fmt::Write as _,
    hash::{Hash, Hasher},
};

struct StackKey {
    buf: [u8; 32],
    len: usize,
}

impl StackKey {
    fn new(prefix: &str, num: u64) -> Self {
        let mut out = Self {
            buf: [0; 32],
            len: 0,
        };
        let _ = write!(&mut out, "{prefix}{num}");
        out
    }

    fn as_str(&self) -> &str {
        // SAFETY: only ASCII prefix and base-10 digits are written into `buf`.
        std::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

impl std::fmt::Write for StackKey {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let bytes = s.as_bytes();
        let avail = self.buf.len() - self.len;
        let n = bytes.len().min(avail);
        self.buf[self.len..self.len + n].copy_from_slice(&bytes[..n]);
        self.len += n;
        Ok(())
    }
}

fn theme_hash(t: Theme) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    t.body.hash(&mut h);
    t.label.hash(&mut h);
    t.mono.hash(&mut h);
    t.mono_size.map(f32::to_bits).hash(&mut h);
    t.width.to_bits().hash(&mut h);
    t.gutter.to_bits().hash(&mut h);
    t.radius.to_bits().hash(&mut h);
    t.border.to_bits().hash(&mut h);
    t.gap.to_bits().hash(&mut h);
    t.paper.hash(&mut h);
    t.ink.hash(&mut h);
    t.secondary.hash(&mut h);
    t.accent.hash(&mut h);
    t.syntax.hash(&mut h);
    t.code.hash(&mut h);
    t.wash.hash(&mut h);
    t.caret.hash(&mut h);
    t.selection.hash(&mut h);
    h.finish()
}

const SIDEBAR_WIDTH: f32 = 240.;
const HEADER_HEIGHT: f32 = 46.;
const TAB_HEIGHT: f32 = 32.;
const TAB_RADIUS: f32 = 10.;
const TAB_INSET: f32 = 16.;
const TAB_BASE: f32 = 4.;
const TAB_CLOSE: f32 = 26.;
const ICON_SIZE: f32 = 16.;
const DOT: f32 = 6.;
// Keep all toolbar controls centered on the tab label above the curved base.
const CONTROL_OFFSET: f32 = HEADER_HEIGHT - TAB_HEIGHT - TAB_BASE;
const SIDEBAR_ROW: f32 = 28.;

pub(super) fn view(state: &App, cx: &mut Cx<App>) -> El {
    let dark = state.dark.unwrap_or_else(|| cx.system_dark());
    let t = state.themes[dark as usize];
    cx.focus_ring(Theme::FOCUS_WIDTH, Theme::FOCUS_INSET, t.accent);
    cx.press_on_return();
    let root = col()
        .key("shell")
        .motion(rune::Spring::NONE)
        .w_full()
        .h_full()
        .fill(t.paper)
        .on_mount(|s: &mut App, tx: &mut Tx| s.focus_active(tx))
        .on_key_preview(App::key);
    let effects = Effects::resolve(
        state.config.effective(),
        cx.is_reduced_motion(),
        cx.blur_allowed() && !cx.system_reduced_transparency(),
    );
    let motion = effects.feedback();
    let width = cx.window_size().0;
    let sidebar = state.explorer.visible;
    // Reserve space for a full tab and its close button before adding mode labels.
    let tab_width = if width < 580. {
        94
    } else if sidebar && width < 700. {
        118
    } else {
        176
    };
    let compact = width < if sidebar { 860. } else { 700. };
    let button =
        |key: &'static str, name: &'static str, active: bool, action: fn(&mut App, &mut Tx)| {
            let symbol = match key {
                "sidebar" => Some(&icons::FILES),
                "file-menu" => Some(&icons::FOLDER),
                "hybrid" if compact => Some(&icons::PREVIEW),
                "source" if compact => Some(&icons::SOURCE),
                "find" => Some(&icons::SEARCH),
                "settings" => Some(&icons::SETTINGS),
                "theme" => Some(&icons::APPEARANCE),
                "prev" => Some(&icons::UP),
                "next" => Some(&icons::DOWN),
                "close" => Some(&icons::CLOSE),
                _ => None,
            };
            let fg = if active { t.accent } else { t.ink };
            let mut control = row()
                .key(key)
                .role("button")
                .focusable(true)
                .label(name)
                .preserve_focus_on_press(true)
                .center_y()
                .gap(t.space(1.5))
                .px(8.)
                .h(if matches!(key, "hybrid" | "source") {
                    26.
                } else {
                    30.
                })
                .radius(t.radius)
                .focus_ring(Theme::FOCUS_WIDTH, Theme::FOCUS_INSET, t.accent)
                .hover_fill(t.hover())
                .hover_motion(motion, motion)
                .on_press(move |s: &mut App, tx: &mut Tx| {
                    s.dismiss_inline_rename();
                    action(s, tx);
                });
            if matches!(key, "source" | "hybrid" | "case" | "find" | "sidebar") {
                control = control.checked(active);
            }
            if active {
                control = control.fill(t.selection);
            }
            if let Some(symbol) = symbol {
                control = control.child(icon(symbol, 16.).color(fg));
                let help = match key {
                    "theme" => format!("Switch to {name} theme"),
                    "sidebar" => format!(
                        "Toggle sidebar · {}Shift+B",
                        crate::platform::PRIMARY_MOD_LABEL
                    ),
                    "find" => format!("Find in document · {}F", crate::platform::PRIMARY_MOD_LABEL),
                    _ => name.to_owned(),
                };
                return control.help(help);
            }
            let caption = if key == "case" {
                control = control.help(name);
                "Aa"
            } else {
                name
            };
            control.child(text(caption).font(t.label).color(fg))
        };
    let bar = || effects.overlay(row().w_full().px(12.).py(8.).center_y().gap(t.gap));
    let active_doc = state.active_doc();
    let mut files = row()
        .key("file-controls")
        .pt(CONTROL_OFFSET)
        .h(HEADER_HEIGHT)
        .px(6.)
        .gap(t.space(0.5))
        .center_y()
        .child(button(
            "sidebar",
            "Files",
            state.explorer.visible,
            App::toggle_sidebar,
        ));
    if sidebar {
        files = files
            .w(SIDEBAR_WIDTH)
            .shrink_by(0.)
            .border_sides([0., t.border, 0., 0.], t.divider());
        let title = if let Some(ws) = &state.workspace {
            row()
                .key("workspace-menu")
                .role("button")
                .label(ws.name().to_owned())
                .has_popup(rune::HasPopup::Menu)
                .expanded(matches!(state.menu, Some(Menu::Workspace)))
                .help(format!("{} · Workspace actions", ws.name()))
                .focusable(true)
                .preserve_focus_on_press(true)
                .hover_fill(t.hover())
                .hover_motion(motion, motion)
                .radius(t.radius)
                .grow(1.)
                .min_w(0.)
                .px(6.)
                .h(28.)
                .center_y()
                .gap(t.space(1.5))
                .child(
                    text(ws.name().to_owned())
                        .key("ws-name")
                        .font(t.interface(Theme::SECTION))
                        .color(t.ink)
                        .single_line()
                        .truncate_fade()
                        .min_w(0.),
                )
                .child(icon(&icons::DOWN, 13.).color(t.secondary))
                .on_press(|s: &mut App, tx: &mut Tx| Menu::Workspace.open(s, tx))
        } else {
            text("Workspace")
                .font(t.interface(Theme::SECTION))
                .color(t.ink)
                .px(6.)
                .grow(1.)
        };
        files = files.child(title);
    }
    files = files.child(button("settings", "Settings", false, App::open_settings));
    files = files.child(
        button("file-menu", "File", false, |s, tx| Menu::File.open(s, tx))
            .has_popup(rune::HasPopup::Menu)
            .expanded(matches!(state.menu, Some(Menu::File))),
    );
    let mut header = row()
        .key("header")
        .instant_changes()
        .w_full()
        .h(HEADER_HEIGHT)
        .pr(8.)
        .center_y()
        .fill(t.wash)
        .child(files);
    if let Some(open) = active_doc {
        let mode = open.editor.mode();
        header = header
            .child(tab_bar_view(state, t, effects, tab_width).mr(2.))
            .child(
                button("find", "Find", open.editor.search().is_open(), |s, tx| {
                    if s.active_doc().is_some_and(|d| d.editor.search().is_open()) {
                        tx.animated();
                        s.active_editor_mut().close_search(tx);
                    } else {
                        s.search(tx);
                    }
                })
                .mt(CONTROL_OFFSET),
            )
            .child(
                row()
                    .mt(CONTROL_OFFSET)
                    .gap(t.space(0.25))
                    .mx(2.)
                    .px(2.)
                    .py(2.)
                    .radius(t.radius + 2.)
                    .fill(t.paper)
                    .child(button(
                        "hybrid",
                        "Live Preview",
                        mode == Mode::Hybrid,
                        |s, tx| s.set_mode(Mode::Hybrid, tx),
                    ))
                    .child(button(
                        "source",
                        "Markdown",
                        mode == Mode::Source,
                        |s, tx| s.set_mode(Mode::Source, tx),
                    )),
            );
    } else {
        header = header.child(row().grow(1.));
    }
    let mut root = root.child(
        header.child(
            button(
                "theme",
                if dark { "Light" } else { "Dark" },
                false,
                if dark {
                    |s, tx| s.set_dark(Some(false), tx)
                } else {
                    |s, tx| s.set_dark(Some(true), tx)
                },
            )
            .mt(CONTROL_OFFSET),
        ),
    );

    if let Some(error) = &state.error {
        root = root.child(
            bar()
                .key("error-bar")
                .fill(t.wash)
                .child(
                    text(error.clone())
                        .wrap_anywhere()
                        .font(t.label)
                        .color(t.code)
                        .grow(1.)
                        .min_w(0.),
                )
                .child(button("dismiss", "Dismiss", false, App::escape)),
        );
    } else if let Some(draft) = state.recovery.current_offer() {
        let count = state.recovery.offers.len();
        let name = draft
            .doc
            .path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "Untitled".into());
        let msg = if count == 1 {
            format!("Interrupted draft · {name} · {} bytes", draft.text.len())
        } else {
            format!(
                "Interrupted drafts ({count} remaining) · {name} · {} bytes",
                draft.text.len()
            )
        };
        let mut banner = bar().key("recovery-bar").fill(t.wash).child(
            text(msg.clone())
                .max_lines(2)
                .help_when_truncated(msg)
                .wrap_anywhere()
                .font(t.label)
                .color(t.ink)
                .grow(1.)
                .min_w(0.),
        );
        if count > 1 {
            banner = banner.child(button("recover-all", "Recover All", true, App::recover_all));
        }
        banner = banner
            .child(button("recover", "Recover", count == 1, App::recover_one))
            .child(button("later", "Later", false, App::escape))
            .child(button("forget", "Discard", false, App::forget));
        root = root.child(banner);
    }

    let mut editor_pane = col()
        .key("workspace-pane")
        .grow(1.)
        .min_w(0.)
        .h_full()
        .min_h(0.);

    if let Some(open) = active_doc {
        if open.external && state.error.is_none() {
            let message = if open.dirty() {
                "Disk conflict · Edits kept · Save As a new file"
            } else {
                "File changed or unavailable · Buffer kept"
            };
            let mut banner = bar().key("external-bar").child(
                text(message)
                    .wrap_anywhere()
                    .font(t.label)
                    .color(t.code)
                    .grow(1.)
                    .min_w(0.),
            );
            if !open.dirty() {
                banner = banner.child(button("reload", "Reload", false, App::reload_external));
            }
            editor_pane = editor_pane.child(banner);
        }
        if open.editor.search().is_open() {
            let search = open.editor.search();
            let total = search.matches().len();
            let count = search.current_index().map_or(0, |i| i + 1);
            editor_pane = editor_pane.child(
                effects
                    .search(
                        row()
                            .key("find-bar")
                            .w_full()
                            .center_y()
                            .gap(t.gap)
                            .px(8.)
                            .py(4.)
                            .radius(t.radius + 3.),
                        t,
                    )
                    .max_w(570.)
                    .mx(8.)
                    .my(6.)
                    .child(icon(&icons::SEARCH, 16.).color(t.secondary))
                    .child(open.editor.search_input(App::active_editor_mut, t))
                    .child(
                        text(format!("{count} / {total}"))
                            .px(8.)
                            .font(t.label)
                            .color(t.secondary),
                    )
                    .child(button(
                        "case",
                        "Match case",
                        search.case_sensitive(),
                        |s, tx| s.active_editor_mut().toggle_search_case(tx),
                    ))
                    .child(button("prev", "Previous", false, |s, tx| {
                        s.active_editor_mut().prev_match(tx)
                    }))
                    .child(button("next", "Next", false, |s, tx| {
                        s.active_editor_mut().next_match(tx)
                    }))
                    .child(button("close", "Close", false, App::escape)),
            );
        }

        let field = open
            .editor
            .view(App::active_editor_mut, t)
            .on_change(App::changed)
            .build();
        let scroll_cell = open.scroll.clone();
        let page = col()
            .key("page")
            .grow(1.)
            .min_w(0.)
            .min_h(0.)
            .h_full()
            .items_center()
            .scroll(Default::default())
            .on_scroll_offset(move |at: ScrollPos| {
                scroll_cell.set((f64::from(at.offset[0]), f64::from(at.offset[1])));
            })
            .child(field);
        editor_pane = editor_pane.child(page);
    } else {
        editor_pane = editor_pane.child(empty_state_view(state, t, motion));
    }

    // Keep banners clickable on the first frame, before a moving page can intercept them.
    let mut body = row().key("body").w_full().grow(1.).min_h(0.);
    if state.explorer.visible {
        body = body.child(effects.sidebar(sidebar_view(state, t, effects)));
    }
    root = root.child(body.child(editor_pane));
    if let Some(panel) = &state.nav.panel {
        let (w, h) = cx.window_size();
        let inset = if w < 700. { 12. } else { 32. };
        let width = (w - 2. * inset).min(880.);
        let height = (h - 2. * inset).min(556.);
        let palette = navigation_view(panel, t, motion, (width, height))
            .w(width)
            .h(height)
            .absolute((w - width) / 2., (h - height) * 0.38)
            .radius(t.radius + 6.)
            .role("dialog")
            .label("Workspace navigation")
            .on_key_preview(App::navigation_key)
            .modal_tx(true, App::dismiss_navigation);
        root = root.child(effects.search(palette, t));
    }
    if let Some(menu) = &state.menu {
        root = root.child(menu.render(state, t, effects));
    }
    if let Some(action) = &state.pending {
        root = root.child(confirm_dialog_view(
            state,
            action,
            t,
            dark,
            effects,
            cx.window_size(),
        ));
    }
    root
}

fn confirm_dialog_view(
    state: &App,
    action: &Action,
    t: Theme,
    dark: bool,
    effects: Effects,
    (window_w, _): (f32, f32),
) -> El {
    let motion = effects.feedback();
    let danger = Effects::destructive(t);
    #[derive(Clone, Copy)]
    enum Kind {
        Primary,
        Secondary,
        Destructive,
    }
    let dialog_btn = |key: &'static str,
                      label: &'static str,
                      kind: Kind,
                      is_default: bool,
                      run: fn(&mut App, &mut Tx)| {
        let (fg, bg, hover) = match kind {
            Kind::Primary => (t.accent, t.selection, t.accent.alpha(0.16)),
            Kind::Secondary => (t.ink, t.wash, t.hover()),
            Kind::Destructive => (danger, danger.alpha(0.10), danger.alpha(0.18)),
        };
        let mut el = row()
            .key(key)
            .role("button")
            .focusable(true)
            .label(label)
            .center()
            .px(14.)
            .h(32.)
            .radius(t.radius)
            .fill(bg)
            .hover_fill(hover)
            .hover_motion(motion, motion)
            .focus_ring(Theme::FOCUS_WIDTH, Theme::FOCUS_INSET, t.accent)
            .child(text(label).font(t.label).color(fg))
            .on_press(run);
        if is_default {
            el = el.default_button();
        }
        el
    };

    let (title, detail, actions): (String, String, El) = match action {
        Action::CloseTab(id) => {
            let name = state
                .docs
                .iter()
                .find(|d| d.id == *id)
                .map(|d| d.base_name())
                .unwrap_or_else(|| "Untitled".into());
            let title = format!("Save changes to {name}?");
            let detail =
                format!("Your changes to {name} will be lost if you close without saving.");
            let actions = row()
                .w_full()
                .pt(4.)
                .center_y()
                .gap(t.space(2.))
                .child(dialog_btn(
                    "discard",
                    "Discard",
                    Kind::Destructive,
                    false,
                    App::confirm_pending,
                ))
                .child(row().grow(1.))
                .child(dialog_btn(
                    "cancel",
                    "Cancel",
                    Kind::Secondary,
                    false,
                    App::escape,
                ))
                .child(dialog_btn(
                    "save-close",
                    "Save",
                    Kind::Primary,
                    true,
                    App::save_and_close_pending,
                ));
            (title, detail, actions)
        }
        Action::OpenWorkspace(_) => {
            let n = state.dirty_count();
            let detail = if n == 1 {
                let name = state
                    .docs
                    .iter()
                    .find(|d| d.dirty())
                    .map(|d| d.base_name())
                    .unwrap_or_else(|| "1 document".into());
                format!("Unsaved changes in {name} will be discarded if you switch workspaces.")
            } else {
                format!(
                    "Unsaved changes in {n} documents will be discarded if you switch workspaces."
                )
            };
            let actions = row()
                .w_full()
                .pt(4.)
                .center_y()
                .gap(t.space(2.))
                .child(row().grow(1.))
                .child(dialog_btn(
                    "cancel",
                    "Cancel",
                    Kind::Primary,
                    true,
                    App::escape,
                ))
                .child(dialog_btn(
                    "discard",
                    "Discard",
                    Kind::Destructive,
                    false,
                    App::confirm_pending,
                ));
            ("Switch workspace?".into(), detail, actions)
        }
        Action::CloseWorkspace => {
            let n = state.dirty_workspace_count();
            let detail = if n == 1 {
                let name = state
                    .workspace
                    .as_ref()
                    .and_then(|ws| {
                        state.docs.iter().find(|d| {
                            d.dirty() && d.doc.path.as_deref().is_some_and(|p| ws.contains_path(p))
                        })
                    })
                    .map(|d| d.base_name())
                    .unwrap_or_else(|| "1 workspace document".into());
                format!("Unsaved changes in {name} will be discarded if you close this workspace.")
            } else {
                format!(
                    "Unsaved changes in {n} workspace documents will be discarded if you close this workspace."
                )
            };
            let actions = row()
                .w_full()
                .pt(4.)
                .center_y()
                .gap(t.space(2.))
                .child(row().grow(1.))
                .child(dialog_btn(
                    "cancel",
                    "Cancel",
                    Kind::Primary,
                    true,
                    App::escape,
                ))
                .child(dialog_btn(
                    "discard",
                    "Discard",
                    Kind::Destructive,
                    false,
                    App::confirm_pending,
                ));
            ("Close workspace?".into(), detail, actions)
        }
        Action::DeleteEntry(rel) => {
            let affected_dirty = state
                .workspace
                .as_ref()
                .map(|ws| {
                    let target = ws.abs_path(rel);
                    state
                        .docs
                        .iter()
                        .filter(|d| {
                            d.dirty()
                                && d.doc.path.as_deref().is_some_and(|p| {
                                    crate::workspace::path_affected_by_delete(p, &target)
                                })
                        })
                        .count()
                })
                .unwrap_or(0);
            let name = rel
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| rel.display().to_string());
            let detail = if affected_dirty == 1 {
                format!(
                    "{} will be permanently deleted from disk. 1 unsaved document will stay open as Untitled.",
                    rel.display()
                )
            } else if affected_dirty > 1 {
                format!(
                    "{} will be permanently deleted from disk. {affected_dirty} unsaved documents will stay open as Untitled.",
                    rel.display()
                )
            } else {
                format!(
                    "{} will be permanently deleted from disk. This cannot be undone.",
                    rel.display()
                )
            };
            let actions = row()
                .w_full()
                .pt(4.)
                .center_y()
                .gap(t.space(2.))
                .child(row().grow(1.))
                .child(dialog_btn(
                    "cancel",
                    "Cancel",
                    Kind::Primary,
                    true,
                    App::escape,
                ))
                .child(dialog_btn(
                    "discard",
                    "Delete",
                    Kind::Destructive,
                    false,
                    App::confirm_pending,
                ));
            (format!("Delete {name}?"), detail, actions)
        }
        Action::MoveEntry { source, dest_dir } => {
            let name = source
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| source.display().to_string());
            let dest_label = if dest_dir.as_os_str().is_empty() {
                "the workspace root".to_owned()
            } else {
                dest_dir.display().to_string()
            };
            let detail = format!(
                "Move {} and all of its contents into {dest_label}?",
                source.display()
            );
            let actions = row()
                .w_full()
                .pt(4.)
                .center_y()
                .gap(t.space(2.))
                .child(row().grow(1.))
                .child(dialog_btn(
                    "cancel",
                    "Cancel",
                    Kind::Primary,
                    true,
                    App::escape,
                ))
                .child(dialog_btn(
                    "confirm-move",
                    "Move",
                    Kind::Secondary,
                    false,
                    App::confirm_pending,
                ));
            (format!("Move {name}?"), detail, actions)
        }
        Action::Quit => {
            let n = state.dirty_count();
            let detail = if n <= 1 {
                let name = state
                    .docs
                    .iter()
                    .find(|d| d.dirty())
                    .map(|d| d.base_name())
                    .unwrap_or_else(|| "1 document".into());
                format!("Unsaved changes in {name} will be discarded if you quit.")
            } else {
                format!("Unsaved changes in {n} documents will be discarded if you quit.")
            };
            let actions = row()
                .w_full()
                .pt(4.)
                .center_y()
                .gap(t.space(2.))
                .child(row().grow(1.))
                .child(dialog_btn(
                    "cancel",
                    "Cancel",
                    Kind::Primary,
                    true,
                    App::escape,
                ))
                .child(dialog_btn(
                    "discard",
                    "Discard",
                    Kind::Destructive,
                    false,
                    App::confirm_pending,
                ));
            ("Quit Runic?".into(), detail, actions)
        }
    };

    let card_w = (window_w - 32.).clamp(280., 420.);
    let card = col()
        .key("confirm-dialog")
        .role("alertdialog")
        .label(title.clone())
        .on_key_preview(App::pending_key)
        .modal_tx(false, App::escape)
        .w(card_w)
        .padding(20.)
        .gap(t.space(2.5))
        .radius(t.radius + 5.)
        .child(
            text(title)
                .font(t.interface(Theme::PANEL))
                .color(t.ink)
                .wrap_anywhere(),
        )
        .child(
            text(detail)
                .font(t.label)
                .color(t.secondary)
                .wrap_anywhere(),
        )
        .child(actions);

    effects.backdrop(
        col()
            .key("confirm-backdrop")
            .absolute(0., 0.)
            .w_full()
            .h_full()
            .center()
            .fill(effects.scrim(dark))
            .child(effects.dialog(card, t)),
    )
}

fn tab_bar_view(state: &App, t: Theme, effects: Effects, tab_width: u16) -> El {
    let motion = effects.feedback();
    let tab_limit = f32::from(tab_width);
    let theme_key = (theme_hash(t), effects.animate);
    let titles = state.tab_titles_cow();
    let mut strip = row()
        .key("tab-strip")
        .role("tablist")
        .label("Open documents")
        .grow(1.)
        .min_w(0.)
        .scroll_x()
        .scroll_x_wheel(true)
        .scroll_edge_fade(6.)
        .scroll_margin(TAB_INSET)
        .px(TAB_INSET)
        .pt(HEADER_HEIGHT - TAB_HEIGHT)
        .gap(TAB_RADIUS);

    for (open, (_, title)) in state.docs.iter().zip(titles) {
        let id = open.id;
        let is_active = state.active == Some(id);
        let is_dirty = open.dirty();
        let tab_key = StackKey::new("tab-item-", id.0);
        let title_str = title.as_ref();
        let tab = memo(
            tab_key.as_str(),
            (
                is_active,
                is_dirty,
                open.external,
                title_str,
                tab_width,
                theme_key,
            ),
            || {
                let title = title_str.to_owned();
                let mut select = row()
                    .key(format!("tab-{}", id.0))
                    // Rune sizes children of the horizontal scroller by intrinsic width. Reserve the close target.
                    .w(tab_limit - TAB_CLOSE - 4.)
                    .min_w(0.)
                    .role("tab")
                    .focusable(true)
                    .label(title.clone())
                    .checked(is_active)
                    .preserve_focus_on_press(true)
                    .center_y()
                    .gap(t.space(1.25))
                    .pl(22.)
                    .pr(6.)
                    .h(TAB_HEIGHT - TAB_BASE)
                    .on_press(move |s: &mut App, tx: &mut Tx| s.activate_doc(id, tx));

                if is_dirty || open.external {
                    select = select.description_static(match (is_dirty, open.external) {
                        (true, true) => "Unsaved edits and external changes",
                        (true, false) => "Unsaved edits",
                        _ => "Changed on disk",
                    });
                }
                if open.external {
                    select =
                        select.child(text("!").font(t.interface(Theme::CAPTION)).color(t.code));
                }
                if is_dirty {
                    // The dot occupies the leading inset so edits never move adjacent tabs.
                    select = select.child(
                        row()
                            .w(DOT)
                            .h(DOT)
                            .radius(DOT / 2.)
                            .fill(t.accent)
                            .absolute(9., (TAB_HEIGHT - TAB_BASE - DOT) / 2.),
                    );
                }
                select = select.child(
                    text(title.clone())
                        .help_when_truncated(title.clone())
                        .font(t.label)
                        .color(if is_active { t.ink } else { t.secondary })
                        .single_line()
                        .truncate_fade()
                        .min_w(0.),
                );

                let close_btn = row()
                    .key(format!("tab-close-{}", id.0))
                    .role("button")
                    .focusable(true)
                    .label(format!("Close {title}"))
                    .preserve_focus_on_press(true)
                    .center()
                    .w(TAB_CLOSE)
                    .h(TAB_CLOSE)
                    .shrink_by(0.)
                    .mr(4.)
                    .radius(t.radius)
                    .hover_fill(t.hover())
                    .hover_motion(motion, motion)
                    .child(icon(&icons::CLOSE, ICON_SIZE).color(t.secondary))
                    .on_press(move |s: &mut App, tx: &mut Tx| s.request_close_tab(id, tx));

                let mut tab = row()
                    .center_y()
                    .h(TAB_HEIGHT)
                    .pb(TAB_BASE)
                    .shrink_by(0.)
                    .corners([TAB_RADIUS, TAB_RADIUS, 0., 0.])
                    .w(tab_limit)
                    .child(effects.tab(select))
                    .child(close_btn);

                if is_active {
                    // Paint outside the hit area so selection never changes tab widths.
                    tab = tab
                        .fill(t.paper)
                        .child(icon(&icons::TAB_LEFT, TAB_RADIUS).color(t.paper).pin(
                            Some(-TAB_RADIUS),
                            None,
                            None,
                            Some(0.),
                        ))
                        .child(icon(&icons::TAB_RIGHT, TAB_RADIUS).color(t.paper).pin(
                            None,
                            None,
                            Some(-TAB_RADIUS),
                            Some(0.),
                        ));
                } else {
                    tab = tab.hover_fill(t.hover()).hover_motion(motion, motion);
                }
                tab
            },
        );
        strip = strip.child(tab);
    }

    let add_btn = row()
        .key("tab-new")
        .mt(CONTROL_OFFSET)
        .role("button")
        .focusable(true)
        .label("New tab")
        .help("New tab")
        .preserve_focus_on_press(true)
        .shrink_by(0.)
        .px(10.)
        .py(6.)
        .mx(2.)
        .radius(t.radius)
        .fill(t.wash)
        .hover_fill(t.hover())
        .hover_motion(motion, motion)
        .child(icon(&icons::PLUS, 16.).color(t.secondary))
        .on_press(|s: &mut App, tx: &mut Tx| {
            if s.workspace.is_some() {
                s.start_create_file(tx)
            } else {
                s.new_tab(tx);
            }
        });

    // A single child of a Rune scroll row stretches to the viewport.
    // Absorb spare space after the tabs so each hit target hugs its title.
    row()
        .key("tab-bar")
        .grow(1.)
        .min_w(0.)
        .fill(t.wash)
        .center_y()
        .child(strip.child(row().grow(1.)))
        .child(add_btn)
}

fn empty_state_view(state: &App, t: Theme, motion: Anim) -> El {
    let action = |key: &'static str,
                  label: &'static str,
                  glyph: &'static rune::Icon,
                  shortcut: &str,
                  run: fn(&mut App, &mut Tx)| {
        row()
            .key(key)
            .role("button")
            .focusable(true)
            .label(label)
            .w_full()
            .h(38.)
            .px(12.)
            .center_y()
            .gap(t.space(2.5))
            .radius(t.radius)
            .hover_fill(t.hover())
            .hover_motion(motion, motion)
            .child(icon(glyph, 16.).color(t.accent))
            .child(text(label).font(t.label).color(t.ink).grow(1.))
            .child(
                text(format!("{}{shortcut}", crate::platform::PRIMARY_MOD_LABEL))
                    .font(t.interface(Theme::CAPTION))
                    .color(t.secondary),
            )
            .on_press(run)
    };
    let mut actions = col()
        .w(268.)
        .child(action(
            "empty-new",
            "New document",
            &icons::PLUS,
            "T",
            |s, tx| {
                s.new_tab(tx);
            },
        ))
        .child(action(
            "empty-open",
            "Open file…",
            &icons::NOTE,
            "O",
            |s, tx| s.pick(false, tx),
        ));
    if state.workspace.is_none() {
        actions = actions.child(action(
            "empty-workspace",
            "Open workspace…",
            &icons::FOLDER,
            "Shift+O",
            App::pick_workspace,
        ));
    }
    col()
        .key("empty-state")
        .grow(1.)
        .w_full()
        .h_full()
        .center()
        .gap(t.space(4.0))
        .child(
            text("Runic.md")
                .font(t.interface(Theme::TITLE))
                .color(t.ink),
        )
        .child(actions)
}

fn sidebar_view(state: &App, t: Theme, effects: Effects) -> El {
    let motion = effects.feedback();
    let tool_btn = |key: &'static str, name: &'static str, action: fn(&mut App, &mut Tx)| {
        row()
            .key(key)
            .role("button")
            .focusable(true)
            .label(name)
            .preserve_focus_on_press(true)
            .px(6.)
            .py(4.)
            .radius(t.radius)
            .fill(t.wash)
            .hover_fill(t.hover())
            .hover_motion(motion, motion)
            .child(
                text(name)
                    .font(t.interface(Theme::CAPTION))
                    .color(t.secondary),
            )
            .on_press(action)
    };

    let mut panel = col()
        .key("explorer")
        .w(SIDEBAR_WIDTH)
        .shrink_by(0.)
        .h_full()
        .fill(t.wash)
        .border_sides([0., t.border, 0., 0.], t.divider());

    let Some(ws) = &state.workspace else {
        return panel.child(
            col()
                .w_full()
                .px(12.)
                .py(16.)
                .gap(t.space(2.5))
                .child(
                    text("Open a folder to browse your Markdown files.")
                        .w_full()
                        .wrap()
                        .font(t.interface(Theme::CAPTION))
                        .color(t.secondary),
                )
                .child(
                    row()
                        .key("ws-open-empty")
                        .role("button")
                        .focusable(true)
                        .label("Open Workspace")
                        .preserve_focus_on_press(true)
                        .px(10.)
                        .py(6.)
                        .radius(t.radius)
                        .fill(t.selection)
                        .hover_fill(t.hover())
                        .hover_motion(motion, motion)
                        .child(text("Open Workspace").font(t.label).color(t.accent))
                        .on_press(App::pick_workspace),
                ),
        );
    };

    let small_button = |key: &'static str,
                        label: &'static str,
                        glyph: &'static rune::Icon,
                        action: fn(&mut App, &mut Tx)| {
        row()
            .key(key)
            .role("button")
            .focusable(true)
            .label(label)
            .help(label)
            .preserve_focus_on_press(true)
            .w(28.)
            .h(SIDEBAR_ROW)
            .center()
            .radius(t.radius)
            .hover_fill(t.hover())
            .hover_motion(motion, motion)
            .child(icon(glyph, 16.).color(t.secondary))
            .on_press(action)
    };
    for (key, label, glyph, hint, kind) in [
        (
            "ws-files",
            "Find file",
            &icons::NOTE,
            "P",
            crate::search::Kind::Files,
        ),
        (
            "ws-search",
            "Search text",
            &icons::SEARCH,
            "Shift+F",
            crate::search::Kind::Content,
        ),
    ] {
        panel = panel.child(
            row()
                .key(key)
                .role("button")
                .focusable(true)
                .label(label)
                .preserve_focus_on_press(true)
                .w_full()
                .px(14.)
                .h(SIDEBAR_ROW)
                .center_y()
                .gap(t.space(1.5))
                .hover_fill(t.ink.alpha(0.05))
                .hover_motion(motion, motion)
                .child(icon(glyph, 16.).color(t.secondary))
                .child(text(label).font(t.label).color(t.ink).grow(1.))
                .child(
                    text(format!("{}{hint}", crate::platform::PRIMARY_MOD_LABEL))
                        .font(t.interface(Theme::CAPTION))
                        .color(t.secondary),
                )
                .on_press(move |s: &mut App, tx: &mut Tx| s.navigate(kind, tx)),
        );
    }
    panel = panel.child(row().mx(14.).my(6.).h(1.).fill(t.divider()));

    let root_drop_active = state
        .explorer
        .drop_target
        .as_deref()
        .is_some_and(|p| p.as_os_str().is_empty());

    panel = panel.child(
        row()
            .key("ws-files-header")
            .w_full()
            .px(8.)
            .pl(14.)
            .center_y()
            .fill(if root_drop_active {
                t.selection
            } else {
                t.wash
            })
            .accepts_payload(|s: &App, p| s.can_drop_entry(p, std::path::Path::new("")))
            .on_payload_hover(|s: &mut App, hover, tx| {
                s.on_drag_hover(std::path::PathBuf::new(), hover, tx)
            })
            .on_payload_drop(|s: &mut App, payload, _, tx| {
                s.on_drag_drop(payload, std::path::PathBuf::new(), tx)
            })
            .child(
                text("Files")
                    .font(t.interface(Theme::BADGE))
                    .color(if root_drop_active {
                        t.accent
                    } else {
                        t.secondary
                    })
                    .grow(1.),
            )
            .child(small_button(
                "ws-new-file",
                "New file",
                &icons::ADD_FILE,
                App::start_create_file,
            ))
            .child(small_button(
                "ws-new-dir",
                "New folder",
                &icons::ADD_FOLDER,
                App::start_create_dir,
            )),
    );
    if let Some(InlineOp::Move { target, .. }) = &state.explorer.inline {
        let prompt = format!("Move {} to folder", target.display());
        let placeholder = "subfolder (empty = root)";
        panel = panel.child(
            col()
                .w_full()
                .px(8.)
                .py(6.)
                .gap(t.gap)
                .child(
                    text(prompt)
                        .font(t.interface(Theme::CAPTION))
                        .color(t.secondary)
                        .single_line()
                        .truncate_fade(),
                )
                .child(
                    text_input(&state.explorer.input, t.label)
                        .key("explorer-input")
                        .focus_ring(Theme::FOCUS_WIDTH, Theme::FOCUS_INSET, t.accent)
                        .focus_ring_always()
                        .label("Workspace entry name")
                        .placeholder(placeholder, t.secondary)
                        .single_line()
                        .w_full()
                        .px(8.)
                        .py(5.)
                        .fill(t.paper)
                        .radius(t.radius)
                        .color(t.ink)
                        .caret(t.caret, t.selection)
                        .on_edit(|s: &mut App| &mut s.explorer.input),
                )
                .child(
                    row()
                        .gap(t.gap)
                        .child(tool_btn("ws-inline-ok", "Confirm", App::commit_inline))
                        .child(tool_btn("ws-inline-cancel", "Cancel", App::cancel_inline)),
                ),
        );
    }

    // Workspace tree.
    let theme_key = (theme_hash(t), effects.animate);
    let active_rel = state
        .active_doc()
        .and_then(|d| d.doc.path.as_ref())
        .and_then(|p| ws.relative_path_cow(p));
    let selected_rel = state.explorer.selected.as_deref();

    let mut list = col()
        .key("explorer-scroll")
        .w_full()
        .grow(1.)
        .min_h(0.)
        .py(4.)
        .scroll(Default::default())
        .scroll_drag_auto_scroll(DragAutoScroll::new(36., 420.))
        .accepts_payload(|s: &App, p| s.can_drop_entry(p, std::path::Path::new("")))
        .on_payload_hover(|s: &mut App, hover, tx| {
            s.on_drag_hover(std::path::PathBuf::new(), hover, tx)
        })
        .on_payload_drop(|s: &mut App, payload, _, tx| {
            s.on_drag_drop(payload, std::path::PathBuf::new(), tx)
        });

    let drag_source = state.explorer.dragging.as_deref();
    let drop_target = state.explorer.drop_target.as_deref();
    let mut row_els = Vec::new();
    ws.visit_visible_rows(|entry, depth, expanded| {
        let is_active = !entry.is_dir && active_rel.as_deref() == Some(entry.rel.as_path());
        let is_selected = selected_rel == Some(entry.rel.as_path());
        let is_drag_source = drag_source == Some(entry.rel.as_path());
        let is_drop_target = entry.is_dir && drop_target == Some(entry.rel.as_path());
        // Keep a usable label and rename field even for very deep folders.
        let indent = 14. + depth.min(7) as f32 * 14.;
        let row_key = StackKey::new("tree-row-", row_els.len() as u64);
        let symbol = if !entry.is_dir {
            &icons::NOTE
        } else if expanded {
            &icons::DOWN
        } else {
            &icons::RIGHT
        };
        let fill = if is_drop_target || is_active {
            t.selection
        } else if is_selected {
            t.ink.alpha(0.08)
        } else {
            t.wash
        };
        let fg = if entry.unreadable {
            t.code
        } else if is_drop_target || is_active {
            t.accent
        } else {
            t.ink
        };
        if matches!(&state.explorer.inline, Some(InlineOp::Rename { target, .. }) if *target == entry.rel)
        {
            row_els.push(
                row()
                    .key(row_key.as_str())
                    .w_full()
                    .h(SIDEBAR_ROW)
                    .pl(indent)
                    .pr(8.)
                    .center_y()
                    .gap(t.space(1.5))
                    .fill(fill)
                    .child(icon(symbol, 16.).color(fg))
                    .child(
                        text_input(&state.explorer.input, t.label)
                            .key("explorer-input")
                            .label(format!("Rename {}", entry.name))
                            .single_line()
                            .grow(1.)
                            .min_w(0.)
                            .focus_ring(Theme::FOCUS_WIDTH, Theme::FOCUS_INSET, t.accent)
                            .color(fg)
                            .caret(t.caret, t.selection)
                            .on_focus_change(|s: &mut App, focused, _tx| {
                                if !focused {
                                    s.dismiss_inline_rename();
                                }
                            })
                            .on_edit(|s: &mut App| &mut s.explorer.input),
                    ),
            );
            return;
        }
        let item_el = memo(
            row_key.as_str(),
            (
                &entry.rel,
                &entry.name,
                depth,
                entry.is_dir,
                expanded,
                entry.unreadable,
                is_active,
                is_selected,
                is_drag_source,
                is_drop_target,
                theme_key,
            ),
            || {
                let display = if entry.unreadable {
                    format!("{} (unreadable)", entry.name)
                } else {
                    entry.name.clone()
                };
                let hover = if is_drop_target || is_active {
                    t.selection
                } else if is_selected {
                    t.ink.alpha(0.11)
                } else {
                    t.ink.alpha(0.05)
                };
                let rel = entry.rel.clone();
                let target = rel.clone();
                let label_target = rel.clone();
                let press_rel = rel.clone();
                let drop_dest = if entry.is_dir {
                    rel.clone()
                } else {
                    rel.parent()
                        .map(std::path::Path::to_path_buf)
                        .unwrap_or_default()
                };
                let hover_dest = drop_dest.clone();
                let preview_name = entry.name.clone();
                let preview_icon = if entry.is_dir {
                    &icons::FOLDER
                } else {
                    &icons::NOTE
                };
                let attach_drag = |el: El| {
                    let src_rel = rel.clone();
                    let p_name = preview_name.clone();
                    el.drag_threshold(6.)
                        .draggable(move |s: &App| s.drag_payload_for(&src_rel))
                        .drag_preview(move |_: &App| {
                            row()
                                .px(10.)
                                .py(5.)
                                .center_y()
                                .gap(t.space(1.5))
                                .radius(t.radius)
                                .fill(t.paper)
                                .border_sides([t.border; 4], Effects::surface_border(t))
                                .shadow(2., 10., t.menu_shadow())
                                .child(icon(preview_icon, 14.).color(t.accent))
                                .child(text(p_name.clone()).font(t.label).color(t.ink).single_line())
                        })
                        .drag_preview_opacity(0.92)
                        .on_payload_drag_start(App::on_drag_start)
                        .on_payload_drag_end(App::on_drag_end)
                };

                let mut item = row()
                    .role("treeitem")
                    .label(display.clone())
                    .a11y_selected(is_selected);
                if entry.is_dir {
                    item = item.expanded(expanded);
                } else if is_active {
                    item = item.description_static("Open in active tab");
                }
                if is_drop_target {
                    item = item.border_sides([0., 0., 0., 2.], t.accent);
                }
                if is_drag_source {
                    item = item.opacity(0.45);
                }
                let label_row = attach_drag(
                    row()
                        .min_w(0.)
                        .grow(1.)
                        .preserve_focus_on_press(true)
                        .on_press(move |s: &mut App, tx: &mut Tx| {
                            if is_selected {
                                s.start_rename_selected(tx)
                            } else {
                                s.activate_row(label_target.clone(), tx)
                            }
                        })
                        .child(
                            text(display)
                                .help_when_truncated(entry.rel.display().to_string())
                                .font(t.label)
                                .color(fg)
                                .single_line()
                                .truncate_fade()
                                .min_w(0.)
                                .grow(1.),
                        ),
                );
                attach_drag(
                    item.preserve_focus_on_press(true)
                        .w_full()
                        .pl(indent)
                        .center_y()
                        .gap(t.space(1.5))
                        .child(icon(symbol, 16.).color(fg))
                        .pr(8.)
                        .h(SIDEBAR_ROW)
                        .fill(fill)
                        .hover_fill(hover)
                        .hover_motion(motion, motion)
                        .child(label_row)
                        .accepts_payload(|_: &App, p| p.is::<DragEntry>())
                        .on_payload_hover(move |s: &mut App, hover, tx| {
                            s.on_drag_hover(hover_dest.clone(), hover, tx)
                        })
                        .on_payload_drop(move |s: &mut App, payload, _, tx| {
                            s.on_drag_drop(payload, drop_dest.clone(), tx)
                        })
                        .on_secondary_press(move |s: &mut App, point, tx| {
                            Menu::Entry(target.clone(), point.x, point.y).open(s, tx);
                        })
                        .on_press(move |s: &mut App, tx: &mut Tx| {
                            s.activate_row(press_rel.clone(), tx)
                        }),
                )
            },
        );
        row_els.push(item_el);
    });

    if row_els.is_empty() {
        list = list.child(
            col()
                .w_full()
                .px(8.)
                .py(12.)
                .gap(t.gap)
                .child(text("No Markdown files").font(t.label).color(t.secondary))
                .child(
                    text("Create a file or folder above.")
                        .font(t.interface(Theme::CAPTION))
                        .color(t.secondary),
                ),
        );
    } else {
        list = list.children(row_els);
    }

    let mut tree = col()
        .key("explorer-tree")
        .role("tree")
        .label("Workspace files")
        .focusable(true)
        .focus_ring(Theme::FOCUS_WIDTH, -Theme::FOCUS_WIDTH, t.accent)
        .w_full()
        .grow(1.)
        .min_h(0.)
        .child(list);
    if root_drop_active {
        tree = tree.border_sides([1.5; 4], t.accent.alpha(0.65));
    }

    panel.child(tree)
}

fn navigation_view(
    p: &crate::navigator::Panel,
    t: Theme,
    motion: Anim,
    (width, height): (f32, f32),
) -> El {
    use crate::search::Kind;
    let files = p.kind == Kind::Files;
    let title = if files {
        "Find file"
    } else {
        "Search workspace"
    };
    let toggle = |key: &str, label: &str, on: bool, action: fn(&mut App, &mut Tx)| {
        let control = row().key(key.to_owned()).role("button").focusable(true);
        let control = if key == "workspace-case" {
            control.label(label.to_owned()).checked(on)
        } else {
            control
                .label("Close workspace navigation")
                .description_static("Escape")
        };
        control
            .px(9.)
            .py(7.)
            .radius(t.radius)
            .fill(if on { t.selection } else { t.paper })
            .hover_fill(t.hover())
            .hover_motion(motion, motion)
            .preserve_focus_on_press(true)
            .on_press(action)
            .child(text(label.to_owned()).font(t.label).color(if on {
                t.accent
            } else {
                t.secondary
            }))
    };
    let mut bar = row()
        .w_full()
        .gap(t.gap * 2.)
        .center_y()
        .child(text(title).font(t.interface(Theme::PANEL)).color(t.ink))
        .child(
            text_input(&p.input, t.interface(Theme::QUERY))
                .key("workspace-query")
                .focus_ring(Theme::FOCUS_WIDTH, Theme::FOCUS_INSET, t.accent)
                .focus_ring_always()
                .max_len(257)
                .label(title)
                .placeholder(
                    if files {
                        "Name or path"
                    } else {
                        "Literal text"
                    },
                    t.secondary,
                )
                .single_line()
                .min_w(0.)
                .grow(1.)
                .px(12.)
                .py(9.)
                .radius(t.radius)
                .fill(t.wash)
                .color(t.ink)
                .caret(t.caret, t.selection)
                .on_edit_opt(|s: &mut App| s.nav.panel.as_mut().map(|p| &mut p.input))
                .on_input_change(App::query_changed),
        );
    if !files {
        bar = bar.child(toggle(
            "workspace-case",
            "Match case",
            p.sensitive,
            App::navigation_case,
        ))
    }
    bar = bar.child(toggle(
        "workspace-close",
        "Esc",
        false,
        App::dismiss_navigation,
    ));
    let hits = &p.results.hits;
    let mut status = p.status.clone().unwrap_or_else(|| {
        if hits.is_empty() {
            "No results".into()
        } else {
            format!(
                "{} of {}{}",
                p.selected + 1,
                hits.len(),
                if files { " files" } else { " matches" }
            )
        }
    });
    if p.results.limited {
        status.push_str(" · limit 200")
    }
    if p.results.scan_limit {
        status.push_str(" · scan limit reached")
    }
    if p.results.skipped > 0 {
        status.push_str(&format!(
            " · {} skipped (access, encoding or size)",
            p.results.skipped
        ))
    }
    let compact = width < 700. && height >= 480.;
    let list_height = if compact {
        (height - 120.) * 0.48
    } else {
        height - 120.
    };
    let item_height = if files { 38. } else { 58. };
    let n = (list_height / item_height).floor().max(1.) as usize;
    let start = p
        .selected
        .saturating_sub(n / 2)
        .min(hits.len().saturating_sub(n));
    let mut list = col()
        .key("workspace-results")
        .role("listbox")
        .label("Results")
        .min_w(0.)
        .min_h(0.);
    list = if compact {
        list.w_full().h(list_height)
    } else {
        list.w((width * 0.44).min(460.)).h_full()
    };
    let mark = |r: &std::ops::Range<usize>| {
        rune::Span::new(r.start, r.end)
            .color(t.accent)
            .weight(750.)
            .bg(t.selection, 0.)
    };
    for (i, hit) in hits.iter().enumerate().skip(start).take(n) {
        let selected = i == p.selected;
        let mut name = row().w_full().center_y().gap(t.space(1.25)).child(
            text(hit.path.display().to_string())
                .font(t.interface(Theme::RESULT))
                .color(t.ink)
                .spans(hit.marks.iter().map(mark).collect::<Vec<_>>())
                .grow(1.)
                .min_w(0.)
                .single_line()
                .truncate_fade(),
        );
        if !files {
            name = name.child(
                text(format!("L{}", hit.line))
                    .font(t.interface(Theme::CAPTION))
                    .color(t.secondary),
            )
        }
        let mut item = col()
            .key(format!("result-{i}"))
            .role("option")
            .checked(selected)
            .label(if files {
                hit.path.display().to_string()
            } else {
                format!("{} · line {}", hit.path.display(), hit.line)
            })
            .w_full()
            .h(item_height)
            .gap(t.space(0.75))
            .px(10.)
            .py(8.)
            .radius(t.radius)
            .fill(if selected { t.selection } else { t.paper })
            .hover_fill(t.hover())
            .hover_motion(motion, motion)
            .preserve_focus_on_press(true)
            .on_press(move |s: &mut App, tx: &mut Tx| s.open_result(i, tx))
            .child(name);
        if !files {
            item = item.child(
                text(hit.snippet.clone())
                    .font(t.label)
                    .color(t.secondary)
                    .spans(hit.highlight.iter().map(mark).collect::<Vec<_>>())
                    .w_full()
                    .single_line()
                    .truncate_fade(),
            )
        }
        list = list.child(item);
    }
    let mut preview = col()
        .key("workspace-preview")
        .min_w(0.)
        .min_h(0.)
        .grow(1.)
        .px(16.)
        .py(12.)
        .fill(t.wash)
        .radius(t.radius)
        .gap(t.space(2.5));
    if let Some(hit) = hits.get(p.selected) {
        preview = preview
            .child(
                text(hit.path.display().to_string())
                    .w_full()
                    .single_line()
                    .truncate_fade()
                    .font(t.label)
                    .color(t.accent),
            )
            .child(
                col()
                    .key(format!("preview-{}", p.selected))
                    .w_full()
                    .grow(1.)
                    .min_h(0.)
                    .scroll(Default::default())
                    .child(
                        text(if hit.preview.is_empty() {
                            "Empty file".to_string()
                        } else {
                            hit.preview.clone()
                        })
                        .font(t.interface(Theme::PREVIEW))
                        .color(t.ink)
                        .w_full()
                        .spans(hit.preview_mark.iter().map(mark).collect::<Vec<_>>()),
                    ),
            );
    }
    let panes = if compact { col() } else { row() };
    col()
        .key("navigator")
        .px(18.)
        .py(14.)
        .gap(t.space(2.5))
        .child(bar)
        .child(
            row()
                .w_full()
                .center_y()
                .child(
                    text(status)
                        .grow(1.)
                        .min_w(0.)
                        .font(t.interface(Theme::CAPTION))
                        .color(t.secondary),
                )
                .child(
                    text(if width >= 700. {
                        "↑ ↓  Navigate     Enter  Open     Esc  Close"
                    } else {
                        "↑ ↓   Enter"
                    })
                    .font(t.interface(Theme::CAPTION))
                    .color(t.secondary),
                ),
        )
        .child(row().w_full().h(1.).fill(t.divider()))
        .child(
            panes
                .w_full()
                .min_h(0.)
                .grow(1.)
                .gap(t.space(3.5))
                .child(list)
                .child(preview),
        )
}

pub(super) enum Menu {
    File,
    Workspace,
    Entry(std::path::PathBuf, f32, f32),
}

impl Menu {
    fn open(self, state: &mut App, tx: &mut Tx) {
        state.clear_inline();
        tx.animated();
        tx.focus_when_shown(
            match self {
                Self::File => "open",
                Self::Workspace => "ws-open",
                Self::Entry(..) => "ws-rename",
            },
            true,
        );
        state.menu = Some(self);
    }

    fn dismiss(state: &mut App, tx: &mut Tx) {
        tx.animated();
        state.menu = None;
    }

    fn render(&self, state: &App, t: Theme, effects: Effects) -> El {
        let motion = effects.feedback();
        use rune::{Align, Side};
        let menu = col()
            .key("actions")
            .role("menu")
            .focus_group()
            .focus_group_wrap(true)
            .modal_tx(true, Self::dismiss)
            .w(248.)
            .px(5.)
            .py(5.)
            .radius(t.radius + 2.)
            .border_sides([t.border; 4], t.divider());
        let menu = effects.menu(menu, t);
        let item =
            |key: &'static str, label: &'static str, hint: &str, action: fn(&mut App, &mut Tx)| {
                row()
                    .key(key)
                    .role("menuitem")
                    .focus_fill(t.hover())
                    .label(label)
                    .focusable(true)
                    .w_full()
                    .center_y()
                    .px(9.)
                    .h(30.)
                    .radius((t.radius - 2.).max(0.))
                    .hover_fill(t.hover())
                    .hover_motion(motion, motion)
                    .child(text(label).font(t.label).color(t.ink).grow(1.))
                    .child(
                        text(hint.to_owned())
                            .font(t.interface(Theme::CAPTION))
                            .color(t.secondary),
                    )
                    .on_press(move |s: &mut App, tx: &mut Tx| {
                        tx.instant();
                        if let Some(Self::Entry(path, ..)) = s.menu.take() {
                            if s.workspace
                                .as_ref()
                                .and_then(|ws| ws.find_entry(&path))
                                .is_none()
                            {
                                return;
                            }
                            s.explorer.selected = Some(path);
                        }
                        action(s, tx);
                    })
            };
        let divider = || row().w_full().h(1.).my(4.).fill(t.divider());
        let m = crate::platform::PRIMARY_MOD_LABEL;
        let entries = |menu: El, path: &std::path::Path| {
            let target = path.display().to_string();
            menu.child(
                text(target.clone())
                    .key("entry-target")
                    .px(9.)
                    .py(5.)
                    .font(t.interface(Theme::CAPTION))
                    .color(t.secondary)
                    .single_line()
                    .truncate_fade()
                    .help_when_truncated(target),
            )
            .child(item(
                "ws-rename",
                "Rename…",
                "F2",
                App::start_rename_selected,
            ))
            .child(item("ws-move", "Move…", "", App::start_move_selected))
            .child(item(
                "ws-delete",
                "Delete…",
                "Delete",
                App::request_delete_selected,
            ))
        };
        match self {
            Self::File => {
                let menu = menu
                    .anchored("file-menu", Side::Bottom, Align::Start, 5.)
                    .child(item(
                        "settings-menu",
                        "Settings…",
                        &format!("{m},"),
                        App::open_settings,
                    ))
                    .child(item("open", "Open file…", &format!("{m}O"), |s, tx| {
                        s.pick(false, tx)
                    }))
                    .child(item(
                        "open-folder",
                        "Open workspace…",
                        &format!("{m}Shift+O"),
                        App::pick_workspace,
                    ));
                if state.active.is_none() {
                    return menu;
                }
                menu.child(divider())
                    .child(item("save", "Save", &format!("{m}S"), App::save))
                    .child(item(
                        "save-as",
                        "Save as…",
                        &format!("{m}Shift+S"),
                        |s, tx| s.pick(true, tx),
                    ))
            }
            Self::Workspace => {
                let menu = menu
                    .anchored("workspace-menu", Side::Bottom, Align::Start, 3.)
                    .child(item(
                        "ws-open",
                        "Switch workspace…",
                        &format!("{m}Shift+O"),
                        App::pick_workspace,
                    ))
                    .child(item(
                        "ws-close",
                        "Close workspace",
                        &format!("{m}Shift+W"),
                        |s, tx| s.request(Action::CloseWorkspace, tx),
                    ))
                    .child(item("ws-refresh", "Refresh", "F5", App::refresh_files));
                if let Some(path) = &state.explorer.selected {
                    entries(menu.child(divider()), path)
                } else {
                    menu
                }
            }
            Self::Entry(path, x, y) => entries(
                menu.anchored_rect([*x, *y, 0., 0.], Side::Bottom, Align::Start, 0.),
                path,
            ),
        }
    }
}

// Include Close in the reveal target. The scroll margin accommodates both curves.
pub(super) fn reveal_tab(id: super::DocId, tx: &mut Tx) {
    // instant_changes() keeps color springs. Commit the tab and tree fills with the page.
    tx.instant();
    tx.scroll_into_view_in("tab-strip", format!("tab-item-{}", id.0));
}
