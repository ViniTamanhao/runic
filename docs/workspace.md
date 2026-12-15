# Workspace Foundation & File Explorer

Runic.md v0.2.0 introduces local-directory workspaces, a keyboard-accessible file explorer sidebar, and typed, versioned TOML configuration while keeping single-file standalone editing and the embeddable `runic-edit` engine independent.

## Engine and application boundaries

The dependency direction remains strictly `runic-app → runic-edit → runic-markdown`:

- **`runic-markdown`** remains pure CommonMark parsing and formatting with no UI or filesystem dependencies.
- **`runic-edit`** remains a self-contained, embeddable editor engine (`Editor`) with no knowledge of workspaces, directories, configuration files, or persistence policy. External hosts continue to embed `runic-edit` without depending on `runic-app`.
- **`runic-app`** exclusively owns workspace lifecycle (`workspace.rs`), typed TOML configuration and private XDG state (`config.rs`), active-document persistence (`document.rs`), crash recovery (`recovery.rs`), native directory/file dialogs, and the file explorer UI (`view.rs`).

## Workspace lifecycle and ownership

A workspace is an ordinary local filesystem directory—no database, index file, or proprietary project format is required.

- **Opening and switching**: Users open or switch workspaces through Rune's native directory dialog (`Tx::open_folder`, `Ctrl+Shift+O`, or sidebar controls), or by passing a directory path on the command line (`runic path/to/folder`). Opening a workspace validates that the target is an existing, readable directory and resolves its canonical root path.
- **Closing**: Users may close the active workspace (`Ctrl+Shift+W` or sidebar **Close**) and return to standalone single-file editing at any time.
- **Standalone preservation**: Launching `runic path/to/note.md` opens that file directly in standalone mode without altering the saved last-workspace pointer. Launching `runic` with no path argument attempts to reopen the last workspace recorded in private XDG state; if none is recorded, Runic starts in standalone mode.
- **Missing or inaccessible workspaces**: If the last workspace no longer exists or cannot be read on launch, or if a directory dialog selects an inaccessible path, Runic surfaces a clear non-fatal error banner and preserves valid application state (retaining the previous workspace on failed switch, or falling back to standalone mode on launch).
- **Unsaved changes and recovery**: Switching workspaces, closing a workspace, or opening another Markdown file from the explorer checks `doc.dirty(editor.source())`. When unsaved edits are pending, Runic requires explicit discard confirmation (`Cancel` / `Discard`) before replacing the active document or workspace. Crash recovery checkpoints remain active across both standalone and workspace sessions and are cleared only on successful save, undo back to clean, or confirmed discard.

## File explorer and filesystem safety

The left sidebar presents a hierarchical tree of the active workspace directory:

- **Visibility and filtering**:
  - `.runic` is always hidden.
  - Hidden entries (names starting with `.`) are hidden.
  - Symlinks are ignored and never traversed.
  - Only real directories and supported Markdown files (`.md`, `.markdown`, `.mdown`, ASCII case-insensitive) are listed.
- **Deterministic sorting**: Directories appear before files. Within each group, entries sort by case-insensitive name with an exact UTF-8 tie-breaker.
- **Refresh and external modifications**: Users can refresh the tree (`F5` or sidebar **Refresh**) to pick up external filesystem changes while preserving directory expand/collapse state for directories that still exist. Unreadable subdirectories are surfaced cleanly without aborting the rest of the scan.
- **Keyboard navigation**: When the explorer tree is focused, `Up`/`Down` moves selection, `Right` expands a directory or steps into its first child, `Left` collapses an expanded directory or moves to its parent, `Enter` toggles a directory or opens the selected Markdown file, `F2` starts inline rename, `Delete` requests confirmed deletion, and `Esc` returns focus to the editor. Explorer keys are scoped to explorer focus and never interfere with editor shortcuts, selection, or undo history.

### Safety guarantees for file operations

Every create, rename, move, and delete operation is validated against the canonical workspace root:

