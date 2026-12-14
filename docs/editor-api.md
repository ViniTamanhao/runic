# Embedding Runic

These interfaces are experimental. Use the workspace Rune revision and root patches in [Cargo.toml](../Cargo.toml). A minimal host using the workspace dependencies looks like this.

```rust
use rune::{AppSpec, Cx, El, TextEdit};
use runic_edit::{Mode, Theme, editor_with};

struct Host { edit: TextEdit }

fn view(host: &Host, cx: &mut Cx<Host>) -> El {
    editor_with(&host.edit, |s: &mut Host| &mut s.edit,
                Mode::Hybrid, Theme::new(cx.system_dark()))
        .key("body").w_full().h_full()
}

fn main() {
    rune::run(AppSpec::new("Draft", (700., 500.),
        || Host { edit: TextEdit::new("# Hello") }, view));
}
```

Keep the same model across view rebuilds. Supply the same field in the accessor. Use a scrolling parent for longer documents as in [the app](../crates/runic-app/src/view.rs). Use Mode::Source or Mode::Hybrid with Theme::new(true) for dark and false for light. The editor convenience function selects light Source.

Read committed contents from `edit.text`. Use `set_caret`, `set_selection(anchor, focus)`, `selected()` and `insert` in a Rune update. Construct a fresh TextEdit for an unrelated document to reset history. Directly replacing the string may invalidate selection, undo state and decorations. IME preedit is transient.

`runic_markdown::Document::parse(&edit.text)` borrows the source. Inspect elements, syntax and enclosing elements at a byte with `at`. Reparse after changes. Slice only valid half-open UTF-8 boundaries. Element indices are snapshot-local. `runic_edit::search::matches(source, query, sensitive)` returns source ranges usable with Rune TextHighlight. Empty queries return no matches. No normalization, regex or replacement is applied. See [architecture](architecture.md) for supported syntax and [Rune](rune.md) for grapheme, clipboard and size limits.

For repeated views keep one `runic_edit::ParseCache::default()` per host and call `cache.editor(edit, access, mode, theme)`. The free functions remain uncached. Document::source now borrows the snapshot, so keep it alive while using the returned slice. Document::into_owned retains an immutable source copy and moves the parsed vectors.
