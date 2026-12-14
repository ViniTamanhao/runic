# Desktop smoke test

This is a human checklist. Physical-input items below were not verified by human hands for v0.1.2 (automated headless and scripted Wayland results are recorded separately in [Rune findings](rune.md)). Record the commit, distro, desktop, Wayland or X11, portal backend, fonts, keyboard layout, IME, scaling and theme. Use disposable files only.

Run `mise run build`. In a fresh shell prepare two instances with the same private state root:

```sh
export XDG_STATE_HOME="$(mktemp -d)"
printf '# Draft\r\n**café** 東京 مرحبا 👩🏽‍💻\r\n' > "$XDG_STATE_HOME/note.md"
target/debug/runic "$XDG_STATE_HOME/note.md" &
first=$!
target/debug/runic &
second=$!
```

- [ ] **Contextual concealment & reveal**: In Hybrid mode, verify inactive `# `, `**`, `*`, `` ` ``, `[`/`](url)`, `> ` and fenced code markers take zero visual space. Move caret into each construct via arrows and mouse click; confirm delimiters reveal in teal and every byte is editable. Toggle `Ctrl+E` to Source and back; confirm selection, caret visibility and undo history survive.
- [ ] **Formatting shortcuts**: Test `Ctrl+B`, `Ctrl+I`, `Ctrl+K`, `` Ctrl+` ``, `Ctrl+1`–`Ctrl+6` and `Ctrl+Shift+X` on selections, collapsed carets, nested formatting, multiline selections and inside code blocks (no-op). Confirm each command undoes in one `Ctrl+Z` step and marks the document dirty.
- [ ] **Find & `Alt+C`**: Press `Ctrl+F`, search for `**` and a distant Unicode match. Verify concealed delimiters overlapped by matches reveal and highlight cleanly. Toggle Match case with `Alt+C` (confirm `Ctrl+I` no longer conflicts). Close Find with `Esc` and verify caret lands at the active match.
- [ ] **Standalone embedding example**: Run `mise run example`. Verify Hybrid/Source switching, formatting buttons and shortcuts, Find (`Ctrl+F` / `Alt+C`), and live revision/byte status updates without `runic-app`.
- [ ] **Clipboard & IME**: Copy concealed Markdown to another editor, paste multiline Unicode and CRLF back, and undo; compare raw source bytes. With a real IME, start Japanese preedit over a selection, press `Ctrl+B` (must not corrupt composition), commit and undo.
- [ ] **Dialogs, recovery & file safety**: Exercise real Open and Save As portals, unavailable portal dismissal, dirty Quit cancel/discard, SIGKILL crash recovery (`Recover`, `Later`, `Discard`), external modification conflict protection, read-only files, symlinks and hard links.

Automated coverage lives in the 57 workspace Rust tests, `scripts/smoke.py` and `scripts/native.py`.
