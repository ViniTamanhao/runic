# Desktop smoke test

This is a human checklist. No boxes below were verified by physical input for v0.1.1. Record the commit, distro, desktop, Wayland or X11, portal backend, fonts, keyboard layout, IME, scaling and theme. Save expected and actual results and minimal steps for any failure. Use disposable files only.

Run `mise run build`. In a fresh shell prepare two instances with the same private state root.

```sh
export XDG_STATE_HOME="$(mktemp -d)"
printf '# Draft\r\n**café** 東京 مرحبا 👩🏽‍💻\r\n' > "$XDG_STATE_HOME/note.md"
target/debug/runic "$XDG_STATE_HOME/note.md" &
first=$!
target/debug/runic &
second=$!
```

- [ ] Type with physical keys, select backwards with Shift+arrows and drag across wrapped emphasis. Toggle Ctrl+E. Verify the same selection, visible caret and undo/redo. Repeat light, dark, reduced motion and high DPI.
- [ ] Navigate every command using the README shortcuts. Check visible focus, Tab order, accessible names and result counts with a screen reader. Record any unreachable controls.
- [ ] Copy marked text to another editor, paste multiline Unicode and CRLF back, and undo. Compare source bytes. Record clipboard-provider newline changes separately.
- [ ] With a real IME, start Japanese preedit over a selection, cancel, then commit and undo. Verify shortcuts do not interrupt composition. Check Arabic and Hebrew mixed with Latin, digits, emoji and missing-font fallback. Watch caret and selection direction.
- [ ] Use real Open and Save As portal dialogs. Cancel from Find and verify typing returns to the editor. Try a new name and an existing destination. Confirm no accidental overwrite. Test unavailable backend in a disposable session. Check dismissal and retry.
- [ ] Search for ** and a distant Unicode match. Check wrapping, highlight contrast and scrolling. Close Find and type at the current hit.
- [ ] Try the window-manager close control and Ctrl+Q with dirty text. Cancel each and check history, then discard on a disposable draft. Verify a clean close needs no consent.
- [ ] Start fresh instances if needed. Edit a named and untitled draft concurrently. Wait for two hidden .draft files under runic/recovery. Check modes with `ls -la`. Verify a third instance offers neither active record.
- [ ] Confirm the recorded process IDs still belong to the disposable editors before killing one with SIGKILL. Keep the other alive. Modify the named file externally. Relaunch in the same shell. Try Later, relaunch, Recover and Save. Verify external contents survive, Save As works and only the recovered draft disappears. Repeat for Untitled and Discard.
- [ ] Test a read-only file, symlink and hard link. Check originals after refusal. Keep any reported displaced copy until compared with the installed file. Exit all test instances before removing the private fixture.

Automated coverage lives in the Rust tests, scripts/smoke.py and scripts/native.py. [Rune findings](rune.md) distinguish application decisions from framework behavior.
