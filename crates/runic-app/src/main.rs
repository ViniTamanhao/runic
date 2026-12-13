use rune::{AppSpec, Cx, El, ScrollSpec, TextEdit, TextStyle, col, row, text, tok};
use runic_edit::editor;

const SAMPLE: &str = "The train to **São Paulo**\n\nAt 06:40 the windows turned gold. Someone across the aisle was drawing the hills, one line for each ridge.\n\nI wrote down three things to remember.\n\n01   The first cup of **café** at the station.\n02   A blue bicycle leaning against a yellow wall.\n03   The quiet just before the doors opened.";

fn view(edit: &TextEdit, _: &mut Cx<TextEdit>) -> El {
    let theme = tok::theme(false);
    let accent = tok::accent(0, false);
    let mode = if edit.focused { "Source" } else { "Preview" };
    col()
        .w_full()
        .h_full()
        .fill(theme.bg)
        .child(
            row()
                .w_full()
                .padding(20.0)
                .center_y()
                .child(
                    text("Runic.md")
                        .font(TextStyle::new(16.0, 600.0))
                        .color(theme.text)
                        .grow(1.0),
                )
                .child(
                    text("Playground   /   Unsaved")
                        .font(TextStyle::new(13.0, 400.0))
                        .color(theme.text_secondary),
                ),
        )
        .child(
            col()
                .key("page")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .fill(theme.card)
                .child(
                    editor(edit)
                        .key("editor")
                        .label("Markdown source")
                        .w_full()
                        .grow(1.0)
                        .padding(36.0)
                        .color(theme.text)
                        .caret(accent, accent.alpha(0.2))
                        .on_edit(|edit: &mut TextEdit| edit),
                ),
        )
        .child(
            row()
                .w_full()
                .padding(16.0)
                .child(
                    text(mode)
                        .font(TextStyle::new(13.0, 600.0))
                        .color(accent)
                        .grow(1.0),
                )
                .child(
                    text(format!("{} bytes", edit.text.len()))
                        .font(TextStyle::new(13.0, 400.0))
                        .color(theme.text_secondary),
                ),
        )
}

fn main() {
    rune::run(AppSpec::new(
        "Runic.md",
        (760.0, 560.0),
        || TextEdit::new(SAMPLE),
        view,
    ));
}

#[cfg(test)]
mod tests;
