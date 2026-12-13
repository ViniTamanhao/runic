//! Rune presentation for the source-preserving emphasis experiment.
use rune::{El, Span, TextEdit, TextStyle, text_input};
use runic_markdown::strong_samples;

/// The host owns the edit and binds it with El::on_edit.
pub fn editor(edit: &TextEdit) -> El {
    let mut spans = Vec::new();
    let mut hidden = Vec::new();
    for range in strong_samples(&edit.text) {
        spans.push(Span::new(range.start, range.end).bold());
        if !edit.focused {
            hidden.extend([range.start - 2..range.start, range.end..range.end + 2]);
        }
    }
    text_input(edit, TextStyle::new(18.0, 400.0).lh(28.0))
        .return_inserts_newline(true)
        .spans(spans)
        .conceal(hidden)
}
