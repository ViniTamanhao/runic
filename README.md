# Runic.md

Runic follows system accessibility preferences. See [theme configuration](docs/themes.md), the [complete light theme](examples/light.toml) and [motion settings](docs/themes.md#motion-and-effects).

Runic.md is an experimental native Markdown workspace and editor. Open an ordinary local folder of Markdown notes or edit standalone single files in plain UTF-8 text with no account, database, or proprietary workspace format. **Live Preview** mode genuinely conceals inactive Markdown delimiters from visual layout and reveals them contextually as you edit. **Markdown** mode accents every recognized marker. Switch freely without changing undo history or the file.

**v0.3.4 candidate · early alpha.** Linux x86_64 on Wayland is the reference desktop. Apple Silicon macOS 13+ awaits physical testing. Windows coverage is limited to the editor engine. See [platform support](docs/platforms.md). Licensed under [MIT](LICENSE).

[![Light editing view](docs/images/runic-light.png)](docs/images/runic-light.png)
[![Dark Find view](docs/images/runic-dark.png)](docs/images/runic-dark.png)

Use the sidebar icon to show or hide **Files**. The folder icon opens the **File** menu for Open, Save and Save As. **Find file** and **Search text** work across the folder. **Find** in the toolbar searches the current tab. Use **+** beside the tabs to start a document. The split-circle **Theme** button at the right switches between warm paper and near-black. It updates workspace preferences when a folder is open and global preferences otherwise. See the [design guide](docs/design.md) and [roadmap](docs/roadmap.md).

See the [performance results](docs/performance.md) and [validation checklist](docs/manual-testing.md) before distribution. Large documents can still exceed a frame budget.

## Install and launch

For **Apple Silicon macOS**, verify the archive with `shasum -a 256 -c runic-0.3.4-macos-aarch64.tar.gz.sha256`. Follow the [bundle installation and signing notes](docs/distribution.md). The app is ad-hoc signed and lacks notarization.

For **Linux x86_64**, use a graphical desktop with Vulkan, Wayland, Fontconfig, xkbcommon, glibc, libgcc, session D-Bus and an XDG desktop portal with a file chooser backend. The build includes X11 support. Use the Ubuntu CI build for distribution. Local Nix builds depend on the Nix store.

From the directory containing the downloaded or locally built archive and checksum, run

```sh
sha256sum -c runic-0.3.4-linux-x86_64.tar.gz.sha256
tar -xzf runic-0.3.4-linux-x86_64.tar.gz
install -Dm755 runic-0.3.4-linux-x86_64/runic "$HOME/.local/bin/runic"
"$HOME/.local/bin/runic" runic-0.3.4-linux-x86_64/example.md
```

The following shortcuts and storage paths use Linux conventions. On macOS use ⌘ for primary commands, keep Ctrl for tab cycling and see [macOS storage locations](docs/platforms.md#native-application-directories).

Launch `runic` to restore your last workspace or standalone session, `runic notes.md` for standalone single-file editing, or `runic path/to/folder` to open a local workspace directory. Multiple Markdown documents stay open in a compact horizontal tab bar (`Ctrl+T` new tab, `Ctrl+W` close tab, `Ctrl+Tab` / `Ctrl+Shift+Tab` cycle tabs), each keeping independent undo history, selection, scroll position, Find state, and crash recovery. The dot beside a tab marks unsaved edits; closing a dirty tab offers **Save**, **Discard**, or **Cancel**, and workspace transitions or Quit protect every dirty tab.

## Settings

Use the sliders button, **File → Settings** or **Ctrl+,** (**Cmd+,** on macOS). Choose Global or Workspace, then select a category. Changes take effect as you edit. Reset a row to inherit its value or reset the category for this scope. The [configuration reference](docs/workspace.md#configuration-architecture) lists the available keys.

![Workspace writing preferences](docs/images/settings-editor.png)

## Workspaces, file explorer and configuration

Workspaces are ordinary local directories with a restrained, keyboard-accessible left sidebar (`Files` or `Ctrl+Shift+B`):

- Open, switch, or close workspaces (`Ctrl+Shift+O`, `Ctrl+Shift+W`) while keeping standalone single-file editing intact.
- Browse nested directories deterministically (directories before files; `.runic`, hidden entries, symlinks, and non-Markdown files are hidden).
- In a workspace, **Ctrl+N**, **+** or **New file** creates and opens `Untitled.md` or the next numbered name. Click a selected label to rename it. Enter commits and Escape cancels the rename. New folders start in rename mode. Right-click an entry to rename (`F2`), move or delete it with confirmation. The workspace name opens the same actions for the selection, along with Switch, Close and Refresh (`F5`).
- Configure appearance, editing mode, and sidebar visibility with versioned TOML (`version = 1`):
  - Global: `$XDG_CONFIG_HOME/runic/config.toml` (default `~/.config/runic/config.toml`)
  - Workspace: `<workspace>/.runic/config.toml` (portable preferences only)
  - Precedence: `Built-in defaults → Global configuration → Workspace configuration`
  - Machine-local state (`last_workspace`) is stored privately in `$XDG_STATE_HOME/runic/state.json`.
  - Malformed or unsupported config versions are reported and never silently overwritten.

See [workspace architecture](docs/workspace.md) for full safety guarantees and schema details.

## Navigate a workspace

Press **Ctrl+P** and type part of a filename or relative path. For example, `nvg` finds `Notes/Navigation.md` even inside a collapsed folder. Press **Ctrl+Shift+F** to search the text of Markdown files, including unsaved edits in open workspace tabs. Use **Alt+C** for case-sensitive matches. **Ctrl+F** still searches only the current tab.

Use ↑ and ↓ to preview, Enter to open the file or select the occurrence, and Esc to return. Search displays up to 200 results and reports skipped files. See [limits and ranking](docs/workspace.md#workspace-search) and [measurements](docs/performance.md#workspace-search-in-022).

[![Workspace search](docs/images/search-dark.png)](docs/images/search-dark.png)

## Sessions and disk changes

Runic remembers the tab order, active file, selections, scroll offsets and explorer state for each folder. On restart it reads current files from disk. Session metadata is private, unencrypted and local to `$XDG_STATE_HOME/runic/sessions`. Put the following in global config to start fresh. Recovery offers remain available.

```toml
version = 1

[session]
restore = false
```

Linux inotify or macOS FSEvents updates the explorer and search. **F5** retries a refresh. An exclamation mark flags a changed or missing file. For a clean tab, **Reload** reads the file again and resets undo. For unsaved work, use **Save As** with a new name. Keep backups and check [restoration limits](docs/workspace.md#session-restoration) before relying on a large session.

## Interrupted writing

After interruption, **Recover** (Ctrl+R) opens an interrupted draft in a tab as unsaved text, and **Recover All** restores every interrupted draft into independent tabs at once. **Later** (Esc) keeps drafts on disk for a future launch. **Discard** (Ctrl+Shift+D) deletes the offered draft. Recovery never writes the original. Save explicitly or use Save As with a new name if the file changed.

Runic stores plaintext copies of committed text and the saved baseline in `$XDG_STATE_HOME/runic/recovery` (default `~/.local/state/runic/recovery`), with one exclusively locked `.draft` file per dirty tab. These files are private to your user, unencrypted and potentially included in backups. Each dirty document schedules its own checkpoint after 650 ms idle or three seconds of continuous editing (including inactive tabs). Slow frames or storage can delay it. Recent edits and unfinished IME text may be lost. A successful save, undo back to clean, tab close or confirmed discard removes that document's checkpoint. Keep independent backups.

## Keyboard

| Action | Keys |
| --- | --- |
| New tab, Close tab, Next / Previous tab | Ctrl+T, Ctrl+W, Ctrl+Tab / Ctrl+Shift+Tab |
| Open, Save, Save As | Ctrl+O, Ctrl+S, Ctrl+Shift+S |
| Open Workspace, Close Workspace | Ctrl+Shift+O, Ctrl+Shift+W |
| Toggle file explorer sidebar, focus tree | Ctrl+Shift+B, F6 |
| Refresh workspace tree | F5 |
| Explorer navigation, open/toggle, rename, delete | Arrows, Enter, F2, Delete (when tree is focused) |
| Quit, discard at a pending prompt | Ctrl+Q, Ctrl+Shift+D |
| Find file, search workspace | Ctrl+P, Ctrl+Shift+F |
| Find, toggle case in Find | Ctrl+F, Alt+C |
| Next, previous | F3 or Ctrl+G, add Shift for previous. Enter and Shift+Enter also work in Find |
| Dismiss a prompt, error or Find | Esc |
| Switch Live Preview / Markdown | Ctrl+E |
| Light, dark | Ctrl+Shift+L, Ctrl+Shift+K |
| Toggle bold, italic, inline code | Ctrl+B, Ctrl+I, Ctrl+` |
| Insert or edit link | Ctrl+K |
| Set heading level 1–6 | Ctrl+1 through Ctrl+6 |
| Toggle task completion | Ctrl+Shift+X or click a rendered checkbox in Live Preview |
| Undo, redo | Ctrl+Z, Ctrl+Shift+Z |
| Select all, copy, cut, paste | Ctrl+A, Ctrl+C, Ctrl+X, Ctrl+V |
| Move, select, erase, insert LF | Arrows, Shift+arrows, Backspace or Delete, Enter |

Scroll with the wheel. Find uses literal, non-overlapping matches across source including markup, and reveals concealed delimiters overlapped by matches. It folds Unicode case by default without normalizing accents. Closing Find from the query places the caret at the current match.

## File safety and limitations

- Existing line endings, spaces, BOM and Unicode survive unchanged. New lines use LF. Invalid UTF-8, NUL bytes and nonregular files including symlinks are rejected.
- Save checks on-disk contents and identity at save time. Use Save As with a **new name** for conflicts, deleted files, hard links, read-only files and unsupported metadata. Check any reported recovery path before retrying. No autosave over originals.
- Use local filesystems with [atomic exchange, exclusive rename and directory sync](docs/platforms.md). Open descriptors held by other writers can continue writing an old inode. Avoid concurrent editing. See [storage decisions](docs/architecture.md).
- Large documents (~1 MiB) and dense results can still exceed a 60 Hz frame budget. Native clipboard, IME, assistive technology and portal interaction need manual coverage. See [Rune findings](docs/rune.md) and [manual checks](docs/manual-testing.md).

## Embed the editor

Use [runic-edit](crates/runic-edit) for Rune applications or
[runic-markdown](crates/runic-markdown) for pure source transformations.
The [external integration guide](docs/external-integration.md) covers Git dependencies and a two-document host. The current Rune pin needs no Cargo patches. Run `just external` to try it, `just integration` to test it and `just docs` for Rustdoc. Both APIs are experimental and registry publication remains disabled.

## Develop

Install Git and Nix with `nix-command` and `flakes` enabled. The development shell supports x86_64 and aarch64 on Linux and macOS. The first setup needs network access. Review [.envrc](.envrc) and [flake.nix](flake.nix) before activating the environment.

For automatic activation, install direnv and enable its shell hook. For Bash, add `eval "$(direnv hook bash)"` to `~/.bashrc`. For Zsh, add `eval "$(direnv hook zsh)"` to `~/.zshrc`. Restart the shell, enter the checkout and run `direnv allow`. The `use flake` directive loads the environment whenever you enter the project and direnv restores your previous environment when you leave. Review and allow changes to `.envrc` again.

Without direnv, run `nix develop` at the repository root for an interactive shell. For a single command, use `nix develop -c just check` after initializing Rune.

From the repository root in either environment, run

```sh
git submodule update --init references/rune
just --list
just check
just run
```

The shell provides Rust, Python 3.14, Just, Git, pkg-config and curl. On Linux it also supplies graphics libraries. A native window still needs a working desktop and graphics driver. Run Cargo, Python scripts and built executables directly in this shell.

| Task | Command |
| --- | --- |
| Build the workspace or open a file | `just build` or `just run notes.md` |
| Launch an isolated test workspace | `just sandbox` |
| Launch the standalone embedding host | `just example` |
| Format the workspace and external example | `just fmt` |
| Check pins, formatting, lint, build, tests and headless replay | `just check` |
| Test the independent host and build API docs | `just integration` then `just docs` |
| Build an optimized executable | `just release` |
| Package and verify the archive in `target/dist/` | `just package` then `just verify-package` |

See [contributing](docs/contributing.md) for dependency pins and [distribution](docs/distribution.md) before sharing a build. Further reading includes the [workspace](docs/workspace.md), [editor API](docs/editor-api.md), [architecture](docs/architecture.md), [design](docs/design.md), [vision](docs/vision.md), [roadmap](docs/roadmap.md) and [changelog](CHANGELOG.md).
