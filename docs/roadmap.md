# Roadmap

| Milestone | Outcome | Evidence for completion |
| --- | --- | --- |
| v0.0.1 | Technical foundation and Rune feasibility validation | Locked build, native window, editable sample, headless replay, source-preserving emphasis probe and documented limits. |
| v0.0.2 | Core editing capabilities and Markdown parsing | Source-mode highlighting, CommonMark byte ranges, multilingual editing and history tests, headless clipboard and composition checks, and larger document timing samples. |
| v0.0.3 | Hybrid Markdown rendering and visual foundations | Contextual marker colors, stable source coordinates, two palettes, wrapped drag and distant caret regressions, contrast checks and reduced-motion capture. |
| v0.1.0 | First usable standalone Markdown editor | Open, edit, save and reopen plain files on Linux. Handle unsaved changes, external modifications and write failures without silent data loss. Validate native workflows. |
| v0.1.1 | Pre-alpha stabilization | Locked interrupted drafts, save failure tests, contextual concealment probe, unchanged-source cache, native failure replay and Linux dependency inventory. |
| v0.1.2 | Editor engine consolidation | Self-contained `runic-edit::Editor` engine, pure `runic-markdown::format` commands & shortcuts, genuine contextual concealment via Rune `El::conceal` & `DisplayMap`, standalone `embed` example, `runic-app` refactored onto public API, 57 passing tests and Linux x86_64 release package. |
| v0.1.3 | Editing refinement | Genuine semantic formatting toggles (no delimiter accumulation across nested, multi-paragraph, mixed, task/list/blockquote/heading and repeated shortcuts), `Tx::key_repeat()` guard, **Live Preview** / **Markdown** user-facing mode terminology, 65 passing workspace tests, headless & native Wayland validation and Linux x86_64 release package. |

Next candidates after v0.1.3: complete the human [desktop checklist](manual-testing.md) (physical IME, clipboard, screen reader, X11), investigate incremental parsing/viewport-scoped layout for 1 MiB+ documents, and begin application-level capabilities (e.g. directory/workspace navigation or multi-document tabs) built cleanly on `runic-edit::Editor`.
