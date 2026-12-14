# runic-edit

Experimental MIT Markdown editor for Rune. Keep an `Editor` in host state, render
its view on each frame and read committed Markdown with `source()`. The host owns
the window, scroll container, focus requests, persistence and saved baseline.

```rust
use runic_edit::{Command, Editor, EditorConfig, Mode};

let mut editor = Editor::with_config("café", EditorConfig::named("draft"));
editor.set_mode(Mode::Source);
editor.set_selection(0, editor.source().len());
let before = editor.revision();
assert!(editor.execute(Command::ToggleBold));
assert_ne!(editor.revision(), before);
assert_eq!(editor.source(), "**café**");
assert!(editor.undo());
```

Observe interactive edits with `EditorView::on_change`. Compare revisions around
direct calls. For multiple fields give each a unique name and a matching scroll
viewport. Use the [tested consumer manifest](https://github.com/ViniTamanhao/runic/blob/main/examples/external/Cargo.toml)
and [integration guide](https://github.com/ViniTamanhao/runic/blob/main/docs/external-integration.md) for Rust 1.99.1,
the Rune pin, required root patches and private Git setup. See the
[API guide](https://github.com/ViniTamanhao/runic/blob/main/docs/editor-api.md) for search, shortcuts and history.
