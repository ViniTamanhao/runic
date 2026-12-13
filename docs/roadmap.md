# Roadmap

| Milestone | Outcome | Evidence for completion |
| --- | --- | --- |
| v0.0.1 | Technical foundation and Rune feasibility validation | Locked build, native window, editable sample, headless replay, source-preserving emphasis probe and documented limits. |
| v0.0.2 | Core editing capabilities and Markdown parsing | Source-mode highlighting, CommonMark byte ranges, multilingual editing and history tests, headless clipboard and composition checks, and larger document timing samples. |
| v0.0.3 | Hybrid Markdown rendering and visual foundations | Derive styles from parsed ranges. Test caret-local syntax reveal, line wrapping, hit testing, selection across delimiters, contrast and reduced motion. |
| v0.1.0 | First usable standalone Markdown editor | Open, edit, save and reopen plain files on Linux. Handle unsaved changes, external modifications and write failures without silent data loss. Validate native workflows. |

Implemented through v0.0.2. Next, validate transformed source ranges and profile editing before adding hybrid presentation. File ownership and reliable editing take priority over future integrations.
