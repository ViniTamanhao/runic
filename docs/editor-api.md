# Embedding Runic

These interfaces are experimental and pre-1.0. Start with the [external manifest and setup](external-integration.md). `runic-edit` has no dependency on `runic-app`.

## Minimal host

```rust
use rune::{AppSpec, Cx, El, Tx, col};
use runic_edit::{Editor, Theme};

struct Host {
    editor: Editor,
    changes: usize,
}

fn view(host: &Host, cx: &mut Cx<Host>) -> El {
    let theme = Theme::new(cx.system_dark());
    col()
        .key("page")
        .w_full()
        .h_full()
        .fill(theme.paper)
        .scroll(Default::default())
        .on_mount(|s: &mut Host, tx| s.editor.focus(tx))
        .child(
            host.editor
                .view(|s: &mut Host| &mut s.editor, theme)
                .on_change(|s: &mut Host, _: &mut Tx| s.changes += 1)
                .build(),
        )
}

fn main() {
    rune::run(AppSpec::new(
        "Draft",
        (760., 540.),
        || Host {
            editor: Editor::new("# Hello\n\nWrite **Markdown** here."),
            changes: 0,
        },
        view,
    ));
}
```

See the complete standalone example in [embed.rs](../crates/runic-edit/examples/embed.rs) and launch it with `just example`.

## Public `Editor` API

- **Creation & configuration**: `EditorConfig::named(name)`, `Editor::new(source)`, `Editor::with_config(source, EditorConfig)`, `config()`, `set_config(config)`, `set_theme(Option<Theme>)`, `theme(system_dark)`.
- **Authoritative source & replacement**: `source() -> &str`, `is_empty()`, `revision() -> u64`, `replace_document(source, HistoryMode::Reset | HistoryMode::Record)`.
- **Selection & editing**: `selection() -> Selection`, `selected_text() -> &str`, `set_caret(byte)`, `set_selection(anchor, focus)`, `insert(text)`, `is_focused()`, `is_composing()`, `focus(tx)`.
- **History**: `undo() -> bool`, `redo() -> bool`, `can_undo()`, `can_redo()`.
- **Presentation**: `mode() -> Mode` (`Mode::Hybrid` = **Live Preview**, `Mode::Source` = **Markdown**), `set_mode(Mode)`, `set_mode_and_follow(Mode, tx)`, `toggle_mode()`, `toggle_mode_and_follow(tx)`, `follow_caret(tx)`.
- **Formatting commands**: `execute(Command) -> bool`, `Editor::shortcut_command(&KeyEvent) -> Option<Command>`. Repeated key events (`Tx::key_repeat()`) are consumed without re-executing shortcuts; no-op commands return `false` without recording undo steps or firing `on_change`.
  - `Command::ToggleBold` (`Ctrl+B`)
  - `Command::ToggleItalic` (`Ctrl+I`)
  - `Command::InsertLink` (`Ctrl+K`)
  - `Command::ToggleInlineCode` (`` Ctrl+` ``)
  - `Command::SetHeading(1..=6)` (`Ctrl+1`–`Ctrl+6`)
  - `Command::ToggleTask` (`Ctrl+Shift+X`)
- **Search**: `search() -> &SearchState`, `open_search(tx)`, `close_search(tx)`, `set_search_query(q)`, `set_search_case_sensitive(bool)`, `toggle_search_case(tx)`, `next_match(tx)`, `prev_match(tx)`, `handle_search_key(&KeyEvent, tx) -> bool`, `search_input(access, theme) -> El`.
- **Markdown & coordinate mapping**: `with_document(|doc| ...)`, `concealed_ranges() -> Vec<Range<usize>>`, `display_map() -> DisplayMap`, `source_to_visual(byte)`, `visual_to_source(byte)`.
- **Rendering**: `editor.view(access, theme).on_change(cb).build() -> El`.

## Ownership and isolation guarantees

- Keep the same `Editor` value across view rebuilds and supply the same accessor closure to `view` and `search_input`.
- Multiple `Editor` instances can coexist in the same application without sharing document buffers, selection, undo history, parse caches or search state (give each instance distinct `EditorConfig::{editor_key, query_key, scroll_viewport}`).
- `runic_markdown::Document::parse(source)` and `runic_markdown::format::apply(doc, anchor, focus, command)` remain available directly for UI-independent Markdown inspection and transformation.

## Change observation in 0.1.4

Use `revision()` as the common signal. It starts at zero per editor and advances
once per committed change, wrapping at the u64 limit. Compare before and after
a call, or sample once per frame if intermediate changes can be coalesced.

| Operation | Revision | View callback |
| --- | --- | --- |
| Typing, deletion, paste, IME commit, formatting shortcut, keyboard undo/redo | +1 if bytes change | Once per mutation |
| Direct insert, execute, Record or Reset replacement, undo, redo | +1 if bytes change | None |
| Selection, preedit, mode, theme, Find, repeated key suppression, no-op | Unchanged | None |

Rune supplies host state and a transaction during interactive input. A direct
method call has neither. The callback observes updated search results and
revision. Avoid counting the same edit through both mechanisms. Compare
`source()` with the saved baseline for dirty state, since undo can restore the
saved bytes at a higher revision.

Source positions are UTF-8 byte offsets. Selection keeps direction, and its
ordered range excludes the end. Setters clamp to the preceding scalar boundary.
For user-facing selections choose whole graphemes. Display offsets can collapse
several source positions into one. Never persist a display offset as a source position.

**Migration from 0.1.3.** No method signatures changed. Equal-byte Record now
preserves selection and history. Reset always clears search and history and
moves to byte zero, even when revision stays unchanged. An identical insertion
can collapse selection. Closing Find clears active ranges while retaining the query.
Hosts that relied on transitive Rune features must request them explicitly.

### Live Preview replacements in 0.3.3

Use `Editor::display_map()` for byte mapping. `concealed_ranges()` covers
zero-width ranges only. A visible replacement such as • can occupy more
UTF-8 bytes than its source marker. A checkbox press is an interactive
edit and triggers the view callback once. Markdown mode and active item
syntax retain ordinary text selection and editing.

### List layout in 0.3.4

Soft wraps on standalone list prefixes use Rune line layouts in Live Preview.
The mapping API still addresses committed source bytes. A host must use Rune
geometry for pointer coordinates and scrolling. Column counts alone cannot
predict the pixel position of a wrapped line or a replacement glyph.
