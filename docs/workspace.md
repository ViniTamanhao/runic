# Workspaces, tabs and search

Runic supports local-directory workspaces, a keyboard-accessible file explorer sidebar, and typed, versioned TOML configuration while keeping single-file standalone editing and the embeddable `runic-edit` engine independent.

Paths below use Linux XDG defaults. See [platforms](platforms.md) for macOS Application Support directories and filesystem guarantees.

## Engine and application boundaries

The dependency direction remains strictly `runic-app → runic-edit → runic-markdown`:

- **`runic-markdown`** remains pure CommonMark parsing and formatting with no UI or filesystem dependencies.
- **`runic-edit`** remains a self-contained, embeddable editor engine (`Editor`) with no knowledge of workspaces, directories, configuration files, or persistence policy. External hosts continue to embed `runic-edit` without depending on `runic-app`.
- **`runic-app`** exclusively owns workspace lifecycle (`workspace.rs`), typed TOML configuration and private XDG state (`config.rs`), per-document persistence (`document.rs`), crash recovery (`recovery.rs`), native directory/file dialogs, workspace navigation (`search.rs` and `navigator.rs`), and the file explorer UI (`view.rs`).

## Workspace lifecycle and ownership

A workspace is an ordinary local filesystem directory—no database, index file, or proprietary project format is required.

