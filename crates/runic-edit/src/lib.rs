//! Hybrid Markdown in a single plain Rune field.
mod theme;
use rune::{El, LineFill, Span, TextEdit, text_input};
use runic_markdown::{Document, Element, Kind};
pub use theme::Theme;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    Source,
    #[default]
    Hybrid,
}

/// Source highlighting for existing hosts.
pub fn editor<S: 'static>(edit: &TextEdit, access: fn(&mut S) -> &mut TextEdit) -> El {
    editor_with(edit, access, Mode::Source, Theme::new(false))
}

/// Both presentations bind the same committed source and history.
pub fn editor_with<S: 'static>(
    edit: &TextEdit,
    access: fn(&mut S) -> &mut TextEdit,
    mode: Mode,
    theme: Theme,
) -> El {
    let (spans, fills) = decorations(edit, mode, theme);
    text_input(edit, Theme::BODY)
        .on_edit(access)
        .on_input_paste(move |state: &mut S, content, _| {
            // Rune's default paste sanitizes CRLF to LF. Raw insertion keeps
            // clipboard bytes intact while still recording a Rune undo step.
            if !content.text().contains('\r') {
                return false;
            }
            access(state).insert(content.text());
            true
        })
        .return_inserts_newline(true)
        .color(theme.ink)
        .caret(theme.caret, theme.selection)
        .spans(spans)
        .line_fills(fills)
}

fn decorations(edit: &TextEdit, mode: Mode, t: Theme) -> (Vec<Span>, Vec<LineFill>) {
    let doc = Document::parse(&edit.text);
    let content_end = |e: &Element| {
        e.range.start
            + edit.text[e.range.clone()]
                .trim_end_matches(['\r', '\n'])
                .len()
    };
    let hybrid = mode == Mode::Hybrid;
    let mut spans = Vec::with_capacity(doc.elements().len() + doc.syntax().len());
    let mut fills = Vec::new();
    for e in doc.elements() {
        let start = e.range.start;
        let end = content_end(e);
        let span = Span::new(start, end);
        spans.push(match e.kind {
            Kind::Heading(level) if hybrid => {
                span.size(Theme::HEADING[level as usize - 1]).weight(700.)
            }
            Kind::Heading(_) => span.bold().color(t.accent),
            Kind::Strong => span.bold(),
            Kind::Emphasis => span.italic(),
            Kind::Link if hybrid => span.color(t.accent).underline(t.accent),
            Kind::Link => span.color(t.accent),
            Kind::TaskMarker { .. } | Kind::ThematicBreak => span.bold().color(t.accent),
            Kind::InlineCode if hybrid => span.mono().color(t.code).bg(t.wash, 1.5),
            Kind::IndentedCode | Kind::InlineCode | Kind::FencedCode => {
                if hybrid {
                    fills.push(
                        LineFill::new(start, end)
                            .bg(t.wash)
                            .radius(Theme::RADIUS)
                            .outset(10., 3.),
                    );
                }
                span.mono().color(t.code)
            }
            Kind::BlockQuote => {
                if hybrid {
                    fills.push(
                        LineFill::new(start, end)
                            .left_bar(2., t.accent)
                            .outset_x(10.),
                    );
                }
                span.italic().color(t.secondary)
            }
            Kind::Item | Kind::List { .. } | Kind::Paragraph => continue,
        });
    }
    if hybrid {
        let (lo, hi) = edit.range();
        for marker in doc.syntax() {
            let mut owner = &doc.elements()[marker.owner];
            if matches!(owner.kind, Kind::TaskMarker { .. })
                && let Some(parent) = owner.parent
            {
                owner = &doc.elements()[parent];
            }
            // A collapsed caret touches either edge. A selection needs
            // actual overlap. Exclude trailing block newlines.
            let start = owner.range.start;
            let end = content_end(owner);
            let active = edit.focused
                && if lo == hi {
                    (start..=end).contains(&lo)
                } else {
                    lo < end && hi > start
                };
            let color = if active { t.accent } else { t.syntax };
            spans.push(Span::new(marker.range.start, marker.range.end).color(color));
        }
    }
    (spans, fills)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn completing_and_moving_markup_refreshes_source_spans() {
        let mut edit = TextEdit::new("é **x");
        let t = Theme::new(false);
        edit.set_caret(edit.text.len());
        assert!(decorations(&edit, Mode::Hybrid, t).0.is_empty());
        edit.insert("**");
        edit.set_caret(0);
        edit.insert("東京\r\n");
        let start = "東京\r\né ".len();
        assert_eq!(
            decorations(&edit, Mode::Source, t).0,
            [Span::new(start, start + 5).bold()]
        );
        let _field = editor(&edit, |state: &mut TextEdit| state);
        assert_eq!(edit.range(), ("東京\r\n".len(), "東京\r\n".len()));
    }

    #[test]
    fn reveal_tracks_nested_owners_edges_and_selections() {
        let mut e = TextEdit::new("- [x] **a *b***\r\n\r\n# end");
        let t = Theme::new(false);
        let active = |e: &TextEdit| {
            decorations(e, Mode::Hybrid, t)
                .0
                .into_iter()
                .filter(|s| s.color == Some(t.accent) && s.weight.is_none())
                .map(|s| s.start)
                .collect::<Vec<_>>()
        };
        assert!(active(&e).is_empty());
        e.focused = true;
        e.set_caret(6);
        assert_eq!(active(&e), [0, 2, 6, 13]);
        e.set_caret(11);
        assert_eq!(active(&e), [0, 2, 6, 13, 10, 12]);
        e.set_caret(17);
        assert!(active(&e).is_empty());
        e.set_selection(e.text.len(), 12);
        assert_eq!(active(&e), [0, 2, 6, 13, 10, 12, 19]);
        e.set_selection(15, 19);
        assert!(active(&e).is_empty());
    }
}
