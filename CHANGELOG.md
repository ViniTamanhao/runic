# Changelog

## 0.3.4 · Stabilization candidate · unpublished

- Renamed product-facing application titles, Settings window, empty state, macOS `CFBundleDisplayName`, and current documentation from **Runic.md** to **Runic** while preserving executable names, crate names, bundle identifier (`md.runic.Runic`), and existing configuration/state/recovery paths.
- Fixed inline explorer renaming to cancel uncommitted edits on focus loss or outside clicks while executing clicked targets on the first click, cleared stale rename state across sidebar hide/workspace switches/external deletions, rendered inline rename seamlessly in place, and redesigned explorer rows with flat full-width hover, selection, and active-document highlights.
- Added native in-app explorer drag-and-drop (`DragPayload`) with subtle drag previews, 6-point drag threshold, edge auto-scroll, collapsed-folder hover expansion, filesystem-backed non-empty folder confirmation (including hidden and non-Markdown contents) shared with context-menu moves, and immediate pre-commit revalidation.
- Replaced the layout-shifting horizontal confirmation strip with a centered modal confirmation dialog (`alertdialog`) over the stationary writing surface with safe default focus (`Save` / `Cancel`), restrained destructive styling, focus trapping, Escape cancellation, and focus restoration.
- Suppressed premature Live Preview H2 heading styling while actively typing a lone `-` (and trailing space) to begin a list after a paragraph, while keeping `runic-markdown` CommonMark semantics and intentional Setext headings untouched.
- Refined the tab close `×` icon geometry (optically centered 9-point glyph inside the 26-point hit target) and added subtle 1-point theme-aware perimeter borders around quick-open, workspace search, and local Find palettes.
- Live Preview indents soft wraps on ordinary list lines, coalesces touching markers and reuses inherited quote styling. See [benchmarks and remaining latency](docs/performance.md).
- The explorer keeps long paths and inline rename usable at depth. AccessKit distinguishes toggles from actions, announces unsaved tabs and exposes folder expansion and selected results.
- Settings steps from the actual line height, clears stale state across close and workspace transitions, and protects configuration writes against comment-only changes, creation races and conflicting replacements. Newly created workspace config files are private.
- Added [desktop validation steps](docs/manual-testing.md). Physical accessibility, macOS and candidate CI remain release gates.

## 0.3.3 · Native settings and interaction refinement · unpublished

- Added a shared native Settings window with global and workspace scopes, live typography, appearance and per-category resets.
- Stabilized tab widths and aligned the filename, dirty dot and close control. Workspace navigation now opens over the mounted editor. Find and the picker use interruptible presence transitions.
- Added exclusive numbered note and folder creation and in-place explorer rename. Ctrl+T retains an unsaved draft.
- Live Preview replaces inactive unordered markers and task syntax with source-mapped glyphs. Clicking a checkbox toggles one source byte in one undo group. Glyph shapes depend on font fallback. List-only hanging indentation remains open.

## 0.3.2 · Motion and visual effects · unpublished

- Added interruptible shell transitions, hover springs and tab press feedback.
- Added hardware-aware menu blur and opaque fallbacks, with layered `appearance.motion` and `appearance.effects` settings.
- Added motion replays and frame timing probes. Rune remains at `e6de46ca13`.

## 0.3.1 · Theme architecture and editing performance · unpublished

- Added layered light and dark [theme files](docs/themes.md), runtime switching, keyboard reload and independent host styling.
- Pinned Rune `e6de46ca13` in both hosts and supplied ordered concealment ranges for the upstream display-map optimization.
- Reduced duplicate rich-text processing and marker allocations. Added a Rune-only editing probe to the [performance suite](docs/performance.md).

## 0.3.0 · Visual identity and design foundations · unpublished

- Updated Rune to `6e57ad774e` in both hosts. Retained the editor API and empty patch lists.
- Introduced warm light and near-black dark surfaces, orange syntax and caret accents, and a centered 17-point writing face with 28-point leading.
- Combined tabs and writing controls in one header. Added a File menu, workspace actions and right-click file operations. Menus support keyboard navigation and compact controls retain accessible names.
- Documented the [0.3.x milestones](docs/roadmap.md) and Git integration without SSH setup.

