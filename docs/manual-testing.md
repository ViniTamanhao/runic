# Desktop smoke test

This is a human checklist. Physical-input items below were not verified by human hands for v0.1.3 (automated headless and scripted Wayland results are recorded separately in [Rune findings](rune.md)). Record the commit, distro, desktop, Wayland or X11, portal backend, fonts, keyboard layout, IME, scaling and theme. Use disposable files only.

Run `mise run build`. In a fresh shell prepare two instances with the same private state root:

```sh
export XDG_STATE_HOME="$(mktemp -d)"
printf '# Draft\r\n**café** 東京 مرحبا 👩🏽‍💻\r\n' > "$XDG_STATE_HOME/note.md"
target/debug/runic "$XDG_STATE_HOME/note.md" &
first=$!
target/debug/runic &
second=$!
```

- [ ] **Contextual concealment & reveal**: In **Live Preview** mode, verify inactive `# `, `**`, `*`, `` ` ``, `[`/`](url)`, `> ` and fenced code markers take zero visual space. Move caret into each construct via arrows and mouse click; confirm delimiters reveal in teal and every byte is editable. Toggle `Ctrl+E` to **Markdown** and back; confirm selection, caret visibility and undo history survive.
- [ ] **Formatting shortcuts & repeated toggles**: Test `Ctrl+B`, `Ctrl+I`, `Ctrl+K`, `` Ctrl+` ``, `Ctrl+1`–`Ctrl+6` and `Ctrl+Shift+X` on selections, collapsed carets, nested bold+italic (`***hello***`), task items (`- [ ] Buy groceries`), multi-paragraph selections, mixed selections and inside code blocks (no-op). Press `Ctrl+I` and `Ctrl+B` repeatedly and hold them down; confirm delimiters never accumulate, each command undoes in one `Ctrl+Z` step, and no-op commands do not mark the document dirty.
- [ ] **Find & `Alt+C`**: Press `Ctrl+F`, search for `**` and a distant Unicode match. Verify concealed delimiters overlapped by matches reveal and highlight cleanly. Toggle Match case with `Alt+C` (confirm `Ctrl+I` no longer conflicts). Close Find with `Esc` and verify caret lands at the active match.
- [ ] **Standalone embedding example**: Run `mise run example`. Verify **Live Preview** / **Markdown** switching, formatting buttons and shortcuts, Find (`Ctrl+F` / `Alt+C`), and live revision/byte status updates without `runic-app`.
- [ ] **Clipboard & IME**: Copy concealed Markdown to another editor, paste multiline Unicode and CRLF back, and undo; compare raw source bytes. With a real IME, start Japanese preedit over a selection, press `Ctrl+B` (must not corrupt composition), commit and undo.
- [ ] **Dialogs, recovery & file safety**: Exercise real Open and Save As portals, unavailable portal dismissal, dirty Quit cancel/discard, SIGKILL crash recovery (`Recover`, `Later`, `Discard`), external modification conflict protection, read-only files, symlinks and hard links.

Automated coverage lives in the 65 workspace Rust tests, `scripts/smoke.py` and `scripts/native.py`.
