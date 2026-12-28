# Architecture

The local dependency direction is `runic-app → runic-edit → runic-markdown`. Cargo uses Rune’s exact Git revision without patches. The submodule provides matching source and the pin checker. Dev builds omit debug symbols for size. Use `CARGO_PROFILE_DEV_DEBUG=1` when debugging.

## Ownership and boundaries

- **runic-markdown** owns UI-independent Markdown parsing (`Document::parse(&str)`), semantic element ranges (`elements()`, `at(byte)`), confirmed syntax markers (`syntax()`) and pure CommonMark-aware formatting transformations (`format::apply`). It has no Rune dependency. The source is authoritative even for incomplete syntax, escapes, entities, HTML and other unrepresented text.
- **runic-edit** is a self-contained, embeddable Markdown editor engine (`Editor`). It encapsulates Rune's `TextEdit` (committed text, selection, caret, undo/redo history and IME state), the per-editor `ParseCache`, `Mode` (`Mode::Source` = **Markdown**, `Mode::Hybrid` = **Live Preview**), `Theme` override, `EditorConfig`, formatting commands (`Command`) and keyboard routing (including `Tx::key_repeat()` suppression for formatting shortcuts), contextual concealment and source-to-visual `DisplayMap`, encapsulated `SearchState` (with independent query `TextEdit` and history), and change revision tracking (`revision()`). It has no window, filesystem or persistence policy and never depends on `runic-app`.
- **runic-app** is a thin Linux and macOS desktop shell consuming `runic-edit::Editor` strictly through its public API. It owns the window, local-directory workspaces and file explorer (`workspace::Workspace`), typed versioned TOML configuration and private [platform state](platforms.md) (`config::ConfigStore`), multi-document tab ownership (`OpenDocument` with stable `DocId`, independent `Editor`, `document::Document` baseline and scroll offset), native file and folder dialogs, destructive-action confirmations, per-document crash recovery (`recovery::Recovery`), appearance override and application-level shortcuts. See [workspace architecture](workspace.md).

Each `Editor` maintains one private `ParseCache`. Each render or formatting call compares its cached source key byte for byte with Rune's committed text. On mismatch it drops old vectors before a full reparse and builds a pure document-only per-owner marker index. Matching bytes imply the same Markdown structure even with a different history; spans, line fills, concealed ranges and highlights are recomputed from current focus, selection, theme, mode and search state whenever any presentation input changes, while `EditorView::build` memoizes the decorated field subtree behind a lightweight wrapper with `rune::memo` so unchanged editor frames skip presentation rebuilds. Hybrid concealment ranges are sorted by starting byte before handoff to Rune. This costs at most $O(N \log N)$ and lets Rune skip its general sort.

The presentation pass skips redundant italic spans inside quotes and secondary
bullet colors already supplied by a quote. It merges adjacent concealed ranges
only at field handoff. Public marker inspection retains individual boundaries.
The public display map merges the two ordered streams in linear time. Per-line
wrap offsets are derived anew from the marker, reveal state and body size.

## Visual boundaries

`runic-edit::Theme` supplies semantic colors, type scales, spacing and shared geometry to the writing field and Find. Hosts can override it per editor. Only the app chooses system appearance or persisted overrides, resolves compact toolbar layouts and supplies static Rune icons. Buttons preserve pointer focus and use Rune keyboard traversal. Search and confirmation surfaces reuse these tokens without sharing navigation state. No appearance data enters the parser or revision counter.

## External hosts

The independent [consumer](../examples/external) owns a workspace, lockfile and
two scroll containers. `EditorConfig::named` derives three stable keys per name.
The field key also scopes match and caret geometry. Search and document rendering
share the editor palette. Closing Find drops active ranges and retains query text.
Nested read-only inspection shares the immutable parse snapshot.

The host handles focus routing and window shortcuts. Rune supplies a host and
transaction only during view events. Interactive edits update revision and
search before calling the view callback. Direct editor calls use the same
revision counter without dispatching a callback. See [semantics](editor-api.md).
Resetting a document remains a lifecycle operation even on identical bytes.
The desktop app keeps explicit load and recovery transitions separate from edits.