## 0.2.5 · Development and release cleanup · early-alpha, unpublished

- Moved development to a locked Nix shell with optional direnv activation and shared Just recipes for local and CI checks.
- Verify both desktop archives in CI and check the Linux loader for Nix store dependencies.
- Document NixOS Wayland replay results, pending physical Apple Silicon checks and the verified private Git consumer.

## 0.2.4 · Cross-Platform Foundations & Technical Hardening · early-alpha

- Upgraded Rune from `ab451bd` to `e53d2ef2f` (bidirectional line cursor fix, IME display mapping fix, empty `[patch.crates-io]` list, workspace lockfile reduced from 408 to 84 packages).
- Extracted narrow OS boundary (`crates/runic-app/src/platform.rs`) and implemented native macOS support alongside Linux: `F_FULLFSYNC` durability, `O_NOFOLLOW_ANY` symlink-free opens, `renameatx_np` (`RENAME_EXCL` / `RENAME_SWAP`) atomic saves, extended attribute / resource fork / `acl_get_fd_np` ACL safety, native CoreServices `FSEvents` watcher (zero new crates), `~/Library/Application Support/Runic/` storage directories, platform-aware `⌘`/`Ctrl` shortcuts and labels, `macos-standard-menus`, and Finder/Dock `.on_open_files` integration.
- Replaced Linux-only CI with cross-platform GitHub Actions (`ubuntu-24.04` desktop, `macos-15` Apple Silicon desktop + `.app` packaging, `windows-2025` engine validation, and scheduled/dispatch `macos-15-intel` / `ubuntu-24.04-arm` + release profiling).
- Extended `scripts/package.py` to build ad-hoc-signed macOS `Runic.app` bundles with `Info.plist` and added `scripts/verify_package.py` (`just verify-package`).
- Hardened partial-success explorer mutations (`create_file`, `create_dir`, `rename_entry`, `move_entry`, `delete_entry`) so post-mutation sync failures still reconcile workspace state and open-document paths while surfacing durability warnings.
- Optimized dense search concealment presentation in `runic-edit` (`O(M log H)` binary search: `profile_dense_markers` 27.11 ms → 0.91 ms, ~30× faster) and warm workspace content search in `runic-app` (reusing `statat` metadata on cache hits: `5000 target repeat` 244.40 ms → 32.48 ms, 7.5× faster).
- Added [docs/platforms.md](docs/platforms.md) and updated performance, distribution, and manual macOS testing documentation.

## 0.2.3 · Session restoration and early-alpha stabilization · unpublished

