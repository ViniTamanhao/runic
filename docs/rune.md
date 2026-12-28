# Rune integration and evidence

## 0.3.1 ordered concealment

Pinned [e6de46ca13](https://github.com/anomalyco/rune/commit/e6de46ca13a64b4b0752975fc340ef12ca01b518)
after comparing the original fixtures and a [standalone Rune
probe](../crates/runic-app/src/rune_probe.rs). This is 334 commits beyond
6e57ad774e. Both patch tables remain empty. The root lock grows from 93
to 94 packages and the independent host from 79 to 80. The addition is
Rune's internal rune-rand. Registry versions and host feature sets stay fixed.

The [0.3.0 sorting change](https://github.com/anomalyco/rune/commit/eba7175ed2127c888485cbb21e63c0584d95290d)
routed display ranges through an erased comparator and a heap sort for
more than 20 items. See [sort](../references/rune/crates/rune-alloc/src/sort.rs).
This sorts even an already canonical list. The new
[display map](../references/rune/crates/rune-edit/src/display_map/mod.rs)
checks for ordered input before sorting both concealed ranges and replacement
pairs. Runic supplies sorted ranges, leaving clamping, merging and preedit
mapping to Rune. The patch is upstream. There are no local edits to Rune.

Separately, [span and line fill setters](../references/rune/crates/rune-el/src/el/text/spans.rs)
each invoke [rich input synchronization](../references/rune/crates/rune-el/src/el/text/pills.rs).
For transformed inputs this walks the existing decorations and flattens the
result again. Supplying the small fill and family collections first avoids
a second pass over the largest collection. See [measurements](performance.md).

## 0.3.0 upgrade

From e53d2ef2f to [6e57ad774e94b3409cd24ba138678b43e7e9ff5a](https://github.com/anomalyco/rune/commit/6e57ad774e94b3409cd24ba138678b43e7e9ff5a), the fetched dev tip. The 2,439 intervening commits include incremental placement (#11845), corrected parent indices in Runtime element trees (#11833), single-line truncation fixes (#11202) and undo delta work (#11518). The workspace lock moves from 84 to 93 packages and the independent host from 76 to 79, with no new registry packages. Rune split the runtime, rendering and font stack into smaller crates. Both roots still have empty patch lists. Keep the existing host feature sets.

Use [El::conceal](../references/rune/crates/rune-el/src/el/text/spans.rs), [post-layout reads](../references/rune/crates/rune-el/src/el/tx/rects.rs), [focus rings](../references/rune/crates/rune-el/src/el/focus/ring.rs) and [static icons](../references/rune/crates/rune-text-types/src/icon/mod.rs). The [runtime caret request](../references/rune/crates/rune-runtime/src/runtime/selection/caret.rs) is hidden and unavailable through the public Tx used here. Retain the highlight-based follow path. No new animation or backdrop features are needed. See [performance](performance.md) for end-to-end results.

### Tab switching

Rune’s [instant_changes](../references/rune/crates/rune-el/src/el/motion.rs) applies layout immediately but leaves color springs running. In the [previous capture](images/tab-switch-before.png), the document had changed while the previous tab still had 84% fill opacity. The [updated capture](images/tab-switch-after.png) shows the selected tab and explorer row on the same frame as the document. The app uses [Tx::instant](../references/rune/crates/rune-el/src/el/tx.rs) for the selection change. Hover keeps its own timing.

For the headless comparison, use a fresh isolated Notebook workspace with Carriage.md from scripts/carriage.md and a short Notes.md. At 900×440, light, scale 1, click tree-row-0 at 0.1 s, tree-row-1 at 0.5 s and tab-1 at 1.2 s. Inspect the tree and PNG at 1.30 s. Over the full 1.90 s replay Rune reported 87 animating frames before and 12 after. These counts cover the whole interaction, including hover. They do not measure native input latency.

### Single-row header refinement

At the same Rune pin, the 860×780 headless captures put the 756-point editor at y=46, previously y=88. The Find replay focuses the query and reports 2 / 12. See [workspace and menu captures](design.md#chrome-and-orientation).

- **Runtime** — At 580 points a long title pushed the close target to x=491.94 while the strip ended at x=389. Capping the inner tab label group reserves 28 points for Close. The regression checks the close target and menu at 580, 700 and 860 points. After cancelling deletion, the moving File button intercepted a click on the workspace name. An immediate layout change on the header and body keeps that click and the recovery controls available on the first frame.
- **Menus** — Rune's [popup fallback](../references/rune/crates/rune-runtime/src/runtime/input/popup_fallback.rs) needs an in-window implementation on Linux. The app uses Rune anchored elements, modal dismissal and focus groups on both desktops. No new dependencies.
- **Native Wayland** — A scripted click on File then Save wrote the expected replacement to an isolated file. Workspace navigation, UTF-8 saving, SIGKILL recovery, failed portal and dirty quit scripts passed. Debug logs reported occasional main-thread stalls during concurrent compilation. Physical input and macOS remain unverified.

### Initial candidate validation

- **Headless** — Capture `scripts/carriage.md` at 860×780, scale 1 with `--settle`, `--tree` and `--snap` on each revision and theme, without a script. In both themes the tab width changed from 811.31 to 119.22 points, the centered field from 780 to 756 and the header from 46.25 to 50. Editor focus held in all four trees. The separate Find replay moved focus to the query and reported 2 / 12. See [image pairs](design.md#chrome-and-orientation). Runtime tests cover reverse UTF-8 selection, Tab and Enter, and control bounds at widths 580, 700 and 1280.
- **Layout timing** — Rune [animates handler commits by default](../references/rune/crates/rune-el/src/el/tx.rs). In the 580-point test, immediately opening Find after Files put the field at x=69.23 inside the 240-point sidebar. Call `Tx::instant` for both layout changes. In the simulated multi-draft restart, a four-line recovery summary left Recover All under the moving body. Limit the summary to two lines and expose the full text on truncation. Both reproductions pass. Rune source is unchanged.
- **External consumer** — Both editor trees and PNGs passed inspection, with independent Find counts 2 / 2 and 2 / 4. A separate temporary host consumed the two libraries from a local Git URL at `7df7c10` and replayed both panes using one Rune identity. This validates an unpublished revision locally.
- **Native Wayland** — With DISPLAY unset, the isolated debug replays passed UTF-8 save, SIGKILL recovery, failed portal, dirty quit protection, navigation, selected edit and save. The first session replay timed out after Rune reported script completion. An unchanged retry passed restart, inotify change, explicit reload and save. The timeout remains unexplained. Debug traces also reported occasional main-thread poll and key stalls around 11–12 ms. Physical input, macOS, Windows and hosted CI remain unverified here.

## 0.2.4 upgrade

Move from `ab451bd21766c6e706ce33dbe2a74636c4eac031` to [e53d2ef2f1d1ad4a4c577bcc45384ec4edf9d7ef](https://github.com/anomalyco/rune/commit/e53d2ef2f1d1ad4a4c577bcc45384ec4edf9d7ef).
The [cursor fix](https://github.com/anomalyco/rune/pull/8581) resolves direction per line and includes the earlier [IME display mapping fix](https://github.com/anomalyco/rune/pull/8577). Both PRs passed upstream check, Windows check, Clippy and Wasm checks. Later dev changes include renderer teardown changes outside this selection. PR checks leave native macOS behavior open.

Rune now owns windowing, GPU backends, accessibility and layout in its Git graph. The root patch list is empty. Remove the old winit, sctk-adwaita, parley_engine, wgpu-hal and naga patches from **both** manifests. The workspace lock shrank from 408 to 84 packages at upgrade (including Rune's `devtools` crates for debug headless tooling) with no new registry versions. Run `just pins` to check both locks against the upstream manifest, checkout and staged gitlink.

The library selects `text-edit` and `text-full`. Hosts supply desktop shell, fonts, `devtools` (debug headless/JSON tooling; compiled out of release builds), PNG, CPU startup and Metal support. The app adds native dialogs, accessibility, X11 and paint reuse. Keep contextual concealment, post-layout reads, repeat suppression, independent focus and CRLF handling. Rune still sanitizes paste and IME commit in `rune-edit/src/input` and keeps `request_caret_follow` crate-private. Use the Runtime tests for source and geometry. Native portal timing is separate.

Native scripts still skip keyed waits. See `window_script_ignores_await_key_and_replays_following_event` in [Rune’s test](../references/rune/crates/rune/src/window/host/window_script_tests.rs). The termination probe observes an installed draft containing the last edit. Portal clicks still depend on the desktop responding within the script interval.

## Historical integration through 0.2.3

Pinned [dev commit ab451bd21766c6e706ce33dbe2a74636c4eac031](https://github.com/anomalyco/rune/commit/ab451bd21766c6e706ce33dbe2a74636c4eac031) was the workspace Rune revision (no fork or silent upgrade). All v0.1.2 objectives — encapsulated `Editor`, single-step formatting undo groups, genuine contextual concealment, and post-layout caret following — were implemented directly on pinned `ab451bd` using existing Rune primitives.

## Authoritative source

Initialize [references/rune](../references/rune) before making UI changes. Key verified files at `ab451bd`:

- [DisplayMap](../references/rune/crates/rune-edit/src/display_map/mod.rs) and [offsets](../references/rune/crates/rune-edit/src/display_map/offsets.rs): bidirectional model-to-display byte mapping for concealed ranges and IME preedit.
- [El::conceal](../references/rune/crates/rune-el/src/el/text/spans.rs): per-frame zero-width concealment on `text_input`; caret motion and hit-testing step across concealed ranges, accessibility exposes visible text, and copy/cut/find/undo operate on full `TextEdit::text`.
- [TextEdit::undo_group](../references/rune/crates/rune-edit/src/history/edit.rs): groups multi-step replacements and selection updates into one logical undo step.
- [TextEdit::replace_text](../references/rune/crates/rune-edit/src/document.rs) and [replace_text_recorded](../references/rune/crates/rune-edit/src/amend.rs): explicit history reset vs recorded replacement semantics.
- [El::on_input_key](../references/rune/crates/rune-el/src/el/input.rs), [Tx::key_repeat](../references/rune/crates/rune-el/src/el/tx/keys.rs) and [CaretFollowCheck](../references/rune/crates/rune-runtime/src/runtime/selection/caret.rs): routes editor shortcuts strictly when the editor is focused, lets Runic suppress OS key repeats on formatting toggles, and automatically requests `caret_follow` when the handler mutates text or caret.
- [Tx::read_highlights_after_layout_erased](../references/rune/crates/rune-el/src/el/tx/rects.rs) and `TextHighlight::caret`: post-layout highlight/caret geometry reads for offscreen search navigation and mode-switch caret following.

## Integration contract

Cargo does not inherit dependency patches. Match both root `[patch.crates-io]` tables to the exact upstream Rune manifest (currently empty at `e6de46ca13`). `just pins` verifies the submodule gitlink, `Cargo.toml`, `Cargo.lock`, and `examples/external` agree.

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
- **Explicit `caret_follow`**: Rune's `request_caret_follow` remains internal; Runic's `TextHighlight::caret` + `read_highlights_after_layout_erased` works cleanly with a 1-frame post-layout scroll adjustment.
- **Native scripted replay timing**: On Wayland, `scripts/native.py`'s `portal-failure` step still occasionally misses the `"dismiss"` button with the original 0.2.2 timings, while `save` and `recover` (real SIGKILL + draft recovery) pass reliably. `runic-app`'s Runtime test `dialog_failure_cancel_and_stale_save_protection` covers the portal failure path deterministically. In 0.2.3 one attempt missed Dismiss and another missed Discard. The final replay passed with more time between both portal requests and quit actions.
- **Large document mount**: The historical hybrid mount included 52,164 concealed ranges. The 0.2.3 bare-field reproduction also shows substantial first layout cost without concealment (see [performance](performance.md)).
- **Occluded Wayland `settle_reveal` cycle (`e6de46ca13`)**: When a Wayland compositor throttles `wl_surface.frame` to ~1 Hz while a frame or animation is pending, Rune's 250 ms `TIMER_FRAME_STALL` (`rune-host/src/window/host/any_host/turn.rs`) marks `live_visible(false)` and each 1 Hz `wl_callback.done` restores `live_visible(true)` and triggers `settle_reveal()`, sustaining ~0.8–1.0 Hz full-commit/paint frames (~7–10 ms / ~1–2% CPU on a 1 MiB document even with `EditorView::build` memoized down to `0.09–0.17 ms`). Visible settled windows stop drawing after Rune's 10 s caret blink timeout.

## Reproduce the checks on Linux

Run these commands in the [development shell](../README.md#develop) with isolated state for the captures.

```sh
just check
export XDG_STATE_HOME="$(mktemp -d)"
export XDG_CONFIG_HOME="$XDG_STATE_HOME/config"
target/debug/runic scripts/carriage.md --size 860x780 --scale 1 --settle --theme light --tree target/light.json --snap docs/images/runic-light.png
target/debug/runic scripts/carriage.md --size 860x780 --scale 1 --settle --theme dark --script scripts/find.json --at 0.75 --tree target/dark.json --snap docs/images/runic-dark.png
python scripts/native.py
```

Headless validation (`just check`) runs workspace tests across `runic-markdown`, `runic-edit` (including `tests/engine.rs` multi-instance isolation, concealment, repeated toggle, key-repeat and mouse-selection tests) and `runic-app`, plus `scripts/smoke.py` covering `edit.json`, concealed `find.json` and the standalone `embed` example. Native Wayland scripted validation (`scripts/native.py`) passed all three flows (`save`, `recover` after real SIGKILL, and `portal-failure` dismissal/cancel/discard).

## Host feature selection

The library disables Rune defaults. The app explicitly preserves its original
feature list. The in-tree example gets fonts and PNG support as dev features.
The independent Wayland host selects embedded fonts and titled frames, which
also enable frame support. The current Rune revision requires no patches.
Only the app requests native dialogs. Workspace-wide Cargo feature unification
can mask missing features, so CI also runs `just integration` separately.
Both lockfiles pass the upstream pin check. See the [manifest](external-integration.md)
and [desktop evidence](manual-testing.md). The same pinned IME sanitization,
clipboard workaround and one-frame scroll adjustment still apply.

## 0.3.1 validation on Linux

The development shell now exposes libfontconfig.so.1, dynamically
loaded by Rune. Without it, a custom mono field resolved to Inter and
Rune reported installed families as missing. Re-entering the shell and
replaying the same tree produced DejaVu Sans Mono. A named TeX Gyre
Pagella field also resolved correctly.

- Headless Runtime passed the workspace and independent suites, including
  a live system appearance change with a reversed UTF-8 selection, undo,
  reload and custom chrome at 580, 700 and 860 points. Both external
  trees and PNGs showed independent editor and query focus. A temporary
  host outside the checkout used a local Git URL at d494251 for both
  libraries, with one matching Rune revision. See [captures](design.md).
- Scripted native Wayland with DISPLAY unset passed appearance persistence
  during UTF-8 editing, save, real SIGKILL recovery, failed portal, dirty
  quit, navigation, selection, explicit reload and restart. Debug logs
  included main-thread startup and poll warnings. No physical input was
  used. See [native measurements](performance.md).
- Physical macOS, Windows engine CI and hosted release builds remain
  unverified here. Follow the [desktop checklist](manual-testing.md).

## 0.3.2 motion validation

At `e6de46ca13`, the public backdrop API also compiles without the
`layer-effects` feature. The pinned Rune manifest documents that this
omits the shader passes. The desktop host enables it and requests
`BlurPolicy::Auto`. No change to the Rune pin, patches or engine features.

Run `just smoke` for scripted 860 × 640 captures of `scripts/carriage.md`.
The replay in `scripts/motion.json` samples the sidebar at 0.32 s,
the menu at 0.73 s and rest at 2.6 s after rapid reversals. In the
first tree, explorer x was −8.16 and editor x was already 240.
Open had focus in the second. The editor regained focus and the final
tree reported no animation. Static and settled PNGs matched byte for byte
on the software run. Rune counted two animating frames across the entire
static replay and 104 with effects. These totals include input handling.

The Vulkan trees for light and dark at 0.95 s showed backdropBlur 8.
Software captures, including a custom light palette, showed 0 with solid
paper. Inspect the [captures](design.md#motion-and-depth). To repeat on
hardware, use the command below from an isolated environment.

```sh
export XDG_CONFIG_HOME=$(mktemp -d) XDG_STATE_HOME=$(mktemp -d)
RUNE_CPU_FIRST=off target/debug/runic scripts/carriage.md --theme dark --scale 1 --size 860x640 --script scripts/motion.json --at 0.95 --tree target/menu.json --snap target/menu.png
```

Native Wayland with DISPLAY unset passed the save and appearance replay,
SIGKILL recovery and portal-failure cancellation and discard. Runtime
tests inject motion and transparency changes. Physical accessibility
switches and physical input remain untested. Both independent host PNGs
and trees showed separate fields and query focus. An outside-checkout
consumer built with Cargo check against the local Git revision
`12f6969`, resolving both 0.3.2 libraries and Rune `e6de46ca13`.

## 0.3.3 interaction evidence

Rune remains at `e6de46ca13`. The old workspace view returned before
constructing the editor, navigation did not request animated turns and the
transition started at 88% opacity with four points of travel. A v0.3.2
navigation replay reported zero animating frames. Rune's
[entrance policy](../references/rune/crates/rune-el/src/el/motion.rs)
excludes instant removals. The palette now remains a keyed modal sibling
of the body. Navigation requests animated turns on entry and dismissal.
The modal handles its own key preview because the shell preview alone
missed result navigation in Runtime.

Run `python scripts/refinement.py` after a debug build. At 50 ms into
quick-open and Find, the captured opacity was 0.75 with the query focused.
At 50 ms into dismissal the palette was at 0.26 and editor focus had
returned. Inspected 920 × 620 light at 1×, 580 × 420 dark at 2× and
860 × 640 custom at 1.5×. The Settings capture used the same view mounted
as a primary headless view in a temporary build. The external host rendered
both independent editors and query histories.

The [field replacement API](../references/rune/crates/rune-el/src/el/text/spans.rs)
and `InputPress::glyph_offset` preserve source hit testing. The Runtime test
`checkbox_hit_uses_source_byte_and_one_undo` presses a replacement, checks
the selection and one revision, then undoes it. The glyphs are font-provided
ballot boxes. The [inline icon implementation](../references/rune/crates/rune-el/src/el/pills.rs)
requires static text. Field pills use edit marks. The global hanging-indent setters affect every paragraph. See the 0.3.4 per-line alternative below. Custom checkbox outlines remain open.

On Wayland the client trace showed a second toplevel titled Runic.md Settings
for Ctrl+, and a repeated toolbar request reused the window. Native scripts
verified workspace search, editing and saving, recovery after termination,
portal failure, restart and explicit reload. Physical input, assistive
technology and macOS window behavior still need review. The independent
Git consumer at `ce9fbd4` built outside the checkout and passed both tests
with one pinned Rune and no native dialogs or app dependency.

In GitHub Actions run `52187539519` on PR #19, `Desktop (ubuntu-24.04)` passed,
while `Windows engine (runic-markdown + runic-edit)` failed at
`scripts/external.py:29` with `UnicodeDecodeError` because Python on Windows
defaulted to CP1252 when reading Rune's UTF-8 JSON tree containing `☐`
(`0xe2 0x98 0x90`). Separately, `Desktop (macos-15)` was cancelled after 15
minutes with zero executed steps because GitHub hosted arm64 capacity never
assigned a runner (unrelated to the Windows encoding failure). All Python
scripts in `scripts/` now specify strict `encoding="utf-8"` for UTF-8 text,
TOML, JSON and captured UTF-8 subprocess I/O, and `just integration` runs
`scripts/test_encoding.py` to enforce explicit strict UTF-8 across `scripts/`
and exercise Unicode bullets, checkboxes and multilingual content under
non-UTF-8 locales with `-X warn_default_encoding -W error::EncodingWarning`.
Re-running hosted `windows-2025` and `macos-15` CI remains pending push.


## 0.3.4 pin review

Reviewed 396 commits from the pin through [7aaba6d9a3](https://github.com/anomalyco/rune/commit/7aaba6d9a3)
by log and selected source paths. Upstream added incremental shaping for
[streamed appends](https://github.com/anomalyco/rune/commit/13ac789674),
[off-thread spatial motion](https://github.com/anomalyco/rune/commit/f4321f4f8f),
and fixes for [final accessibility bounds](https://github.com/anomalyco/rune/commit/05f5d0096c),
[macOS marked text](https://github.com/anomalyco/rune/commit/14ea76efde)
and [child window placement](https://github.com/anomalyco/rune/commit/b8b3310e5a).
These need dedicated host tests. No demonstrated improvement for mid-document
replacement rebuilding, editable inline controls or occluded caret timers
justifies changing the pin. No Rune source or features changed.

- Run `cargo test --release --locked -p runic-app profile_rune_events -- --ignored --nocapture --test-threads=1`.
  Compare variants 3 and 4. Only the latter adds 5,334 literal replacements.
  The [setters](../references/rune/crates/rune-el/src/el/text/spans.rs)
  copy overrides and resynchronize displayed content. The
  [map builder](../references/rune/crates/rune-edit/src/display_map/edit.rs)
  materializes ranges when transforms change.
- For a wrap probe put a long plain paragraph before a long list item.
  [LineLayout](../references/rune/crates/rune-text-types/src/spec.rs)
  supports a wrap offset for each source line, including editable text.
  [remap_lines](../references/rune/crates/rune-edit/src/display.rs) rebuilds
  transformed display text and walks line boundaries on rich synchronization.
  Compare `profile_list_wrap` with `profile_workloads` for two different
  content shapes. Quoted prefixes retain their own rail.
- Type `- [X] café` after a blank line and move the caret above it. Inspect
  the Rune accessibility tree. The replacement is text in one editable field.
  It lacks an independent checkbox node or action. Return to the item and
  use the task shortcut to edit the raw marker. The app does not inject
  rich edit marks into plain Markdown.

### Local validation record

The debug and optimized suites each passed 127 tests including doctests.
The ten ignored profiling tests ran through `just profile`. Clippy with
warnings denied, pin checks, formatting, smoke, independent integration,
strict encoding tests and Rustdoc passed. Scripted navigation, session
capture and refinement replays used isolated state. At 50 ms into entry
the navigator opacity was 0.749 and the workspace query held focus. At
50 ms into dismissal opacity was 0.264 and focus was already back in the
editor. Find entry similarly focused its query. The 580-point dark and
fractional custom screenshots preserve the dirty dot and close target.

The AccessKit regression checks selected dirty-tab description, action
versus toggle semantics and a preferences switch. The element trees and
PNG pairs cover three themes, three widths and three scale factors on
both builds. They do not establish complete native traversal, physical
screen reader output, compositor presentation or macOS behavior.

On the final Linux build, native Wayland validation (`DISPLAY` unset) passed
UTF-8 save and appearance persistence, real SIGKILL recovery (single and two
dirty tabs without mutating originals), unavailable-portal cancellation and
discard through the new modal confirmation dialog, workspace navigation,
clean restart with inotify external edit and explicit reload, and a Wayland
client trace confirming `xdg_toplevel` titles `"Runic"` and `"Runic Settings"`.
Native X11 (`WAYLAND_DISPLAY` unset, `DISPLAY=:0`) passed scripted UTF-8 save.
A separately extracted `runic-0.3.4-linux-x86_64.tar.gz` archive launched
cleanly on Wayland with title `"Runic"`.

The final v0.3.4 refinements use verified pinned Rune `e6de46ca13` primitives
without touching Rune source: `El::on_focus_change` for inline-rename blur
cancellation, `El::draggable` / `El::drag_threshold` / `El::drag_preview` /
`El::accepts_payload` / `El::on_payload_hover` / `El::on_payload_drop` plus
`El::scroll_drag_auto_scroll(DragAutoScroll)` for explorer drag-and-drop, and
`El::modal_tx(false, ...)` + `El::default_button()` for modal confirmation
dialogs. Physical macOS testing, physical assistive technology testing
(VoiceOver / Orca), and controlled foreground 60 Hz presentation remain
unverified in this environment.
