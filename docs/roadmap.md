# Roadmap

| Milestone | Outcome | Evidence for completion |
| --- | --- | --- |
| v0.0.1 | Technical foundation and Rune feasibility validation | Locked build, native window, editable sample, headless replay, source-preserving emphasis probe and documented limits. |
| v0.0.2 | Core editing capabilities and Markdown parsing | Select a parser using source-range fixtures. Test undo, redo, selection, paste, composition and navigation on multilingual text. Benchmark typing and parsing on large samples. |
| v0.0.3 | Hybrid Markdown rendering and visual foundations | Derive styles from parsed ranges. Test caret-local syntax reveal, line wrapping, hit testing, selection across delimiters, contrast and reduced motion. |
| v0.1.0 | First usable standalone Markdown editor | Open, edit, save and reopen plain files on Linux. Handle unsaved changes, external modifications and write failures without silent data loss. Validate native workflows. |

Only v0.0.1 is implemented. File ownership and reliable editing take priority over future integrations.