## Parser and source coordinates

We use `pulldown-cmark` 0.13.6 with default features disabled and task lists enabled. Its CommonMark offset iterator supplies balanced events with original UTF-8 byte ranges. `Element` contains a `Kind`, half-open UTF-8 byte range and optional parent index into the snapshot. `at(byte)` scans for enclosing elements from outermost to innermost and returns no matches inside a multibyte scalar, at EOF or beyond.

`runic_markdown::format::apply(doc, anchor, focus, command)` computes minimal `TextChange { range, replacement, selection }` values from the parsed document:
- Decomposes inline selections into eligible inline segments, preserving structural block prefixes (task checkboxes, list markers, blockquotes, ATX headings) and respecting block and paragraph boundaries.
- Detects nested delimiter runs (e.g. `***hello***`, `**_hello_**`) and mixed formatted/unformatted selections so repeated toggles always alternate cleanly without accumulating delimiters.
- Respects CommonMark delimiter flanking rules, escaping, backtick run lengths and CommonMark §6.1 inline code padding, verifying wrapping edits locally against `Document::parse` and returning `None` (no-op) when CommonMark would not recognize the generated syntax.
- Treats fenced and indented code blocks as no-ops; treats `ToggleBold`, `ToggleItalic` and `InsertLink` strictly inside inline code as no-ops; treats whitespace-only bold/italic selections as no-ops.
- `Editor::execute(command)` applies each text-modifying `TextChange` inside `TextEdit::undo_group`, guaranteeing one logical undo step and restoring pre-command selection on undo; no-op and selection-only changes (such as `Ctrl+K` selecting an existing link URL) never record undo history or mark the document dirty.

## Presentation, concealment and mapping

`Document::syntax()` exposes `Syntax { owner, range }` in snapshot coordinates. In `Mode::Source` (**Markdown**), every marker is accented and zero ranges are concealed.

In `Mode::Hybrid` (**Live Preview**), `runic-edit` computes structural spans, line fills and contextual concealment ranges (`El::conceal`) in one linear pass (with $O(1)$ per-owner marker indexing):
- Inactive `Strong`, `Emphasis`, `InlineCode`, ATX/Setext `Heading` markers (including separating space or underline newline), non-empty `Link` brackets/suffixes, `BlockQuote` `> ` prefixes and non-empty closed `FencedCode` fence lines are passed to Rune's `El::conceal` so they occupy zero visual advance.
- Unordered item prefixes and task markers use Rune field replacements. The owner index associates each task with its item across intervening paragraphs. Active items and search hits retain raw syntax. The field and public DisplayMap use the same source ranges. Strict glyph presses invoke a pure parsed-task edit and the normal change callback.
- Any construct touched by the focused caret (`start..=end`), overlapped by a non-empty selection (`lo < end && hi > start`), or whose concealable marker is overlapped by an active search match reveals its full syntax in warm orange.
- **Transient list-dash presentation**: `runic-markdown` preserves strict CommonMark §4.3 Setext heading semantics (`Testing phrase\n-` parses as `Kind::Heading(2)`). In Live Preview only, `runic-edit` suppresses premature H2 styling while a single `-` (and optional trailing spaces) is actively typed on the line after a paragraph to start an unordered list, without mutating bytes or inserting blank lines. Completing `- item` yields a normal list; typing a second `-`, pressing Enter, moving the caret away, losing focus, switching to Markdown mode, or opening existing single-dash/multiline Setext documents immediately renders normal Setext headings.
- `Editor::display_map()`, `source_to_visual()` and `visual_to_source()` expose Rune's `DisplayMap` for source-to-visual coordinate translation.
- Presentation changes never mutate committed source bytes, undo history, dirty state or crash recovery timers. Mode switches request post-layout caret following via `TextHighlight::caret` and `Tx::read_highlights_after_layout_erased`.

## File transitions and multi-document ownership