- **Opening and switching**: Users open or switch workspaces through Rune's native directory dialog (`Tx::open_folder`, `Ctrl+Shift+O`, or sidebar controls), or by passing a directory path on the command line (`runic path/to/folder`). Opening a workspace validates that the target is an existing, readable directory and resolves its canonical root path.
- **Closing**: Users may close the active workspace (`Ctrl+Shift+W` or sidebar **Close**) and return to standalone single-file editing at any time.
- **Standalone preservation**: Launching `runic path/to/note.md` opens that file directly in standalone mode without altering the saved last-workspace pointer. Launching `runic` with no path argument attempts to reopen the last workspace recorded in private XDG state; if none is recorded, Runic starts in standalone mode.
- **Missing or inaccessible workspaces**: If the last workspace no longer exists or cannot be read on launch, or if a directory dialog selects an inaccessible path, Runic surfaces a clear non-fatal error banner and preserves valid application state (retaining the previous workspace on failed switch, or falling back to standalone mode on launch).
- **Unsaved changes and recovery** — Opening another note activates its existing tab or creates a new one. Only the untouched initial tab can be reused for a different file. Workspace close protects dirty tabs belonging to that folder. A workspace switch protects all dirty tabs. See [tab ownership](#multi-document-lifecycle-and-tabs) for the exact transitions.

## File explorer and filesystem safety

The left sidebar presents a hierarchical tree of the active workspace directory:

- **Visibility and filtering**:
  - `.runic` is always hidden.
  - Hidden entries (names starting with `.`) are hidden.
  - Symlinks are ignored and never traversed.
  - Only real directories and supported Markdown files (`.md`, `.markdown`, `.mdown`, ASCII case-insensitive) are listed.
- **Deterministic sorting**: Directories appear before files. Within each group, entries sort by case-insensitive name with an exact UTF-8 tie-breaker.
- **Refresh and external modifications**: Inotify refreshes the tree automatically. Users can also refresh the tree (`F5` or sidebar **Refresh**) to pick up external filesystem changes while preserving directory expand/collapse state for directories that still exist. Unreadable subdirectories are surfaced cleanly without aborting the rest of the scan.
- **Keyboard navigation**: When the explorer tree is focused, `Up`/`Down` moves selection, `Right` expands a directory or steps into its first child, `Left` collapses an expanded directory or moves to its parent, `Enter` toggles a directory or opens the selected Markdown file, `F2` starts inline rename, `Delete` requests confirmed deletion, and `Esc` returns focus to the editor. Except for F2, explorer keys are scoped to explorer focus and never interfere with editor shortcuts, selection, or undo history.

### Creating, renaming and moving

Ctrl+N or the tab plus button creates a workspace note in the selected folder, beside the selected file, or at the root. The first name is `Untitled.md`, followed by `Untitled 2.md` and so on. A folder starts as `Untitled Folder` and enters rename immediately. Escape retains the created folder. Ctrl+T always creates an unsaved tab. Outside a workspace Ctrl+N also creates an unsaved tab.

Click the selected label, choose Rename from the context menu or press F2. The filename becomes editable in place with the stem selected and the extension editable. Enter commits; Escape or clicking elsewhere cancels uncommitted changes while letting the clicked control, file, tab or editor act on the first click. Click the disclosure icon to toggle an already selected folder.

Hold and drag any file or folder past a 6-point movement threshold to move it into another folder or the workspace root (onto the **Files** header, empty tree space, or a root-level row). The scroll container supports edge auto-scroll during drags, and hovering a collapsed folder auto-expands it after 550 ms. Files and empty folders move immediately; moving a **non-empty folder** (checked against the filesystem, including hidden and non-Markdown contents) requires explicit modal confirmation naming source and destination. The keyboard-accessible **Move…** prompt routes through the exact same validation and confirmation policy. Escape, invalid destinations (self, descendants, current parent, collisions, symlinks, workspace root) and cancelled confirmations leave the filesystem unchanged. Source, destination and confirmation conditions are revalidated immediately before committing via `Workspace::move_entry`.

### Safety guarantees for file operations

Every create, rename, move, and delete operation is validated against the canonical workspace root:

1. **Path confinement and symlink protection**: Every path segment is checked against empty names, NUL bytes, control characters, `.` and `..`, hidden names (starting with `.`), and `.runic`. Every ancestor component from the workspace root to the target is verified with `symlink_metadata` so symlinks cannot be traversed or used to escape the workspace.
2. **No silent overwrites**:
   - File creation uses exclusive creation (`O_CREAT | O_EXCL` via `OpenOptions::create_new(true)`).
   - Directory creation uses `fs::create_dir` (fails on collision).
   - Rename and move use exclusive rename on both platforms so collisions fail cleanly instead of replacing an existing entry.
   - Moving a directory into itself or any descendant is rejected.
3. **Markdown extension enforcement**: New files without an extension default to `.md`. Files with unsupported extensions are rejected on create and rename.
4. **Explicit destructive confirmation**: Deleting a file or directory always requires explicit user confirmation before touching disk.
5. **Durability and error isolation**: Parent directories are synced after filesystem mutations. Any filesystem error (permission denied, collision, missing entry, invalid path) is surfaced in the error banner without corrupting the open editor buffer or workspace state.

## Multi-document lifecycle and tabs

The horizontal tab bar represents independent open documents owned by `runic-app`.

- **Per-document ownership**: Each open tab owns a stable `DocId`, an independent `runic-edit::Editor` (committed source, undo/redo history, selection, caret, parse cache and Find state), its filesystem path and saved baseline (`Document`), tracked scroll position, and independent crash recovery slot.
- **Tab switching**: Switching tabs (`Ctrl+Tab` / `Ctrl+Shift+Tab` or clicking a tab) mounts the target `Editor`, restores its scroll offset and focuses it without reconstructing the editor, losing history, or discarding unsaved edits. Inactive editors are unmounted so they do not intercept input or perform rendering work.
- **Duplicate prevention and disambiguation**: Opening a file already open in another tab (via the explorer or native Open dialog) activates its existing tab instead of opening a duplicate. When open tabs share the same filename in different directories, Runic appends the shortest distinguishing parent directory suffix.
- **Tab overflow and empty state**: The tab strip scrolls horizontally with wheel support and edge fades, automatically scrolling the active tab into view. Closing a tab selects an adjacent tab; closing the final tab leaves a usable empty state with quick actions and active shortcuts.
- **Data integrity and transitions**:
  - **Save / Save As** targets only the active document. Save As rejects destinations already owned by another open tab.
  - **Closing a dirty tab** (`Ctrl+W` or tab `×`) activates the tab and prompts for **Save**, **Discard**, or **Cancel**.
  - **Closing a workspace** (`Ctrl+Shift+W`) inspects every open workspace-owned document; if any are dirty, Runic requires confirmation before discarding and leaves standalone/untitled tabs open.
  - **Switching workspaces** (`Ctrl+Shift+O`) inspects all dirty open documents and validates the target directory before closing existing tabs; cancelled or failed transitions preserve every open document.
  - **Quitting** (`Ctrl+Q` or window close) inspects all open documents and defers exit if any tab has unsaved changes.
- **Operations affecting open documents or ancestor directories**:
  - **Rename / Move**: When a file or directory is renamed or moved inside the workspace, Runic updates `Document::path` on **every** affected open document while preserving each editor's buffer, selection, undo history, saved baseline, and file stamp, rescheduling recovery for any affected dirty document.
  - **Delete**: When a confirmed delete removes a file or ancestor directory:
    - Affected **clean** documents are closed automatically.
    - Affected **dirty** documents keep their live editor text and history as untitled documents (`path = None`, `stamp = None`, `saved = ""`) so the user can save them elsewhere via **Save As** without data loss.
  - **Failure isolation**: Failed create, rename, move, or delete operations leave all open documents untouched and consistent.

### Multi-document crash recovery

- Each dirty document maintains its own exclusively locked `RMD1` `.draft` checkpoint under private `$XDG_STATE_HOME/runic/recovery/`, keyed by its stable `DocId`.
- Recovery timers continue running for inactive dirty tabs and flush synchronously during `App::poll`.
- Checkpoints are removed independently on save, confirmed discard, tab close, or undo back to clean.
- On launch, Runic claims all unlocked valid drafts so multiple interrupted documents can be recovered into independent tabs (individually or via **Recover All**) with original saved baselines and external-modification checks intact, without ever overwriting originals on disk.
- Recovering a path already mounted by restoration replaces its clean editor in place. A second conflicting draft for a dirty path opens as Untitled to keep both versions. Use Save As to preserve it separately.

## Session restoration

With no argument the global setting controls whether Runic reads the last-workspace pointer. An explicit directory opens that workspace and applies its preferences, including any session override. An explicit file starts standalone with just that file and leaves the last-workspace pointer alone. Closing a workspace retains standalone tabs. Switching saves the departing session before replacing tabs. Disabled sessions skip tab metadata reads and writes. The last-workspace pointer is independent and still records explicit folder changes.

Each session lives under `$XDG_STATE_HOME/runic/sessions/{standalone,workspace-<crc32>}/session.json`. The CRC names a directory. The full canonical root bytes must match before use. A mismatch, malformed JSON or unknown version disables writes for that session and reports a diagnostic. With Runic closed, move a damaged file aside to start fresh. The first writer locks the directory. Concurrent readers see an atomic snapshot and cannot update it until reopened. The shared last-workspace pointer follows the last successful atomic update.

JSON v1 contains `root`, `tabs` (path bytes, anchor, focus and two scroll coordinates), `active` (index), `expanded` and `selected` (relative explorer paths). Files are 0600 inside 0700 session directories. Runic checks for changed metadata every second and flushes on normal quit and workspace transitions. Abrupt termination can lose recent positions. Recovery has separate timers and locks.

Only named files reopen, including files outside the folder opened in that session. Runic skips invalid, duplicate, missing, linked, inaccessible, binary or over-budget paths and reports the count. A later snapshot reflects the surviving tabs. Limits are 4 MiB of JSON, 256 restored files and 32 MiB of combined source. Opening and reading are synchronous, so slow storage or a large active document can delay display. Selection ends must both be valid UTF-8 boundaries. Invalid positions reset to the start. A valid numeric offset can refer to different text after an external edit. History, search and unsaved text are absent from the snapshot.

## Filesystem events

Linux inotify or macOS FSEvents covers the scanned directories and open file parents. A 150 ms wake drains a bounded batch, coalescing changes over at least 120 ms. Content events check affected buffers. Structural changes and queue overflow rebuild the tree and watches and check all open files. The current search is cancelled, its disk cache cleared and the query scheduled again. Open buffers continue to take precedence. No idle directory traversal runs.

An external move leaves the old tab at its original path. Runic never guesses the destination. Reload is explicit, resets history and revalidates positions. Failed reload preserves the editor. Unsaved changes block reload and ordinary save retains the baseline comparison. Use F5 after watch exhaustion, inaccessible subtrees or restoring a missing root. Kernel notifications can miss remote or memory-mapped writes and changes during initial enumeration. This is a local-filesystem feature and supplies no cross-process edit lock.

## Workspace search

**Ctrl+P** lists Markdown files. Type an ordered subsequence of a filename or path. Matching lowercases Unicode scalars and greedily takes the first available character for each query character. Exact filenames come first, then basename subsequences, then relative path subsequences. Ties prefer fewer skipped UTF-8 bytes, earlier starts, shorter candidates and finally the exact relative path in Rust path order. The empty query uses path order. Matching does not normalize accents or try every possible alignment.

**Ctrl+Shift+F** finds literal, non-overlapping occurrences in path and source order. Search uses the same Unicode folding and original byte boundaries as local Find. **Alt+C** or **Match case** toggles exact matching. Type a single line of up to 256 UTF-8 bytes. An empty text query waits for input. ↑ and ↓ move through the bounded list. Enter opens the selected file or selects the occurrence. Esc restores the previous focus. Without a workspace the shortcut explains how to open one.

Each query discovers files again, regardless of explorer expansion or refresh. The worker validates names, skips hidden paths, symlinks and unsupported extensions, and opens descriptors with macOS `O_NOFOLLOW_ANY` or Linux `openat2` and `RESOLVE_NO_SYMLINKS` (Linux 5.6+ with that syscall permitted). An inaccessible root yields a skipped entry. A file must still be discoverable in the workspace. Open tabs override disk text even when clean. Untitled, externally removed and outside-workspace notes are excluded. New disk text becomes searchable in a closed file on the next query. Filesystem events also invalidate an open query.

| Resource | Behavior |
| --- | --- |
| Discovery | Up to 64 directory levels including the root, 50,000 Markdown paths and 8 MiB of relative path bytes. A scan warning means only a subset was considered. Directory enumeration order can affect that subset. |
| Text | Up to 2 MiB per file, 32 MiB of open text snapshots and a separate 32 MiB cache budget for disk text and estimated entry costs. Over-budget open buffers are skipped without falling back to disk. Unreadable, invalid UTF-8, NUL-containing disk files and oversized files count as skipped. |
| Results | Up to 200 occurrences or top-ranked file candidates, with a limit indicator. Invalid candidates can reduce the displayed count. Narrow the query to see more. Counts describe the visited subset. |
| Preview | First 1,024 bytes for files. For occurrences, up to 40 bytes before and 840 after the match, shortened at UTF-8 boundaries and preceding line breaks. Snippets include up to 16 bytes before and 64 after. Longer text and paths may fade at the edge. |

## Configuration architecture

Runic uses typed, versioned TOML configuration files alongside private XDG state:

| Layer | Path | Purpose | Portability |
| --- | --- | --- | --- |
| Built-in defaults | Compiled into `runic-app` | Safe fallback values | Always available |
| Global config | `$XDG_CONFIG_HOME/runic/config.toml` (default `~/.config/runic/config.toml`) | User-wide preferences | Machine/user portable |
| Theme slots | `light.toml` and `dark.toml` beside each config | [Appearance overrides](themes.md) | Portable |
| Workspace config | `<workspace>/.runic/config.toml` | Per-workspace overrides | Portable; safe to commit |
| Private XDG state | `$XDG_STATE_HOME/runic/state.json` (default `~/.local/state/runic/state.json`, `0o600` in `0o700` dir) | Machine-local state (`last_workspace`) | Machine-local, never in workspace |
| Recovery drafts | `$XDG_STATE_HOME/runic/recovery/*.draft` | Interrupted-session checkpoints | Machine-local, never in workspace |

### Precedence

Configuration merges in order, with later layers overriding earlier ones for fields they specify:

```text
Built-in defaults → Global configuration → Workspace configuration
```

### Schema (version 1)

```toml
version = 1

[appearance]
theme = "system" # "system" | "light" | "dark"
motion = true
effects = true
custom_themes = true
transparency = true
blur = true

[editor]
mode = "live_preview" # "live_preview" | "markdown"
# Optional overrides of the resolved theme
monospace = false # false selects sans, true selects the code family
writing_size = 17 # 12–32
mono_size = 17 # 10–32
writing_height = 28 # 16–64
width = 756 # 320–1600
gutter = 32 # 8–48

[explorer]
sidebar_visible = true # true | false

[session]
restore = true # tab and position restoration
reopen_workspace = true # global startup choice, defaults to restore
```

- `version = 1` is required in every `config.toml`.
- All other keys are optional; omitted keys inherit from the previous precedence layer.
- Workspace configuration stores only portable preferences—never credentials, absolute machine-specific paths, or recovery contents.
- Settings writes to the selected scope. Toolbar and mode shortcuts write to the workspace when one is open and otherwise to the global file. Reset removes keys in that scope. Writes serialize the typed layer, so comments and whitespace in config.toml may change. Theme files remain untouched.
- Startup checks the global `reopen_workspace` before reading a workspace. Turning it off while leaving `restore` on reopens the standalone session. An explicit CLI path still wins.
- **Failure safety**: Missing config files fall back cleanly to defaults. Malformed TOML, invalid values, unknown keys, or unsupported `version` numbers are rejected with a clear non-fatal diagnostic, fall back to the next valid layer, and are **never silently overwritten** by Runic.
- **Durable writes**: Both paths sync the new sibling and its parent directory. State uses atomic rename. Config uses exclusive creation (0600) or checked exchange preserving existing permissions. A changed identity or even a comment-only edit since load blocks replacement. Reopen the workspace or restart for global changes. If a writer wins during exchange, inspect the retained sibling named in the error. Successful preference writes serialize typed values and do not preserve prior comments.

## Known limitations and deferred functionality

- **Split views**: Single-pane tab editing only; split panes and multiple editor windows are out of scope for v0.3.4.
- **Deferred features**: Backlinks, wikilinks, graph views, plugins, sync providers, and mobile support are out of scope for v0.3.4.
