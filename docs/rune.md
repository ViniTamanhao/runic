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

## Local validation on Fedora Linux

- The native binary opened under Wayland. A short `WAYLAND_DEBUG=client` launch showed Mesa attaching and committing window buffers. Native interaction, X11 and accessibility clients were not manually tested.
- Runtime tests click the field, enter Unicode and newlines, move left and up, extend a selection, replace it, and wheel-scroll a long document. Separate tests exercise byte ranges across CRLF and incomplete delimiters.
- The preview PNG showed bold São Paulo and café with hidden delimiters. A runtime test checks that the element text changes on focus while the source remains identical. Replay selects all, types Café, presses Enter and types `**Rune**`. The software Vulkan smoke test checks the focused textbox, exact text, caret presence, collapsed selection at byte 14 and PNG signature. It does not compare pixels.

Reproduce from the root after `mise run build` and inspect both images and JSON files.

```sh
target/debug/runic-app --snap target/preview.png --tree target/preview.json --settle
mise run smoke
```

## Hybrid feasibility

The single-field experiment works for simple emphasis. Rune applies bold spans in model bytes and conceals the two delimiters when unfocused. Return needs explicit newline insertion. Focusing reveals all syntax and can reflow lines. The probe examines only the first two double-asterisk tokens per line and ignores Markdown context, so code, escapes and nested markup can be styled incorrectly.

Upstream documents source-based copy and undo with visible-only accessibility text for concealed input. Verify those contracts in Runic before relying on them. Test pointer placement during reflow, caret-local reveal, grapheme clusters, bidirectional text, font fallback and IME composition. No evidence yet establishes large-file responsiveness or the cost of rebuilding transformed text. Keep these questions open until measured.
