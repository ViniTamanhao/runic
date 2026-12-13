//! Source-mode Markdown editing with Rune's plain text model.
use rune::{El, Span, TextEdit, TextStyle, text_input, tok};
use runic_markdown::{Document, Kind};

/// The host supplies access to the same edit for input and paste.
/// Decorations are derived from committed text, never the IME preedit.
pub fn editor<S: 'static>(edit: &TextEdit, access: fn(&mut S) -> &mut TextEdit) -> El {
    let document = Document::parse(&edit.text);
    text_input(edit, TextStyle::new(18.0, 400.0).lh(28.0))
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
        .spans(highlights(&document))
}

fn highlights(document: &Document<'_>) -> Vec<Span> {
    document
        .elements()
        .iter()
        .filter_map(|element| {
            let span = Span::new(element.range.start, element.range.end);
            Some(match element.kind {
                Kind::Heading(_) => span.bold().color(tok::accent(0, false)),
                Kind::Strong => span.bold(),
                Kind::Emphasis => span.italic(),
                Kind::Link | Kind::TaskMarker { .. } | Kind::ThematicBreak => {
                    span.color(tok::accent(0, false))
                }
                Kind::InlineCode | Kind::FencedCode | Kind::IndentedCode => {
                    span.mono().color(tok::accent(1, false))
                }
                Kind::BlockQuote => span.italic(),
                Kind::Paragraph | Kind::List { .. } | Kind::Item => return None,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completing_and_moving_markup_refreshes_source_spans() {
        let mut edit = TextEdit::new("é **x");
        edit.set_caret(edit.text.len());
        assert!(highlights(&Document::parse(&edit.text)).is_empty());
        edit.insert("**");
        edit.set_caret(0);
        edit.insert("東京\r\n");
        let cursor = edit.focus;
        let doc = Document::parse(&edit.text);
        let start = "東京\r\né ".len();
        assert_eq!(highlights(&doc), [Span::new(start, start + 5).bold()]);
        assert_eq!(doc.at(start).last().unwrap().kind, Kind::Strong);
        let _field = editor(&edit, |state: &mut TextEdit| state);
        assert_eq!(edit.range(), (cursor, cursor));
        assert_eq!(cursor, "東京\r\n".len());
    }
}
