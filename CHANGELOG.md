# Changelog

## 0.1.2 · Editor Engine Consolidation · experimental, unpublished

- Consolidated `runic-edit` into a self-contained, embeddable `Editor` engine owning committed document state, selection, undo/redo integration, parse cache, presentation mode, contextual concealment, formatting commands and search state.
- Refactored `runic-app` to consume `runic-edit::Editor` strictly through its public API without touching raw Rune `TextEdit` or parsing internals.
- Added pure CommonMark-aware formatting commands (`runic-markdown::format`) and default editor shortcuts: Ctrl+B (bold), Ctrl+I (italic), Ctrl+K (link), Ctrl+` (inline code), Ctrl+1–6 (headings) and Ctrl+Shift+X (task completion), each recorded as a single logical undo step.
- Moved Find's case-sensitivity shortcut from Ctrl+I to Alt+C to resolve the conflict with ToggleItalic.
- Delivered genuine contextual Markdown concealment in Hybrid mode via Rune's `El::conceal` and `DisplayMap`, removing inactive delimiters (`**`, `*`, `# `, `` ` ``, `[`/`](url)`, `> `, fenced code markers) from visual layout while revealing them on caret entry, selection or overlapping search matches.
- Added post-layout caret following on mode switches via `TextHighlight::caret` and `Tx::read_highlights_after_layout_erased`.
- Added standalone `runic-edit` embedding example (`mise run example`) and multi-instance isolation tests.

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
