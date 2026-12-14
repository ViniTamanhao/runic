# feat(app): ship the first standalone Runic.md editor (v0.1.0)

Local draft for `feat/first-usable-editor` into `main`.

Replace the in-memory playground with a single-file Linux editor. Keep disk policy in the app, preserve the reusable field and parse original Markdown bytes. Use Rune portal callbacks, separate query history and highlight geometry. Stage sibling files and exchange only after verifying the previous snapshot. A new Save As destination must be unused.

## Review evidence

[Before](images/hybrid-light.png) · [Light](images/runic-light.png) · [Dark with Find](images/runic-dark.png) · [Performance](performance.md) · [Native and headless procedures](rune.md)

- [x] Open, edit, save and reopen UTF-8 without rewriting whitespace or line endings.
- [x] Reject external changes, unsupported text and unsafe replacements while retaining the live buffer.
- [x] Cancel or confirm a pending discard. Search delimiters and distant matches without altering document history.
- [x] Pass mise fmt, check, 32 debug and optimized tests, both smoke replays, native scripted Find and Save, packaging and isolated Wayland launch.
- [ ] Before public distribution review the project license and third-party notices. Manually exercise portal dialogs, physical clipboard, IME and window-manager close.

Limitations include synchronous file operations, full parsing during view rebuilds and validation on one desktop. No release, tag or push is part of this draft.
