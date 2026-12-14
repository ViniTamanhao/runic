# Roadmap

| Milestone | Outcome | Evidence for completion |
| --- | --- | --- |
| v0.0.1 | Technical foundation and Rune feasibility validation | Locked build, native window, editable sample, headless replay, source-preserving emphasis probe and documented limits. |
| v0.0.2 | Core editing capabilities and Markdown parsing | Source-mode highlighting, CommonMark byte ranges, multilingual editing and history tests, headless clipboard and composition checks, and larger document timing samples. |
| v0.0.3 | Hybrid Markdown rendering and visual foundations | Contextual marker colors, stable source coordinates, two palettes, wrapped drag and distant caret regressions, contrast checks and reduced-motion capture. |
| v0.1.0 | First usable standalone Markdown editor | Open, edit, save and reopen plain files on Linux. Handle unsaved changes, external modifications and write failures without silent data loss. Validate native workflows. |
| v0.1.1 | Pre-alpha stabilization | Locked interrupted drafts, save failure tests, contextual concealment probe, unchanged-source cache, native failure replay and Linux dependency inventory. |

Keep v0.1.1 local and unpublished. Next, complete the [desktop checklist](manual-testing.md), investigate 1 MiB frame costs and slow storage, and review [distribution](distribution.md) with the maintainer. Revisit concealment only after the source navigation and viewport issues have a reliable solution.