`runic-app` owns a collection of `OpenDocument` instances (`Vec<OpenDocument>` plus `active: Option<DocId>`). Each open document owns an independent `runic-edit::Editor` (committed text, selection, caret, undo/redo history, parse cache and `SearchState`), a stable `DocId`, its saved UTF-8 snapshot/path/stamp (`Document`), and its tracked vertical scroll position. Only the active document's `Editor` is mounted in the Rune view tree; inactive editors remain intact in memory without intercepting input or rendering.

Dirty state compares actual bytes per document (`open_doc.doc.dirty(open_doc.editor.source())`) and caches the result per `(editor.revision(), doc.saved_gen())` so undoing back to the saved snapshot clears that tab's dot while repeated view renders stay $O(1)$. Tab items and explorer rows are memoized per item with `rune::memo` so tab switching and explorer drag hover rebuild only the changing chrome. Opening an already-open path (matched via canonicalized/absolute path) activates its existing tab instead of creating a duplicate. Failed reads preserve all open documents. Save and Save As target only the active document; Save As rejects destinations already owned by another open document. Closing a dirty tab, closing or switching workspaces, quitting, deleting entries, and moving non-empty folders present a centered modal `alertdialog` over the stationary mounted writing surface with safe default focus (`Save` for dirty tab close; `Cancel` for destructive or non-empty folder moves) and never discard data on focus loss. Closing the final tab enters a usable empty state (`active == None`).

Save writes a private, exclusively created sibling. Existing documents require the same inode, device, timestamp, owner, group, mode, link count and contents, plus write permission. Reject hard links, special bits, ACLs and extended attributes. Linux allows matching SELinux labels on both files. Recheck the pair after exchange. Custom labeling is never copied. Copy ordinary permission bits, sync the staged file and use rustix `renameat_with`. A new path requires `NOREPLACE`. `EXCHANGE` preserves a racing replacement under the staging name for a second comparison. Sync the directory before checking the displaced file and installed identity. Report the retained path on failure. Otherwise unlink the displaced version, sync the directory again and verify installed identity and bytes before updating the baseline.

## Search

`SearchState` lives inside each `Editor` with its own private query `TextEdit` and history, so every open tab retains independent search state across tab switches. `runic_edit::search::matches` computes non-overlapping ranges in committed source bytes using Unicode case folding (`unicase`) with original-boundary validation. Active matches are painted via Rune `TextHighlight` and scrolled into view via `Tx::read_highlights_after_layout_erased`. Closing search from the query input places the caret at the current match and follows it into view.

## Interrupted sessions

