# runic-markdown

Experimental MIT library for source-preserving Markdown analysis and editing in Rust 1.99.1.
No Rune or window dependencies. The parser borrows your UTF-8 text and records
CommonMark structure, task markers and confirmed syntax in half-open byte ranges.
Unrepresented text remains in the source. Parse again after applying a change.

```rust
use runic_markdown::{Document, FormatCommand, format};

let mut source = String::from("café");
let doc = Document::parse(&source);
let change = format::apply(&doc, 0, source.len(), FormatCommand::ToggleBold).unwrap();
source.replace_range(change.range, &change.replacement);
assert_eq!(source, "**café**");
```

Use the returned selection in the updated source. A command can return
`None` or select a link destination without changing bytes.
See the [integration guide](https://github.com/ViniTamanhao/runic/blob/main/docs/external-integration.md) for private Git access.
