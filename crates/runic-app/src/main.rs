use rune::{AppSpec, Curve, Cx, El, ScrollSpec, TextEdit, col, row, text};
use runic_edit::{Mode, Theme, editor_with};

const SAMPLE: &str = r#"# The train to São Paulo

At `06:40` the windows turned gold. Someone across the aisle was drawing the hills, one line for each ridge.

> Every bend gave us a different morning.

## Notes from the carriage
- [x] The first cup of **café** at the station.
- [ ] A *blue* bicycle leaning against a yellow wall.
- [ ] The quiet just before the doors opened.

---

1. Sketch the [route](map.md) from memory.
2. Add the last stop to the log.

```toml
arrival = "09:15"
platform = 4
```"#;

struct App {
    edit: TextEdit,
    mode: Mode,
}

fn view(state: &App, cx: &mut Cx<App>) -> El {
    let t = Theme::new(cx.system_dark());
    let motion = Curve::linear(if cx.is_reduced_motion() {
        0.
    } else {
        Theme::HOVER_SECONDS
    });
    let choice = |key: &'static str, name: &'static str, mode| {
        let active = state.mode == mode;
        row()
            .key(key)
            .role("button")
            .label(name)
            .checked(active)
            .preserve_focus_on_press(true)
            .px(12.)
            .py(6.)
            .radius(Theme::RADIUS)
            .fill(if active {
                t.accent.alpha(0.12)
            } else {
                t.paper
            })
            .hover_fill(t.accent.alpha(0.18))
            .hover_motion(motion, motion)
            .child(
                text(name)
                    .font(Theme::LABEL)
                    .color(if active { t.accent } else { t.secondary }),
            )
            .on_press(move |s: &mut App| s.mode = mode)
    };
    col()
        .w_full()
        .h_full()
        .fill(t.paper)
        .child(
            row()
                .w_full()
                .px(22.)
                .py(12.)
                .center_y()
                .gap(6.)
                .child(text("Runic.md").font(Theme::LABEL).color(t.accent))
                .child(
                    text(" /  Unsaved")
                        .font(Theme::LABEL)
                        .color(t.secondary)
                        .grow(1.),
                )
                .child(choice("hybrid", "Hybrid", Mode::Hybrid))
                .child(choice("source", "Source", Mode::Source)),
        )
        .child(
            col()
                .key("page")
                .w_full()
                .grow(1.)
                .min_h(0.)
                .items_center()
                .scroll(ScrollSpec::default())
                .child(
                    editor_with(&state.edit, |s: &mut App| &mut s.edit, state.mode, t)
                        .key("editor")
                        .label("Markdown source")
                        .w_full()
                        .max_w(Theme::WIDTH)
                        .grow(1.)
                        .padding(Theme::GUTTER),
                ),
        )
}

fn main() {
    rune::run(AppSpec::new(
        "Runic.md",
        (860., 720.),
        || App {
            edit: TextEdit::new(SAMPLE),
            mode: Mode::Hybrid,
        },
        view,
    ));
}

#[cfg(test)]
mod tests;
