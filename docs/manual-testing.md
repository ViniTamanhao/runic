# Desktop smoke test

This is a human checklist. Physical-input checks remain open for v0.3.4 (automated headless and scripted Wayland results are recorded separately in [Rune findings](rune.md)). Record the commit, distro, desktop, Wayland or X11, portal backend, fonts, keyboard layout, IME, scaling and theme. Use disposable files only.

In a fresh [development shell](../README.md#develop), run `just build` and prepare two instances with the same private state root:

```sh
export XDG_STATE_HOME="$(mktemp -d)"
export XDG_CONFIG_HOME="$XDG_STATE_HOME/config"
printf '# Draft\r\n**café** 東京 مرحبا 👩🏽‍💻\r\n' > "$XDG_STATE_HOME/note.md"
target/debug/runic "$XDG_STATE_HOME/note.md" &
first=$!
target/debug/runic &
second=$!
```

- [ ] **Contextual concealment & reveal**: In **Live Preview** mode, verify inactive `# `, `**`, `*`, `` ` ``, `[`/`](url)`, `> ` and fenced code markers take zero visual space. Move caret into each construct via arrows and mouse click; confirm delimiters reveal in warm orange and every byte is editable. Toggle `Ctrl+E` to **Markdown** and back; confirm selection, caret visibility and undo history survive.
- [ ] **Formatting shortcuts & repeated toggles**: Test `Ctrl+B`, `Ctrl+I`, `Ctrl+K`, `` Ctrl+` ``, `Ctrl+1`–`Ctrl+6` and `Ctrl+Shift+X` on selections, collapsed carets, nested bold+italic (`***hello***`), task items (`- [ ] Buy groceries`), multi-paragraph selections, mixed selections and inside code blocks (no-op). Press `Ctrl+I` and `Ctrl+B` repeatedly and hold them down; confirm delimiters never accumulate, each command undoes in one `Ctrl+Z` step, and no-op commands do not mark the document dirty.
- [ ] **Find & `Alt+C`**: Press `Ctrl+F`, search for `**` and a distant Unicode match. Verify concealed delimiters overlapped by matches reveal and highlight cleanly. Toggle Match case with `Alt+C` (confirm `Ctrl+I` no longer conflicts). Close Find with `Esc` and verify caret lands at the active match.
- [ ] **Standalone embedding example**: Run `just example`. Verify **Live Preview** / **Markdown** switching, formatting buttons and shortcuts, Find (`Ctrl+F` / `Alt+C`), and live revision/byte status updates without `runic-app`.
- [ ] **Clipboard & IME**: Copy concealed Markdown to another editor, paste multiline Unicode and CRLF back, and undo; compare raw source bytes. With a real IME, start Japanese preedit over a selection, press `Ctrl+B` (must not corrupt composition), commit and undo.
- [ ] **Dialogs, recovery & file safety**: Exercise real Open and Save As portals, unavailable portal dismissal, dirty Quit cancel/discard, SIGKILL crash recovery (`Recover`, `Later`, `Discard`), external modification conflict protection, read-only files, symlinks and hard links.

- [ ] **Workspaces & file explorer (v0.2.0)**: Open a local folder via `Ctrl+Shift+O` (or `runic path/to/folder`), expand/collapse nested directories, open Markdown files by click and keyboard (`F6`, arrows, `Enter`), create a new file and folder, rename (`F2`), move to a subfolder and back to root, refresh (`F5`) after an external change, and delete with confirmation. Verify renaming/moving a dirty active file or its parent preserves edits and saves cleanly, and deleting a dirty active file keeps unsaved text as Untitled.
- [ ] **Configuration precedence (v0.2.0)**: Change theme/mode in standalone mode (writes `$XDG_CONFIG_HOME/runic/config.toml`), open Workspace A and switch theme (writes `<workspace>/.runic/config.toml`), switch to Workspace B (inherits global theme), switch back to Workspace A (restores workspace theme). Corrupt `.runic/config.toml` and verify Runic reports a non-fatal error without overwriting the file.
- [ ] **Multi-document editing & tabs (v0.2.1)**: Open multiple Markdown files from the explorer and `Ctrl+O`, create untitled tabs (`Ctrl+T` / `+`), and switch tabs (`Ctrl+Tab`, `Ctrl+Shift+Tab`, click). Verify each tab independently preserves unsaved edits, undo/redo history, selection, scroll offset, and Find query. Open two files with the same name in different subdirectories and confirm disambiguated tab labels; reopen an already-open file and verify its existing tab activates. Close a dirty tab (`Ctrl+W` / `×`) and test Save, Discard, and Cancel; close all tabs and verify the empty state. Rename/move a directory containing multiple open files and confirm all paths update; delete a directory containing clean and dirty open files and confirm clean tabs close while dirty tabs remain as Untitled. Attempt Save As onto another open tab's path and confirm rejection. Kill the app (`SIGKILL`) with multiple dirty tabs (including an inactive tab) and verify **Recover All** restores all drafts safely without overwriting originals.
- [ ] **External consumer** Run `just external`. Switch panes, select words, use Ctrl+B and Ctrl+J, and undo independently. Open Find in both panes, step through matches and verify focus returns to the correct document.

For 0.1.4, scripted Fedora 45 Wayland windows completed the external Find replay,
save, real SIGKILL and explicit recovery save, unavailable portal, cancelled quit
and discard. Runtime tests use in-memory clipboard and simulated IME. Headless
PNGs and element trees cover both hosts separately. These checks leave physical
input, real portal selection, screen readers, scaling and X11 unverified.

## Workspace navigation in 0.2.2

After `just build`, run `python scripts/navigation.py`. Inspect the finder, content, compact and jump PNGs and JSON trees under `target/smoke`. On Wayland run `python scripts/navigation.py --native`. Both use private temporary XDG locations and documents.

- [ ] Start without a workspace and try both shortcuts. Check the guidance and dismiss it. Open a workspace with duplicate filenames under collapsed folders. From the editor, local Find, explorer and empty tab state, use Ctrl+P, type a non-contiguous path, move with arrows and check Esc restores focus.
- [ ] Make an unsaved change in an inactive note and a similar one in an untitled tab. Use Ctrl+Shift+F, toggle Alt+C and check only workspace text appears. Navigate to the second distant match inside Markdown delimiters, check selection and focus, then undo the original edit.
- [ ] Type rapidly during scanning, switch folders with Ctrl+Shift+O, and verify no previous hits appear. Add, rename, move, delete and externally change files between queries. Replace a result with a symlink before Enter. Check refusal, limits, partial errors and no unexpected tabs or writes.
- [ ] Inspect long paths, high scaling, real IME composition and both themes, including 580 × 320 and stacked layouts. Check independent draft recovery after termination.

Automated local evidence for this revision includes light and dark headless trees and captures, a scripted Wayland finder → content search → second occurrence → replacement and explicit save, and the separate native save, SIGKILL recovery and portal-failure replays. Physical keyboard and IME checks remain manual.

## Native macOS Apple Silicon checklist (v0.3.4)

Switch macOS appearance while typing in system mode. Exercise the toolbar,
Command + Shift + L/K/J and Shift + F5 with a selection and an IME session.
Check Retina scaling, missing fonts, line wrapping, Find and keyboard traversal.


Automated macOS CI (`macos-15`, arm64) validates compilation, unit/Runtime tests, headless CPU-first rendering (`RUNE_CPU_FIRST=only`), external integration, and `Runic.app` bundle structure/codesign/lipo. Physical sign-off is pending. On an Apple Silicon Mac running macOS 13 or later, record the commit, archive digest, OS version, hardware and results for each check. Use a disposable account with XDG overrides unset to test default storage.

```sh
# In the directory containing the archive and checksum
shasum -a 256 -c runic-0.3.4-macos-aarch64.tar.gz.sha256
tar -xzf runic-0.3.4-macos-aarch64.tar.gz
# Open Runic.app via Finder (right-click -> Open, or System Settings -> Privacy & Security -> Open Anyway)
```

- [ ] **Bundle launch & Retina HiDPI**: Check Gatekeeper on first launch and verify Metal rendering on a Retina display. Verify crisp typography, window resize/minimize/zoom, system light/dark appearance switching, and standard macOS Application/Edit/Window menu bar (`macos-standard-menus`).
- [ ] **Finder & Dock integration**: Right-click a `.md` file in Finder → Open With → Runic, and drag a folder onto the Dock icon. Verify `.on_open_files` opens the file or workspace cleanly.
- [ ] **macOS keyboard conventions**: Verify `⌘N`/`⌘T`, `⌘O`, `⌘⇧O`, `⌘S`, `⌘⇧S`, `⌘W`, `⌘⇧W`, `⌘Q`, `⌘F`, `⌘P`, `⌘⇧F`, `⌘B`, `⌘I`, `⌘K`, ``⌘` ``, `⌘1`–`⌘6`, `⌘⇧X`, `⌘Z`/`⌘⇧Z`, `⌘C`/`⌘V`/`⌘X` execute once (no double execution with standard menus). Confirm `Ctrl+Tab` / `Ctrl+Shift+Tab` cycles tabs while `⌘+Tab` stays with macOS app switching. Verify empty-state hint shows `⌘T` and `⌘O`.
- [ ] **Native dialogs (`NSOpenPanel` / `NSSavePanel`)**: Test Open File, Open Folder, Save As, and cancel paths.
- [ ] **macOS filesystem safety (`APFS`)**: Test saving over an externally modified file (conflict warning, preserve external bytes and inspect any reported displaced file), saving a read-only file, symlink refusal, hard-link refusal, and extended attribute (`xattr -w com.example.test 1 note.md`) / extended ACL (`chmod +a ...`) refusal.
- [ ] **FSEvents watcher**: While a workspace is open, create/edit/rename/delete `.md` files from Terminal. Verify explorer updates, search cache invalidation, external-change banner, explicit reload on clean tabs, and dirty-tab preservation.
- [ ] **Native storage & crash recovery**: Confirm config writes to `~/Library/Application Support/Runic/config/config.toml` and state/sessions/recovery write to `~/Library/Application Support/Runic/state/`. Terminate with `kill -9` while dirty and verify crash recovery restores the draft without altering the original file.
- [ ] **Trackpad, clipboard & IME**: Verify smooth trackpad scrolling, mouse selection over concealed syntax, clipboard copy/paste with another macOS app (including CRLF), and Japanese/accented IME composition.

## Linux sessions and filesystem changes

Use an isolated XDG_CONFIG_HOME as well as XDG_STATE_HOME. After a debug build, run these separately to avoid competing for focus.

```sh
python scripts/session_capture.py
python scripts/session.py
python scripts/navigation.py --native
python scripts/native.py
```

The first replay creates two headless PNGs and trees under target/smoke. The second opens a note through the finder in a native window, quits, launches with no argument, changes the file externally, clicks Reload and verifies an explicit save. The final replay kills a real dirty child, checks the recovery offer headlessly and saves through a new native window. The portal test deliberately connects to an unavailable bus.

- [ ] In two folders, open multiple notes, select backward across accented text, scroll and expand different directories. Switch twice, quit and reopen. Check the active tab, order, scroll and selection. Verify explicit file launch and disabled restoration.
- [ ] Start two instances on the same folder. Quit the reader first. Kill the writer after editing a named and an untitled tab. Change the original before Recover All. Check for a single named tab, retained unsaved text, a blocked save and independent checkpoint cleanup.
- [ ] From a second program create, rename and remove files under a collapsed folder while searching. Replace a clean tab and reload. Repeat with dirty text. Remove and recreate the root, then press F5.
- [ ] Verify real key repeat and layout, portal selection, cross-app clipboard, IME preedit and commit, high and fractional scaling, screen reader announcements and focus after a conflict. Test X11 separately.

Automated Wayland replay and Runtime evidence leave all physical-input items open.

## Shell motion

- Toggle Files repeatedly, resize mid-transition and type immediately.
  Check the final wrap, caret, selection and scroll position.
- Close a menu during entry and reopen it. Verify keyboard focus and
  confirm a dirty close can be cancelled from its first frame.
- With a menu visible, toggle Reduce Transparency. Check solid paper.
  Toggle Reduce Motion while tabs and rows are mounted. Check hover,
  tab presses and Find again after restoring the preference.
- Compare both palettes and a custom theme with effects disabled. Check
  the system file chooser separately. Record compositor and refresh rate.

## Native settings and interaction checks

- [ ] Open Settings twice from the toolbar, application menu and Ctrl+, or Cmd+,. Check one window, keyboard traversal, screen reader labels, Escape and reopening.
- [ ] Compare a global theme with workspace writing overrides. Reset individual values and categories. Verify custom files byte for byte. Check reduced motion and reduced transparency separately.
- [ ] Create two notes and a folder. Rename by label, context menu and F2. Press Escape during editing, then try an existing target. Confirm dirty descendant paths after a folder rename.
- [ ] Inspect long filenames and click both edges of the close target at 1×, fractional and 2× scale. Reverse Find and quick-open during entry. Check focus and selection on dismissal.
- [ ] Click checked and unchecked tasks beside non-ASCII text. Undo, redo, copy and paste in both modes. Check glyph fallback with a custom font.

- [ ] Start inline rename (`F2` or click selected filename), type uncommitted text, and click another file, the editor, a tab, a toolbar button, and empty space. Confirm uncommitted changes cancel on focus loss and the clicked target activates on the first click.
- [ ] Drag a dirty file into a folder and back to the workspace root (**Files** header or empty tree space). Confirm edits, undo history, and path remapping survive. Drag an empty folder (moves immediately), a folder containing only a hidden dotfile or non-Markdown file (requires modal confirmation), and an invalid target (folder into itself/descendant — rejected). Test Escape mid-drag and hovering a collapsed folder to auto-expand.
- [ ] Trigger dirty tab close, dirty workspace close/switch, dirty Quit, Delete, and non-empty folder Move. Verify the modal dialog keeps the writing surface stationary, defaults to a safe action (`Save` or `Cancel`), traps `Tab`, cancels on `Escape`, and restores prior focus.
- [ ] Type `Testing phrase`, Enter, `-`, Space, `item` in Live Preview and verify the preceding line does not flash as H2; verify `--`, Enter after `-`, moving away, Markdown mode, and opening existing single-dash/multiline Setext documents still render as H2.

## 0.3.4 sign-off

1. Run `python scripts/visual_matrix.py` after a debug build. Compare
   `target/smoke/matrix` at 580, 700 and 1280 points and 1×, 1.5× and 2×.
   Repeat on both physical desktops with 32-point writing and code.
   Check wrapped tasks, right-to-left selections, a deep folder rename,
   a dirty tab and the close target. Change appearance during composition.
2. Enable full keyboard access and VoiceOver on macOS or Orca on Linux.
   Traverse forward and backward from the editor through the header, Files,
   Find, settings scopes and resets. Verify selected tab, dirty notice, folder
   expansion, current result, checked switches and confirmation actions.
   Press Escape during each transition. Confirm the destination receives the
   next keystroke. Check the raw task with the caret and Shift + primary + X.
3. On Apple Silicon, record Metal rendering and Retina scale. Open Settings
   twice with Command + comma, resize, change workspace, close with Command + W
   and reopen. Toggle Reduce Motion and Reduce Transparency while a menu is
   visible. Check opaque fallback and compare foreground and background CPU,
   GPU and memory in Activity Monitor after 30 seconds. Repeat on battery.
4. Follow the Apple Silicon checklist above on APFS with the extracted bundle,
   including Finder, menus, Gatekeeper and a forced exit with two dirty tabs.
   Repeat with an external write before recovery. Verify both originals before
   explicitly saving. Record the bundle hash and failures with screenshots.
