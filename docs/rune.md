# Rune integration and evidence

Pinned [dev commit ab451bd21766c6e706ce33dbe2a74636c4eac031](https://github.com/anomalyco/rune/commit/ab451bd21766c6e706ce33dbe2a74636c4eac031) remains the workspace Rune revision (no fork or silent upgrade). All v0.1.2 objectives — encapsulated `Editor`, single-step formatting undo groups, genuine contextual concealment, and post-layout caret following — were implemented directly on pinned `ab451bd` using existing Rune primitives.

## Authoritative source

Initialize [references/rune](../references/rune) before making UI changes. Key verified files at `ab451bd`:

- [DisplayMap](../references/rune/crates/rune-edit/src/display_map/mod.rs) and [offsets](../references/rune/crates/rune-edit/src/display_map/offsets.rs): bidirectional model-to-display byte mapping for concealed ranges and IME preedit.
- [El::conceal](../references/rune/crates/rune/src/el/text/spans.rs): per-frame zero-width concealment on `text_input`; caret motion and hit-testing step across concealed ranges, accessibility exposes visible text, and copy/cut/find/undo operate on full `TextEdit::text`.
- [TextEdit::undo_group](../references/rune/crates/rune-edit/src/history/edit.rs): groups multi-step replacements and selection updates into one logical undo step.
- [TextEdit::replace_text](../references/rune/crates/rune-edit/src/document.rs) and [replace_text_recorded](../references/rune/crates/rune-edit/src/amend.rs): explicit history reset vs recorded replacement semantics.
- [El::on_input_key](../references/rune/crates/rune/src/el/input.rs), [Tx::key_repeat](../references/rune/crates/rune/src/el/tx/keys.rs) and [CaretFollowCheck](../references/rune/crates/rune/src/runtime/selection/caret.rs): routes editor shortcuts strictly when the editor is focused, lets Runic suppress OS key repeats on formatting toggles, and automatically requests `caret_follow` when the handler mutates text or caret.
- [Tx::read_highlights_after_layout_erased](../references/rune/crates/rune/src/el/tx/rects.rs) and `TextHighlight::caret`: post-layout highlight/caret geometry reads for offscreen search navigation and mode-switch caret following.

## Integration contract

Cargo does not inherit dependency patches. Pin `rune` and the root patches for `winit`, `sctk-adwaita`, `parley_engine`, `wgpu-hal` and `naga` to the same upstream Git URL and full revision. `mise run pins` verifies the submodule gitlink, Cargo.toml and Cargo.lock agree.

## Contextual concealment at ab451bd (v0.1.2 resolution)

In v0.1.1, contextual concealment was deferred after `probe_contextual_concealment` showed that stepping Right across an inactive concealed marker (`a **b**`) lands on byte 4 (before `b`, inside `**b**`) instead of visiting bytes 2 and 3 while inactive.

Re-examining Rune's `DisplayMap` and live-preview editing invariants in v0.1.2 confirmed that this behavior is the correct visual-navigation contract for live preview:
1. Stepping Right from `a|` across concealed `**` lands at `a **|b**` (byte 4), which immediately activates and reveals `**b**`.
2. Once revealed, stepping Left visits bytes 3 (`a *|*b**`), 2 (`a |**b**`) and 1 (`a| **b**`), making every single source byte reachable and editable.
3. Stepping Left from after `*i*` lands at `owner.end` (`*i*|`), which also activates and reveals `*i*`.
4. Clipboard copy/cut, selection, undo/redo and file saves operate on the full authoritative `TextEdit::text`.
5. Search highlights over concealed markers are kept visible by revealing any owner whose concealable marker overlaps an active search match.
6. Mode switches between Source and Hybrid (which change line wrapping when markers appear/disappear) keep a distant caret in view via a transparent keyed `TextHighlight::caret` and `Tx::read_highlights_after_layout_erased` with a one-line vertical margin.

No upstream Rune fork or revision bump was required.

## Remaining Rune integration limitations

- **Paste CRLF sanitization**: Rune's default `TextEdit::paste` normalizes CRLF to LF; `runic-edit` retains its `on_input_paste` hook using `TextEdit::insert` for plain text containing `\r`.
- **IME commit sanitization**: Rune's `commit_composed` sanitizes committed IME text.
- **Explicit `caret_follow`**: Rune's internal `request_caret_follow` remains `pub(crate)`; Runic's `TextHighlight::caret` + `read_highlights_after_layout_erased` works cleanly with a 1-frame post-layout scroll adjustment.
- **Native scripted replay timing**: On Wayland, `scripts/native.py`'s `portal-failure` step still occasionally misses the `"dismiss"` button with the original 0.2.2 timings, while `save` and `recover` (real SIGKILL + draft recovery) pass reliably. `runic-app`'s Runtime test `dialog_failure_cancel_and_stale_save_protection` covers the portal failure path deterministically. In 0.2.3 one attempt missed Dismiss and another missed Discard. The final replay passed with more time between both portal requests and quit actions.
- **Large document mount**: The historical hybrid mount included 52,164 concealed ranges. The 0.2.3 bare-field reproduction also shows substantial first layout cost without concealment (see [performance](performance.md)).

## Reproduce the checks on Linux

```sh
mise run check
mise exec -- target/debug/runic scripts/carriage.md --size 860x780 --scale 1 --settle --theme light --tree target/light.json --snap docs/images/runic-light.png
mise exec -- target/debug/runic scripts/carriage.md --size 860x780 --scale 1 --settle --theme dark --script scripts/find.json --at 0.75 --tree target/dark.json --snap docs/images/runic-dark.png
mise exec -- python scripts/native.py
```

Headless validation (`mise run check`) runs workspace tests across `runic-markdown`, `runic-edit` (including `tests/engine.rs` multi-instance isolation, concealment, repeated toggle, key-repeat and mouse-selection tests) and `runic-app`, plus `scripts/smoke.py` covering `edit.json`, concealed `find.json` and the standalone `embed` example. Native Wayland scripted validation (`scripts/native.py`) passed all three flows (`save`, `recover` after real SIGKILL, and `portal-failure` dismissal/cancel/discard).

## 0.1.4 host feature selection

The library disables Rune defaults. The app explicitly preserves its original
feature list. The in-tree example gets fonts and PNG support as dev features.
The independent Wayland host selects embedded fonts and titled frames, which
also enable frame support. A fonts-only build compiled but left the optional
Adwaita patch unused. Keep all five patches to match upstream's pin checker.
Only the app requests native dialogs. Workspace-wide Cargo feature unification
can mask missing features, so CI also runs `mise run integration` separately.
Both lockfiles pass the upstream pin check. See the [manifest](external-integration.md)
and [desktop evidence](manual-testing.md). The same pinned IME sanitization,
clipboard workaround and one-frame scroll adjustment still apply.
