# Rune integration and evidence

Pinned [dev commit ab451bd21766c6e706ce33dbe2a74636c4eac031](https://github.com/anomalyco/rune/commit/ab451bd21766c6e706ce33dbe2a74636c4eac031) was the upstream dev tip at inspection. Rune recommends a dev revision. This one provides field concealment, per-frame spans, native Linux support and scriptable debug builds. It passed the local checks below with upstream's Rust 1.99.1.

## Authoritative source

Initialize [references/rune](../references/rune) before making UI changes. Read these files there.

- [README](../references/rune/README.md#add-it), [facade guide](../references/rune/crates/rune/README.md) and [root manifest](../references/rune/Cargo.toml) cover integration, Cargo patches, Linux libraries and tooling.
- [Architecture](../references/rune/ARCHITECTURE.md), [hello](../references/rune/examples/hello/src/main.rs) and [rich clipboard](../references/rune/examples/rich-clipboard/src/main.rs) show runtime ownership, frame tests and a plain Markdown field with line fills.
- [rune-edit](../references/rune/crates/rune-edit/src/lib.rs) owns editing logic including selection, history, rich marks, substitutions, multiple carets and IME preedit. Anchor and focus are UTF-8 byte offsets. Wrapped movement uses Parley layout. [DisplayMap](../references/rune/crates/rune-edit/src/display_map/mod.rs) maps concealed and replacement spans between source and display.
- [Field construction](../references/rune/crates/rune/src/el/input.rs) and [span builders](../references/rune/crates/rune/src/el/text/spans.rs) specify the model binding and which coordinates each API accepts. [Caret scrolling tests](../references/rune/crates/rune/tests/integration/caret_follow.rs) demonstrate a scroll parent around an expanding field.

## Integration contract

Cargo does not inherit dependency patches. Pin `rune` and the root patches for `winit`, `sctk-adwaita`, `parley_engine`, `wgpu-hal` and `naga` to the same upstream Git URL and full revision. Rune resolves its internal path dependencies in Cargo's checkout. No local fork is needed. Defaults are disabled to omit unrelated media and other integrations. The manifest opts into bundled fonts, PNG, X11, Wayland decorations and native file dialogs. Agent CLI flags are available in debug builds.

For an explicitly approved upgrade, fetch dev in the submodule, inspect the proposed commit and check it out detached. Compare its toolchain, patch table, features, examples and API changes. Update every Git line together, regenerate the lock with Cargo, review transitive changes and stage the gitlink with `git add references/rune`. Update this record. Run `mise run check` and repeat the native and visual checks. The pin task compares the index and checkout to the manifest, then invokes Rune's own checker against the lock and patch list.

## Editing contract at ab451bd

Rune owns text, selection, history, grapheme navigation, clipboard requests, IME preedit, layout and caret following. Runic enables Enter to insert LF and supplies per-view spans in committed source bytes. Rune shifts spans around preedit. No concealment or rich editing is enabled.

- **Paste**. With the stock field, select all, cut and paste `"a\r\nb"`. The clipboard contains CRLF but the field receives LF. [TextEdit::paste](../references/rune/crates/rune-edit/src/input/paste.rs) calls [sanitize_with](../references/rune/crates/rune-edit/src/replace.rs). Runic's `on_input_paste` uses Rune's undoable `insert` for plain text containing CR and delegates other pastes. The runtime regression `shortcuts_round_trip_raw_multiline_source` reproduces the failure if the hook is removed. This preserves what the host delivers. A clipboard provider may already have transformed the text. Rune also sanitizes new IME commits in [commit_composed](../references/rune/crates/rune-edit/src/input.rs).
- **Deletion**. [prev_backspace](../references/rune/crates/rune-edit/src/replace.rs) treats emoji sequences and CRLF as units but lets a typist remove a combining accent separately. Forward Delete takes the whole grapheme. Runtime tests cover decomposed é, a flag and a skin-tone ZWJ emoji.
- **Mapping**. Spans style the source including markup. Marker colors override structural ink. Rune's span endpoints are u32. Very large files, bidirectional editing, font fallback and pointer placement during style changes need more validation.

## Presentation and caret following

Rune's [field spans](../references/rune/crates/rune/src/el/text/spans.rs) support concealment, atomic replacements, styled ranges and line fills. Zero-width ranges change advances and navigation. Runic uses only spans and line fills. [Hover motion](../references/rune/crates/rune/src/el/visuals/motion.rs) is confined to controls. Rune also supports blur, which this surface does not use.

At ab451bd, changing font metrics alone can move the caret outside the viewport. To reproduce, change the Source heading arm to body-sized bold while leaving Hybrid at 32 points for H1. Run `mise exec -- cargo test --locked -p runic-app switching_modes_keeps_a_distant`. In 45 repetitions of a heading and body line, moving left near EOF then switching to Source and back put the caret at y=1208 with a viewport ending at y=320. Rune's [caret follow](../references/rune/crates/rune/src/runtime/selection/caret.rs) handles input changes and its explicit request is crate-private. Sharing metrics fixes the regression without a synthetic edit or scroll correction.

## v0.1.0 integration

The pinned [dialog implementation](../references/rune/crates/rune/src/file_dialog/tx.rs) uses asynchronous callbacks. The native-file-dialog feature enables the Linux XDG portal via zbus with session bus access. This added 37 locked packages, including target-specific dependencies. No shell helper or separate chooser crate was added to the app. Cancellation leaves the document intact. Errors appear inline. Tests resolve Rune requests through Runtime. Native chooser and physical keyboard interaction remain unverified.

The root key preview handles application commands and yields editing events and composition to Rune. The [close hook](../references/rune/crates/rune/src/app/hooks.rs) and [quit hook](../references/rune/crates/rune/src/app/quit_request.rs) defer dirty exits. Find uses TextHighlight and [read_highlights_after_layout](../references/rune/crates/rune/src/el/tx/rects.rs) to scroll using shaped coordinates even with editor focus elsewhere.

## Reproduce the checks on Linux

```sh
mise run check
mise exec -- target/debug/runic scripts/carriage.md --size 860x780 --scale 1 --settle --theme light --tree target/light.json --snap docs/images/runic-light.png
mise exec -- target/debug/runic scripts/carriage.md --size 860x780 --scale 1 --settle --theme dark --script scripts/find.json --at 0.75 --tree target/dark.json --snap docs/images/runic-dark.png
mise exec -- python scripts/native.py
```

The last command needs a desktop and writes only a temporary fixture. Native replay injects events after OS dispatch. It validated opening, editing and saving on Fedora Wayland. A separate native window completed the Find script. Screenshots are headless. Both inspected trees contained 481 editor bytes at x=40, width 780. Light focused the editor. Dark focused the query and showed result 2 of 12. Physical clipboard, IME, assistive technology, window-manager close and X11 need manual validation. See [performance](performance.md).

## v0.0.3 performance samples

Local debug timings include about 54 ms for parsing 107,500 bytes with 2,500 sections. Four keystrokes and runtime frames near the middle of 10,000 bytes took about 108 ms versus 92 ms in the v0.0.2 baseline. Four subsequent Left keys and frames took about 91 ms. These single runs are diagnostic. They exceed a 60 Hz budget on average and do not predict release latency.

In v0.0.3 each view rebuild parsed committed text, allocates element and marker vectors, reserves span capacity and lets Rune flatten overlapping styles. Selection-only rebuilds pay this cost too. Color changes keep glyph metrics stable, but Rune may still measure or shape. A cached snapshot would need reliable invalidation even for direct edits to the public text string. Profile optimized builds before adding a cache, incremental parser or layout machinery.

## Earlier feasibility probe

v0.0.1 concealed the first simple double-asterisk pair per line when unfocused. Focus revealed all syntax and could reflow the field. v0.0.2 removed that probe. v0.0.3 uses [contextual color](design.md) to preserve individual caret stops.

## Contextual concealment experiment at ab451bd

Run `mise exec -- cargo test --locked -p runic-app probe_contextual -- --nocapture`. The isolated Runtime field hides both ends of each inactive strong or emphasis range with El::conceal. In `a **b** *i* z`, Right from byte 1 visits 4, 5, 6, 7, 9, 10, 11, 12, 13. It skips 2, 3 and 8 before an active owner can reveal itself. Compare the production arrows_walk_every_marker_and_grapheme regression.

This matches Rune's documented transform policy. [DisplayMap offsets](../references/rune/crates/rune-edit/src/display_map/offsets.rs) collapse interior bytes onto one advance. Leading/trailing bias can select an edge. Atomic replacements also lose interior stops. Raw copy and undo can still use model bytes, but hidden-only selections and highlights have no width. Revealing on focus or Find would also change wrap positions, pointer targets and viewport geometry. Preedit adds its own mapping. We stopped at the navigation failure, without claiming wrapped, selection, Find or IME validation for hidden text. Revisit with source-wise motion before mapping, explicit reveal for pointer/selection/search and a public way to follow the caret after reflow. This is an integration limitation, separate from the earlier metric-change reproduction.

## v0.1.1 interaction coverage

The [wake API](../references/rune/crates/rune/src/el/tx/wake.rs) replaces the previous deadline for one key. The Runtime timer test advances frames after input dispatch. A preedit alone creates no record. The pinned [portal code](../references/rune/crates/rune/src/file_dialog/portal.rs) runs asynchronously. Runic now explicitly focuses the editor on callback and keeps New from replacing the model during an outstanding Save As. Runtime exercises cancellation, refused offscreen requests and focus. These are application behaviors.

Run `mise run build` then `mise exec -- python scripts/native.py` on Wayland. Scripts isolate XDG state, inject events into real windows, verify UTF-8 saves, kill a dirty process, inspect startup trees and PNGs headlessly, and recover in another window. A child pointed at a missing session bus socket exercises Open and Save As errors, dirty Quit cancellation and confirmed discard. Early runs intermittently missed edits, timed out or produced no checkpoint even with script completion. Native fixtures now wait an extra second before input and validate outcomes. No upstream cause was isolated. A scripted pass cannot establish physical input reliability. See [manual testing](manual-testing.md).