1. **Path confinement and symlink protection**: Every path segment is checked against empty names, NUL bytes, control characters, `.` and `..`, hidden names (starting with `.`), and `.runic`. Every ancestor component from the workspace root to the target is verified with `symlink_metadata` so symlinks cannot be traversed or used to escape the workspace.
2. **No silent overwrites**:
   - File creation uses exclusive creation (`O_CREAT | O_EXCL` via `OpenOptions::create_new(true)`).
   - Directory creation uses `fs::create_dir` (fails on collision).
   - Rename and move use Linux `renameat_with(..., RenameFlags::NOREPLACE)` so collisions fail cleanly instead of replacing an existing entry.
   - Moving a directory into itself or any descendant is rejected.
3. **Markdown extension enforcement**: New files without an extension default to `.md`. Files with unsupported extensions are rejected on create and rename.
4. **Explicit destructive confirmation**: Deleting a file or directory always requires explicit user confirmation before touching disk.
5. **Durability and error isolation**: Parent directories are synced after filesystem mutations. Any filesystem error (permission denied, collision, missing entry, invalid path) is surfaced in the error banner without corrupting the open editor buffer or workspace state.

## Active-document lifecycle

Runic v0.2.0 maintains **one active editor and document at a time** (tabs and multi-document buffers are deferred).

- Selecting a Markdown file in the explorer opens it through the same `Document::open` validation and unsaved-change protection used by standalone `Open`.
- Existing atomic-save (`renameat_with` `EXCHANGE` / `NOREPLACE`), inode/timestamp/content conflict detection, permission/link/xattr checks, and crash recovery remain unchanged.
- **Operations affecting the active document or an ancestor directory**:
  - **Rename / Move**: When the active document or any of its parent directories is renamed or moved inside the workspace, Runic updates `Document::path` to the new path while preserving the editor buffer, selection, undo history, saved baseline, and file stamp (same-filesystem rename preserves inode and metadata). If the buffer is dirty, crash recovery is rescheduled for the updated path.
  - **Delete**: When a confirmed delete removes the active document or an ancestor directory:
    - If the document is **clean**, it is closed and reset to an empty untitled document.
    - If the document has **unsaved edits**, Runic preserves the live editor text and detaches the document from the deleted path (`path = None`, `stamp = None`, `saved = ""`) so the user can save their work elsewhere via **Save As** without data loss.

## Configuration architecture

Runic uses typed, versioned TOML configuration files alongside private XDG state:

| Layer | Path | Purpose | Portability |
| --- | --- | --- | --- |
| Built-in defaults | Compiled into `runic-app` | Safe fallback values | Always available |
| Global config | `$XDG_CONFIG_HOME/runic/config.toml` (default `~/.config/runic/config.toml`) | User-wide preferences | Machine/user portable |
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

[editor]
mode = "live_preview" # "live_preview" | "markdown"

[explorer]
sidebar_visible = true # true | false
```

- `version = 1` is required in every `config.toml`.
- All other keys are optional; omitted keys inherit from the previous precedence layer.
- Workspace configuration stores only portable preferences—never credentials, absolute machine-specific paths, or recovery contents.
- **Persistence**: Changing a preference in standalone mode persists to global `config.toml`. Changing a preference while a workspace is open persists to `<workspace>/.runic/config.toml` (creating `.runic/` on demand), keeping workspace preferences independent of global preferences.
- **Failure safety**: Missing config files fall back cleanly to defaults. Malformed TOML, invalid values, unknown keys, or unsupported `version` numbers are rejected with a clear non-fatal diagnostic, fall back to the next valid layer, and are **never silently overwritten** by Runic.
- **Durable writes**: Config and state files are written atomically via temporary sibling file, `sync_all`, atomic `rename`, and parent directory sync.

## Known limitations and deferred functionality

- **Single active document**: One editor buffer is open at a time; tabs and split views belong to a later milestone.
- **Manual refresh**: External filesystem changes are reflected on explicit refresh (`F5` / **Refresh**) and after in-app operations; live OS filesystem watching (`inotify`) is deferred.
- **Scoped search**: Find (`Ctrl+F`) operates on the active document only; workspace-wide search and fuzzy file finding are deferred.
- **Deferred features**: Backlinks, wikilinks, graph views, plugins, sync providers, custom themes/animations, and mobile support are out of scope for v0.2.0.
