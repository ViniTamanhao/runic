//! Secondary native window. All edits go through the same typed configuration store as shortcuts.
use super::{
    App, ModePreference, ThemePreference,
    config::{ConfigLayer, EffectiveConfig},
};
use rune::{Cx, El, Key, SharedWindowSpec, Tx, col, row, text};
use runic_edit::Theme;

#[derive(Default)]
pub(super) struct Settings {
    open: bool,
    global_preview: Option<[Theme; 2]>,
    category: usize,
    local: bool,
    error: Option<String>,
}

impl App {
    pub(super) fn refresh_settings_preview(&mut self) {
        if self.workspace.is_none() {
            self.settings.local = false;
        }
        self.settings.global_preview = (self.settings.open && self.workspace.is_some())
            .then(|| self.config.scoped_themes(false).0);
    }

    pub(super) fn clear_settings_error(&mut self) {
        self.settings.error = None;
    }

    pub(super) fn open_settings(&mut self, tx: &mut Tx) {
        if self.settings.open {
            tx.focus_window("settings");
            return;
        }
        self.settings.open = true;
        self.refresh_settings_preview();
        self.settings.error = None;
        tx.open_shared_window(
            SharedWindowSpec::new("settings", "Runic Settings", (760., 560.), view)
                .min_size((660., 390.))
                .on_key(|_, event, tx| {
                    if matches!(event.key, Key::Escape | Key::Command('w')) {
                        tx.close_window();
                        true
                    } else {
                        false
                    }
                })
                .on_close(|s, _| {
                    s.settings.open = false;
                    s.settings.global_preview = None;
                    s.settings.error = None;
                }),
        );
    }

    fn change_setting(&mut self, local: bool, change: impl FnOnce(&mut ConfigLayer)) {
        if local && self.workspace.is_none() {
            return;
        }
        let before = self.config.effective();
        self.settings.error = self.config.update_preference(local, change).err();
        if self.settings.error.is_some() {
            return;
        }
        let after = self.config.effective();
        self.apply_effective_config(before.sidebar_visible != after.sidebar_visible);
        if before.restore != after.restore {
            self.start_session(false);
        }
    }
}

fn button(
    t: Theme,
    key: &str,
    title: &str,
    label: &str,
    selected: bool,
    action: impl Fn(&mut App) + 'static,
) -> El {
    row()
        .key(key.to_owned())
        .role("button")
        .focusable(true)
        .label(label.to_owned())
        .h(32.)
        .min_w(0.)
        .px(10.)
        .center_y()
        .radius(t.radius)
        .fill(if selected {
            t.selection
        } else {
            t.paper.alpha(0.)
        })
        .hover_fill(t.hover())
        .child(
            text(title.to_owned())
                .min_w(0.)
                .truncate_fade()
                .help_when_truncated(title.to_owned())
                .font(t.label)
                .color(if selected { t.accent } else { t.ink })
                .single_line(),
        )
        .on_press(move |s: &mut App| action(s))
}

const CATEGORIES: [&str; 4] = ["General", "Appearance", "Editor", "Workspace"];

