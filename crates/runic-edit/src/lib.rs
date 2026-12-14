//! Hybrid Markdown in a single plain Rune field.
pub mod search;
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
    field(edit, access, theme, decorations(edit, mode, theme))
}

/// One immutable snapshot per editor. Reuse depends on exact committed bytes,
/// including when the host replaces the model or mutates its public string.
#[derive(Default)]
pub struct ParseCache(std::cell::RefCell<Option<Document<'static>>>);

impl ParseCache {
    fn decorations(&self, edit: &TextEdit, mode: Mode, theme: Theme) -> (Vec<Span>, Vec<LineFill>) {
        let mut entry = self.0.borrow_mut();
        if entry.as_ref().is_none_or(|d| d.source() != edit.text) {
            // Release the old vectors before allocating the next full parse.
            *entry = None;
            *entry = Some(Document::parse(&edit.text).into_owned());
        }
        from_doc(edit, mode, theme, entry.as_ref().unwrap())
    }

    pub fn editor<S: 'static>(
        &self,
        edit: &TextEdit,
        access: fn(&mut S) -> &mut TextEdit,
        mode: Mode,
        theme: Theme,
    ) -> El {
        field(edit, access, theme, self.decorations(edit, mode, theme))
    }
}

fn field<S: 'static>(
    edit: &TextEdit,
    access: fn(&mut S) -> &mut TextEdit,
    theme: Theme,
    (spans, fills): (Vec<Span>, Vec<LineFill>),
) -> El {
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
    from_doc(edit, mode, t, &doc)
}
fn from_doc(edit: &TextEdit, mode: Mode, t: Theme, doc: &Document) -> (Vec<Span>, Vec<LineFill>) {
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
            // Rune follows input events, not arbitrary metric changes.
            // Keep shaping identical when switching presentation.
            Kind::Heading(level) => span.size(Theme::HEADING[level as usize - 1]).weight(700.),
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
    let (lo, hi) = edit.range();
    for marker in doc.syntax() {
        let mut owner = &doc.elements()[marker.owner];
        if matches!(owner.kind, Kind::TaskMarker { .. }) {
            // Loose lists can wrap the marker in a paragraph.
            while let Some(parent) = owner.parent {
                owner = &doc.elements()[parent];
                if owner.kind == Kind::Item {
                    break;
                }
            }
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
        let color = if !hybrid || active {
            t.accent
        } else {
            t.syntax
        };
        spans.push(Span::new(marker.range.start, marker.range.end).color(color));
    }
    (spans, fills)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_accents_every_marker_and_hybrid_tracks_block_scope() {
        let mut e = TextEdit::new("> > one\n> > two\n\n~~~rs\nlet x = 1;\n~~~\n");
        let t = Theme::new(true);
        e.focused = true;
        let colors = |e: &TextEdit, mode| {
            let spans = decorations(e, mode, t).0;
            let markers = Document::parse(&e.text).syntax().len();
            spans[spans.len() - markers..]
                .iter()
                .map(|s| s.color.unwrap())
                .collect::<Vec<_>>()
        };
        e.set_caret(e.text.find("two").unwrap());
        assert_eq!(colors(&e, Mode::Source), vec![t.accent; 6]);
        assert_eq!(
            colors(&e, Mode::Hybrid),
            [t.accent, t.accent, t.accent, t.accent, t.syntax, t.syntax]
        );
        e.set_caret(e.text.find("let").unwrap());
        assert_eq!(
            colors(&e, Mode::Hybrid),
            [t.syntax, t.syntax, t.syntax, t.syntax, t.accent, t.accent]
        );
    }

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
            decorations(&edit, Mode::Source, t).0[0],
            Span::new(start, start + 5).bold()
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

#[cfg(test)]
#[path = "../../../scripts/workload.rs"]
mod workload;
#[test]
#[ignore = "optimized workload study"]
fn profile_workloads() {
    use std::time::Instant;
    for size in [10240, 102400, 1048576] {
        let edit = TextEdit::new(workload::workload(size));
        let start = Instant::now();
        let doc = Document::parse(&edit.text);
        let parse = start.elapsed();
        let start = Instant::now();
        let spans = from_doc(&edit, Mode::Hybrid, Theme::new(false), &doc);
        let build = start.elapsed();
        let cache = ParseCache::default();
        std::hint::black_box(cache.decorations(&edit, Mode::Hybrid, Theme::new(false)));
        let start = Instant::now();
        for _ in 0..5 {
            std::hint::black_box(cache.decorations(&edit, Mode::Hybrid, Theme::new(false)));
        }
        eprintln!(
            "{} bytes {} spans parse {parse:?} build {build:?} repeat {:?}",
            edit.text.len(),
            spans.0.len(),
            start.elapsed() / 5
        );
    }
}

#[test]
fn reuse_requires_exact_text_and_rebuilds_active_markers() {
    let cache = ParseCache::default();
    let mut edit = TextEdit::new("**a**");
    edit.focused = true;
    let check = |e: &TextEdit| {
        let t = Theme::new(false);
        let spans = cache.decorations(e, Mode::Hybrid, t).0;
        assert_eq!(spans, decorations(e, Mode::Hybrid, t).0);
        assert_eq!(cache.0.borrow().as_ref().unwrap().source(), e.text);
    };
    check(&edit);
    let first = cache.0.borrow().as_ref().unwrap().elements().as_ptr();
    edit.set_selection(1, 4);
    check(&edit);
    assert_eq!(
        first,
        cache.0.borrow().as_ref().unwrap().elements().as_ptr()
    );
    edit.text.replace_range(.., "abcde");
    check(&edit);
    edit = TextEdit::new("*日*");
    check(&edit);
    edit.insert("**");
    check(&edit);
}