`runic-app` owns the per-document recovery lifecycle keyed by `DocId`. `EditorView::on_change` notifies `App::changed` on every content-changing edit (typing, paste, undo/redo and formatting commands) for the active `DocId`, scheduling an independent keyed wake with a 650 ms quiet period capped at 3 seconds from that document's first edit. `AppSpec.poll` flushes every due document's latest committed `editor.source()` synchronously—including inactive tabs—into its own exclusively locked `RMD1` `.draft` file under the private [recovery directory](platforms.md#native-application-directories). Each document's checkpoint is cleared independently on save, confirmed discard, tab close or undo back to clean. Startup scans all unlocked valid drafts so multiple interrupted documents can be recovered into independent tabs (`HistoryMode::Reset`) with original stamps preserved and without writing originals on startup.

## Workspace navigation

The app's `navigator.rs` owns a transient query field, previous focus, selection, results and one worker slot. The root handles shortcuts in Rune key preview before text input, with window capture for navigation when focus is absent. IME composition and explorer naming keep their own keys. The editor stays mounted behind a modal Rune palette with its own key preview. The preview contains plain Rune text, so it cannot edit a document, create an editor or schedule recovery.

An edit or case change invalidates visible hits immediately and sets the current job's cancellation flag. A separate keyed Rune wake replaces the pending deadline after 75 ms of quiet. Polling at 16 ms while a job runs never waits for unfinished work. A new search waits for the old worker to exit. Cancellation is cooperative between directory entries, candidates and files. A single read, sort or file match can delay the next query. Switching or closing a workspace invalidates the panel and job. Only uncancelled jobs return results and cache to the live panel.

`search.rs` has no Rune rendering dependency. It accepts immutable text snapshots keyed by relative path, tab ID and revision. The UI copies bounded open text on demand and shares unchanged snapshots across queries. The worker walks directories independently of the explorer and checks device, inode, size, modification and change timestamps before reusing disk text. It calls the existing literal matcher and never parses Markdown. [Resource limits](workspace.md#workspace-search) apply per session. Nothing is persisted.

Activation checks the current tab ID, revision and matched bytes, or reopens a closed file without following symlinks and checks its identity, timestamps and matched bytes. A stale buffer triggers another query. A missing or changed file yields an error before tab installation. The descriptor supplies the saved baseline and stamp. Normal tab activation and installation preserve ownership. Public `Editor::set_selection` and `follow_caret` reveal and scroll the source occurrence. Opening one file and laying out its editor remain synchronous. The existing save path performs its own independent conflict checks.

## Session and filesystem lifecycle (0.2.3)

The app owns a private JSON v1 snapshot per canonical workspace and a separate standalone snapshot under XDG state. The existing state.json selects the last workspace. Session fields are root identity, ordered absolute path bytes, active index, anchor and focus byte offsets, scroll offsets, expanded relative directories and explorer selection. Mode, theme and sidebar visibility still come from layered TOML. No text, search, undo or draft data goes into these snapshots. An exclusive lock on the stable per-session directory gives the first instance write ownership. Other instances can read an atomic snapshot. Flush changed metadata periodically, before workspace teardown and on normal exit using a synced sibling, rename and parent sync.

Resolve global settings, honor explicit CLI paths first, then load workspace settings and validate session paths against current disk files without following links. Bound aggregate loading and mount only the active editor. Validate both selection ends against the loaded UTF-8. Scan locked recovery slots separately. Explicit recovery reuses a matching clean slot with the draft's original baseline. Independent unsaved versions must survive collisions. Neither session loading nor recovery writes to document paths.

Use nonblocking inotify on Linux and CoreServices FSEvents on macOS. Watch the scanned directories and open file parents. A keyed Rune timer drains events, coalesces bursts and invalidates navigation work and disk cache. Reconcile the explorer and watches on structural changes. Treat overflow as lost knowledge and refresh. Closing or switching drops obsolete watches. Report degraded coverage and retain F5. Keep externally changed buffers visible until explicit reload of a clean tab. Dirty tabs retain the existing save conflict checks.

## Theme lifetime

The app resolves [two theme slots](themes.md) when applying configuration.
The view selects by effective override or Rune system appearance. This
keeps font discovery and parsing outside rendering. Editor-local overrides
take precedence over the supplied view theme. Text styles and palette
travel as data, independently of editor identity and Markdown snapshots.

The app resolves `themes::Effects` in the view from layered settings and
Rune's live motion, transparency and blur policy. The shell lands geometry
and colors immediately. Keyed surfaces opt into presence springs, and
Rune drives hover and press feedback without an application clock.
Reversing visibility updates the target immediately. The tab and explorer
memo keys include the effective animation flag. Menu material is resolved
outside those memos. Editor presentation keys and revision stay independent.
Only the desktop manifest requests Rune's layer effects.

## Settings and window ownership

The primary app requests a Rune `SharedWindowSpec` through `Tx::open_shared_window`.
The settings view has its own focus and layout. The shared app holds the selected
category, scope, error and open flag. Repeated requests focus the existing window.
The close callback clears the flag. The app reuses ConfigStore for writes,
keeps a separate Document baseline for each loaded TOML file and applies the
merged result only after successful persistence. The parser reads that exact
snapshot. Missing layers use exclusive creation. Existing layers use the same
conflict checks and recoverable exchange as documents. Machine-local state
retains its separate atomic replacement policy. Appearance slots for the
global preview are resolved outside rendering while the window is open.
Session restoration and recovery remain independent.

### Search allocation in 0.3.4

A Unicode fold that preserves one scalar of equal UTF-8 width preserves
byte offsets. In that case the literal matcher can scan the folded text
directly. At the first width change or multi-scalar expansion the matcher
materializes an offset table and rejects partial expansions. Before this
point the identity mapping is read only at UTF-8 boundaries. A query for
one s cannot select half of ß even though ss has the same byte length.