pub(super) fn view(s: &App, cx: &mut Cx<App>) -> El {
    let t = s.themes[s.dark.unwrap_or_else(|| cx.system_dark()) as usize];
    cx.press_on_return();
    cx.focus_ring(Theme::FOCUS_WIDTH, Theme::FOCUS_INSET, t.accent);
    let category = s.settings.category;
    let local = s.settings.local && s.workspace.is_some();
    let global = s.config.global.layer();
    let workspace = s.config.workspace.layer();
    let layer = if local { workspace } else { global }
        .cloned()
        .unwrap_or_default();
    let effective = EffectiveConfig::resolve(global, if local { workspace } else { None });
    let preview = if local {
        t
    } else {
        s.settings
            .global_preview
            .map(|pair| {
                pair[effective
                    .theme
                    .to_dark_override()
                    .unwrap_or_else(|| cx.system_dark()) as usize]
            })
            .unwrap_or(t)
    };
    let mut side = col()
        .w(166.)
        .h_full()
        .fill(t.wash)
        .px(12.)
        .py(22.)
        .gap(t.gap);
    for (i, name) in CATEGORIES.iter().enumerate() {
        side = side.child(
            button(t, name, name, name, category == i, move |s| {
                s.settings.category = i
            })
            .checked(category == i)
            .w_full(),
        );
    }
    let mut top = row()
        .w_full()
        .center_y()
        .gap(t.gap)
        .child(
            text(CATEGORIES[category])
                .font(t.interface(Theme::TITLE))
                .color(t.ink)
                .grow(1.),
        )
        .child(
            button(
                t,
                "scope-global",
                "Global",
                "Global preferences",
                !local,
                |s| s.settings.local = false,
            )
            .checked(!local),
        );
    if let Some(ws) = &s.workspace {
        top = top.child(
            button(
                t,
                "scope-workspace",
                "Workspace",
                "Workspace overrides",
                local,
                |s| s.settings.local = true,
            )
            .checked(local)
            .help(ws.name().to_owned()),
        );
    }
    let note = if local {
        format!(
            "{} · Unset values follow global preferences.",
            s.workspace.as_ref().unwrap().name()
        )
    } else if s.workspace.is_some() {
        "Workspace overrides take priority over these values.".into()
    } else {
        "Applies to all workspaces and standalone documents.".into()
    };
    let mut content = col()
        .grow(1.)
        .min_w(0.)
        .h_full()
        .px(24.)
        .py(20.)
        .gap(t.space(2.))
        .child(top)
        .child(
            text(note)
                .font(t.interface(Theme::CAPTION))
                .color(t.secondary)
                .single_line()
                .truncate_fade(),
        )
        .child(row().w_full().h(1.).fill(t.divider()));
    let list = col()
        .w_full()
        .min_h(0.)
        .grow(1.)
        .scroll(Default::default())
        .key(format!("prefs-{category}"));
    let mut rows = Vec::new();
    let mut resets: Vec<fn(&mut ConfigLayer)> = vec![];
    let mut add = |name: &'static str,
                   set: bool,
                   inherited: bool,
                   overridden: bool,
                   control: El,
                   reset: fn(&mut ConfigLayer)| {
        resets.push(reset);
        let origin = match (set, local, inherited) {
            (_, false, _) if overridden => "Overridden in workspace",
            (true, true, _) => "Workspace override",
            (true, false, _) => "Global",
            (false, true, true) => "Inherited from global",
            _ => "Default",
        };
        let mut line = row()
            .h(56.)
            .w_full()
            .center_y()
            .gap(t.gap)
            .child(
                col()
                    .grow(1.)
                    .min_w(0.)
                    .child(
                        text(name)
                            .font(t.interface(Theme::SECTION))
                            .color(t.ink)
                            .single_line()
                            .truncate_fade()
                            .help_when_truncated(name),
                    )
                    .child(
                        text(origin)
                            .single_line()
                            .truncate_fade()
                            .help_when_truncated(origin)
                            .font(t.interface(Theme::CAPTION))
                            .color(t.secondary),
                    ),
            )
            .child(control);
        line = line.child(if set {
            button(
                t,
                &format!("reset-{name}"),
                "Reset",
                &format!("Reset {name}"),
                false,
                move |s| s.change_setting(local, reset),
            )
            .w(66.)
        } else {
            row().w(66.)
        });
        rows.push(line);
    };
    macro_rules! preference {
        ($name:literal,$field:ident,$value:expr,$next:expr) => {
            add(
                $name,
                layer.$field.is_some(),
                global.is_some_and(|g| g.$field.is_some()),
                workspace.is_some_and(|w| w.$field.is_some()),
                button(
                    t,
                    stringify!($field),
                    $value,
                    &format!("{} · {}", $name, $value),
                    false,
                    move |s| s.change_setting(local, |l| l.$field = Some($next)),
                )
                .w(122.)
                .fill(t.wash),
                |l| l.$field = None,
            )
        };
    }
    macro_rules! toggle {
        ($name:literal,$field:ident,$current:expr) => {{
            let on = $current;
            add(
                $name,
                layer.$field.is_some(),
                global.is_some_and(|g| g.$field.is_some()),
                workspace.is_some_and(|w| w.$field.is_some()),
                button(
                    t,
                    stringify!($field),
                    if on { "On" } else { "Off" },
                    $name,
                    false,
                    move |s| s.change_setting(local, |l| l.$field = Some(!on)),
                )
                .role("switch")
                .checked(on)
                .w(122.)
                .fill(t.wash),
                |l| l.$field = None,
            );
        }};
    }
    macro_rules! step {
        ($name:literal,$field:ident,$fallback:expr,$lo:expr,$hi:literal,$step:literal) => {{
            let min = $lo;
            let value = effective.$field.unwrap_or($fallback as u16).max(min);
            let adjust = |more: bool| {
                button(
                    t,
                    &format!("{}-{more}", stringify!($field)),
                    if more { "+" } else { "−" },
                    &format!(
                        "{} {} · {value} pt",
                        if more { "Increase" } else { "Decrease" },
                        $name
                    ),
                    false,
                    move |s| {
                        s.change_setting(local, |l| {
                            l.$field = Some(if more {
                                (value + $step).min($hi)
                            } else {
                                value.saturating_sub($step).max(min)
                            })
                        })
                    },
                )
                .disabled(if more { value >= $hi } else { value <= min })
            };
            add(
                $name,
                layer.$field.is_some(),
                global.is_some_and(|g| g.$field.is_some()),
                workspace.is_some_and(|w| w.$field.is_some()),
                row()
                    .w(122.)
                    .center_y()
                    .fill(t.wash)
                    .radius(t.radius)
                    .child(adjust(false))
                    .child(
                        text(format!("{value} pt"))
                            .font(t.label)
                            .grow(1.)
                            .color(t.ink),
                    )
                    .child(adjust(true)),
                |l| l.$field = None,
            );
        }};
    }
    match category {
        0 => {
            if !local {
                toggle!(
                    "Reopen last workspace",
                    reopen_workspace,
                    effective.reopen_workspace.unwrap_or(effective.restore)
                );
            }
            toggle!("Restore tabs and positions", restore, effective.restore);
        }
        1 => {
            use ThemePreference::*;
            let (label, next) = match effective.theme {
                System => ("System", Light),
                Light => ("Light", Dark),
                Dark => ("Dark", System),
            };
            preference!("Appearance", theme, label, next);
            toggle!(
                "Custom theme files",
                custom_themes,
                effective.custom_themes.unwrap_or(true)
            );
            toggle!("Visual effects", effects, effective.effects);
            toggle!("Motion", motion, effective.motion);
            toggle!(
                "Transparency",
                transparency,
                effective.transparency.unwrap_or(true)
            );
            toggle!("Backdrop blur", blur, effective.blur.unwrap_or(true));
        }
        2 => {
            use ModePreference::*;
            let (label, next) = match effective.mode {
                LivePreview => ("Live Preview", Markdown),
                Markdown => ("Markdown", LivePreview),
            };
            preference!("Writing mode", mode, label, next);
            let mono = effective
                .monospace
                .unwrap_or(preview.body.family == preview.mono);
            preference!(
                "Typeface",
                monospace,
                if mono {
                    "Monospace"
                } else if preview.body.family == rune::Family::Sans {
                    "Sans"
                } else {
                    "Theme font"
                },
                !mono
            );
            step!("Writing size", writing_size, preview.body.size, 12, 32, 1);
            step!(
                "Code size",
                mono_size,
                preview.mono_size.unwrap_or(preview.body.size),
                10,
                32,
                1
            );
            step!(
                "Line height",
                writing_height,
                preview.body.line_height,
                preview
                    .body
                    .size
                    .max(preview.mono_size.unwrap_or_default())
                    .max(16.) as u16,
                64,
                1
            );
            step!("Writing width", width, preview.width, 320, 1600, 20);
            step!("Side gutters", gutter, preview.gutter, 8, 48, 2);
        }
        _ => {
            toggle!(
                "Show file explorer",
                sidebar_visible,
                effective.sidebar_visible
            );
        }
    }
    content = content.child(list.children(rows));
    if let Some(error) = &s.settings.error {
        content = content.child(
            text(error.clone())
                .key("settings-error")
                .font(t.label)
                .color(t.code)
                .wrap_anywhere(),
        );
    }
    let mut footer = row().center_y().w_full();
    if matches!(category, 1 | 2) {
        footer = footer.child(
            text("The morning light")
                .font(preview.body)
                .color(preview.ink)
                .fill(preview.paper)
                .single_line()
                .truncate_fade()
                .min_w(0.)
                .grow(1.),
        );
    }
    content = content.child(footer.child(button(
        t,
        "reset-category",
        "Reset category",
        "Reset category",
        false,
        move |s| {
            s.change_setting(local, |l| {
                for reset in &resets {
                    reset(l)
                }
            })
        },
    )));
    row()
        .w_full()
        .h_full()
        .fill(t.paper)
        .child(side)
        .child(content)
}
