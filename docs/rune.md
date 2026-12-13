# Rune integration and evidence

Pinned [dev commit ab451bd21766c6e706ce33dbe2a74636c4eac031](https://github.com/anomalyco/rune/commit/ab451bd21766c6e706ce33dbe2a74636c4eac031) was the upstream dev tip at inspection. Rune recommends a dev revision. This one provides field concealment, per-frame spans, native Linux support and scriptable debug builds. It passed the local checks below with upstream's Rust 1.99.1.

## Authoritative source

Initialize [references/rune](../references/rune) before making UI changes. Read these files there.

- [README](../references/rune/README.md#add-it), [facade guide](../references/rune/crates/rune/README.md) and [root manifest](../references/rune/Cargo.toml) cover integration, Cargo patches, Linux libraries and tooling.
- [Architecture](../references/rune/ARCHITECTURE.md), [hello](../references/rune/examples/hello/src/main.rs) and [rich clipboard](../references/rune/examples/rich-clipboard/src/main.rs) show runtime ownership, frame tests and a plain Markdown field with line fills.
- [rune-edit](../references/rune/crates/rune-edit/src/lib.rs) owns editing logic including selection, history, rich marks, substitutions, multiple carets and IME preedit. Anchor and focus are UTF-8 byte offsets. Wrapped movement uses Parley layout. [DisplayMap](../references/rune/crates/rune-edit/src/display_map/mod.rs) maps concealed and replacement spans between source and display.
- [Field construction](../references/rune/crates/rune/src/el/input.rs) and [span builders](../references/rune/crates/rune/src/el/text/spans.rs) specify the model binding and which coordinates each API accepts. [Caret scrolling tests](../references/rune/crates/rune/tests/integration/caret_follow.rs) demonstrate a scroll parent around an expanding field.

## Integration contract

Cargo does not inherit dependency patches. Pin `rune` and the root patches for `winit`, `sctk-adwaita`, `parley_engine`, `wgpu-hal` and `naga` to the same upstream Git URL and full revision. Rune resolves its internal path dependencies in Cargo's checkout. No local fork is needed. Defaults are disabled to omit unrelated media and other integrations. The manifest opts into bundled fonts, PNG, X11 and Wayland decorations. Agent CLI flags are available in debug builds.

For an explicitly approved upgrade, fetch dev in the submodule, inspect the proposed commit and check it out detached. Compare its toolchain, patch table, features, examples and API changes. Update every Git line together, regenerate the lock with Cargo, review transitive changes and stage the gitlink with `git add references/rune`. Update this record. Run `mise run check` and repeat the native and visual checks. The pin task compares the index and checkout to the manifest, then invokes Rune's own checker against the lock and patch list.

## Editing contract at ab451bd

Rune owns text, selection, history, grapheme navigation, clipboard requests, IME preedit, layout and caret following. Runic enables Enter to insert LF and supplies per-view spans in committed source bytes. Rune shifts spans around preedit. No concealment or rich editing is enabled.

- **Paste**. With the stock field, select all, cut and paste `"a\r\nb"`. The clipboard contains CRLF but the field receives LF. [TextEdit::paste](../references/rune/crates/rune-edit/src/input/paste.rs) calls [sanitize_with](../references/rune/crates/rune-edit/src/replace.rs). Runic's `on_input_paste` uses Rune's undoable `insert` for plain text containing CR and delegates other pastes. The runtime regression `shortcuts_round_trip_raw_multiline_source` reproduces the failure if the hook is removed. This preserves what the host delivers. A clipboard provider may already have transformed the text. Rune also sanitizes new IME commits in [commit_composed](../references/rune/crates/rune-edit/src/input.rs).
- **Deletion**. [prev_backspace](../references/rune/crates/rune-edit/src/replace.rs) treats emoji sequences and CRLF as units but lets a typist remove a combining accent separately. Forward Delete takes the whole grapheme. Runtime tests cover decomposed é, a flag and a skin-tone ZWJ emoji.
- **Mapping**. Spans style the complete parser ranges including markup. Rune's span endpoints are u32. Very large files, bidirectional editing, font fallback and pointer placement during style changes need more validation.

## Reproduce the checks on Linux

After `mise run build`, inspect the source sample and replay artifacts.

```sh
target/debug/runic-app --snap target/after.png --tree target/after.json --settle
mise run smoke
mise exec -- cargo test --locked -p runic-markdown repeated_sections -- --nocapture
mise exec -- cargo test --locked -p runic-app typing_in_a_long -- --nocapture
```

The sample PNG shows a blue heading and task markers, purple monospace code, bold and italic text with delimiters visible. The script focuses the textbox, selects all, types Café, presses Enter and types `**Rune**`. The smoke test checks exact source, focus, caret, collapsed selection at byte 14 and PNG signature. It does not compare pixels.

Runtime tests use a memory clipboard and synthetic key and IME input. They cover selection restoration on undo, redo, paste, preedit and commit, wheel scrolling and caret bounds while adding and traversing lines. A short Fedora Wayland launch with `WAYLAND_DEBUG=client` showed Mesa attaching and committing window buffers. Native keyboard, system clipboard, IME, X11 and accessibility clients were not exercised interactively.

One local debug run parsed 107,500 bytes (2,500 Markdown sections) in about 43 ms. Four keystrokes with runtime frames in the middle of a 10,000-byte styled document took about 88 ms total after setup. These are diagnostic samples without timing assertions or release performance guarantees. Full reparsing and layout may exceed a 60 Hz frame budget. Profile before adding display transformations.

## Earlier feasibility probe

v0.0.1 concealed the first simple double-asterisk pair per line when unfocused. Focus revealed all syntax and could reflow the field. That probe was removed in v0.0.2. A future hybrid mode must verify source/display mapping, selection, copy, accessibility, IME and hit testing across transformed ranges.