- Reopen named tabs in order with the active selection, scroll and explorer state. Each workspace has its own private session. Global `session.restore = false` disables automatic startup restoration.
- Recover a draft into its matching clean tab while retaining the saved baseline. Interrupted untitled notes still use independent checkpoints.
- Refresh local workspaces and search results on inotify events. Review a clean buffer before explicit reload. Dirty tabs warn and keep unsaved text.
- Restore window shortcuts after the last tab loses focus. Keep CLI file launches standalone.
- Linux x86_64 only. See [resource limits](docs/workspace.md#session-restoration), [performance](docs/performance.md) and the [desktop checklist](docs/manual-testing.md). No Rune, toolchain or dependency upgrade.

## 0.2.2 · Workspace Search & Fuzzy Navigation · early-alpha, unpublished

- Added Ctrl+P fuzzy file navigation and Ctrl+Shift+F literal workspace search with case control, path and line context, highlighted read-only previews and keyboard selection.
- Search uses a cancellable worker, bounded temporary snapshots and the latest committed text in open workspace tabs. Results report limits and skipped entries.
- Enter checks the selected source before reusing or opening a tab, selecting and revealing the match. Esc restores focus. Local Find and the editor API remain unchanged.
- Added isolated Runtime, filesystem, headless and native navigation checks and a reproducible workspace benchmark.

## 0.2.1 · Multi-Document Editing & Tabs · early-alpha, unpublished

- Replaced single-document ownership in `runic-app` with multi-document tabs (`OpenDocument` with stable `DocId`), each owning an independent `runic-edit::Editor`, saved baseline, dirty state, undo/redo history, selection/caret, scroll offset, Find state, and crash recovery slot while keeping inactive editors unmounted.
- Added a compact horizontal tab bar with horizontal overflow scrolling (`scroll_x` + edge fade), per-tab unsaved indicators, close buttons, `+` new-tab button, shortest-parent disambiguation for identical filenames in different directories, duplicate-file activation, adjacent-tab selection on close, and a usable empty state when the final tab is closed.
- Added conflict-free tab shortcuts (`Ctrl+T` / `Ctrl+N` new tab, `Ctrl+W` close active tab, `Ctrl+Tab` / `Ctrl+Shift+Tab` cycle tabs) while preserving all formatting, search, save, and workspace shortcuts (`Ctrl+Shift+W` close workspace).
- Added explicit **Save / Discard / Cancel** handling when closing dirty tabs, Save As rejection for paths already owned by another open tab, and multi-document dirty guards across workspace close, workspace switch, and application quit.
- Extended file explorer rename, move, and delete operations to synchronize every affected open document (remapping descendant paths on directory rename/move, closing clean deleted tabs, and preserving dirty deleted tabs as Untitled).
- Extended crash recovery (`recovery.rs`) to maintain independent per-`DocId` locked `RMD1` `.draft` checkpoints (including inactive dirty tabs), clean them up independently on save/discard/undo-to-clean, and recover multiple interrupted drafts on launch via **Recover** or **Recover All**.
- Added minimal `Editor::blur()` to `runic-edit` (independently tested) so multi-document hosts unmounting inactive editors cleanly clear model focus flags before tab switches.
- Added comprehensive multi-document regression tests across `runic-app` and `runic-edit` (83 passing workspace tests).

## 0.2.0 · Workspace Foundation & File Explorer · early-alpha, unpublished

- Introduced local-directory workspaces in `runic-app` (open, switch, close via native folder dialog or CLI directory argument, display workspace name, and reopen the last workspace on launch via private XDG state) while preserving standalone single-file editing and `runic-edit` engine independence.
- Consolidated the file explorer into v0.2.0 as a minimal, keyboard-accessible left sidebar (`Ctrl+Shift+B` to toggle, `F6` to focus, arrow/Enter/`F2`/`Delete`/`F5` navigation) with deterministic sorting (directories before files) and hiding of `.runic`, hidden entries, symlinks, and non-Markdown files.
- Added safe workspace file and directory creation, rename, move, and confirmed deletion with path confinement, symlink rejection, Linux `NOREPLACE` collision protection, and active-document synchronization (remapping paths on rename/move and preserving unsaved content as Untitled on delete).
- Added typed, versioned (`version = 1`) TOML configuration with `Built-in defaults → Global ($XDG_CONFIG_HOME/runic/config.toml) → Workspace (<workspace>/.runic/config.toml)` precedence, atomic durable writes, and safe handling of malformed or unsupported configs without overwriting user files.
- Added [docs/workspace.md](docs/workspace.md) and expanded regression tests covering workspace lifecycle, configuration precedence and failure handling, nested navigation, filesystem safety, active-document sync, and dirty transitions.

## 0.1.4 · External Engine Integration · experimental, pre-alpha

- Added a separately locked Rune application with independent editors, search and history, headless CI and a [Git integration guide](docs/external-integration.md).
- Added `EditorConfig::named` and applied editor theme overrides to Find. Hosts now select their own Rune features including fonts, decorations, X11 and dialogs.
- Fixed equal-byte revision increments, lingering syntax reveal after closing Find and nested read-only inspection of the parse cache. See [migration notes](docs/editor-api.md).
- Added library metadata, MIT notices and tested Rustdoc examples. Finalized the `v0.1.4` release tag and external Git consumer validation, concluding dedicated pre-alpha engine work before v0.2.0.

## 0.1.3 · Editing Refinement · experimental, unpublished

- Fixed Markdown formatting commands (`Ctrl+B`, `Ctrl+I`, `` Ctrl+` ``) to operate as genuine semantic toggles that never accumulate delimiters on repeated execution, including nested bold+italic (`***hello***`), multi-paragraph selections, mixed formatted/unformatted selections, overlapping delimiter selections, alternate `_`/`__` delimiters, and whitespace-only selections (safe no-op).
- Preserved structural block prefixes (task list checkboxes `- [ ]` / `- [x]`, bullet/ordered list markers, blockquotes `> `, ATX heading hashes) when applying inline formatting commands and links.
- Added a local CommonMark verification guard so wrapping transformations never emit unrecognized syntax that would accumulate delimiters on subsequent toggles.
- Ignored OS keyboard repeat events (`Tx::key_repeat()`) for formatting shortcuts in `runic-edit` so holding a shortcut does not spam undo history or repeatedly toggle formatting.
- Fixed CommonMark §6.1 inline code space-padding unwrap and autolink URL selection on `Ctrl+K`.
- Renamed user-facing editing mode labels from **Hybrid** / **Source** to **Live Preview** / **Markdown** across the main application, standalone embedding example, accessibility labels, documentation and screenshots (preserving internal `Mode::Hybrid` and `Mode::Source` identifiers).
- Expanded unit and Rune `Runtime` integration regression tests to 65 passing workspace tests, including mouse-drag selection over concealed formatted text and keyboard repeat handling.

## 0.1.2 · Editor Engine Consolidation · experimental, unpublished

- Consolidated `runic-edit` into a self-contained, embeddable `Editor` engine owning committed document state, selection, undo/redo integration, parse cache, presentation mode, contextual concealment, formatting commands and search state.
- Refactored `runic-app` to consume `runic-edit::Editor` strictly through its public API without touching raw Rune `TextEdit` or parsing internals.
- Added pure CommonMark-aware formatting commands (`runic-markdown::format`) and default editor shortcuts: Ctrl+B (bold), Ctrl+I (italic), Ctrl+K (link), Ctrl+` (inline code), Ctrl+1–6 (headings) and Ctrl+Shift+X (task completion), each recorded as a single logical undo step.
- Moved Find's case-sensitivity shortcut from Ctrl+I to Alt+C to resolve the conflict with ToggleItalic.
- Delivered genuine contextual Markdown concealment in Hybrid mode via Rune's `El::conceal` and `DisplayMap`, removing inactive delimiters (`**`, `*`, `# `, `` ` ``, `[`/`](url)`, `> `, fenced code markers) from visual layout while revealing them on caret entry, selection or overlapping search matches.
- Added post-layout caret following on mode switches via `TextHighlight::caret` and `Tx::read_highlights_after_layout_erased`.
- Added standalone `runic-edit` embedding example (`just example`) and multi-instance isolation tests.

## 0.1.1 · Pre-alpha stabilization · experimental, unpublished

- Offer private interrupted drafts for saved and untitled writing. Keep original conflict checks on recovery.
- Preserve displaced files through directory sync, compare SELinux labels and explain partial saves.
- Restore editing focus after dialogs and add native failure and interruption replays.
- Reuse unchanged Markdown metadata. Keep Hybrid markers visible after reproducing skipped source positions with concealment.
- Inventory Linux package notices and add a desktop checklist. License Runic under MIT and include LICENSE in the Linux archive.

## 0.1.0 · First usable editor · experimental, unpublished

- Replaced the sample startup with an empty document or a command-line file. Added native Open and Save As, atomic local saves, dirty tracking, discard prompts and conflict recovery.
- Added keyboard Find with Unicode-aware literal matching, source highlights, navigation and counts. Kept Hybrid and Source on one editing history with light and dark controls.
- Added Linux x86_64 packaging, checksums, scripted native save validation and a reusable editor guide.

## Earlier milestones

0.0.3 introduced contextual syntax and the two palettes. 0.0.2 established CommonMark ranges and source editing. 0.0.1 pinned Rune and verified native and headless startup.
