# Architecture

One Cargo workspace shares tool versions, the dependency graph and Rune's root patches. The allowed local dependency direction is `runic-app → runic-edit → runic-markdown`.

| Crate | Responsibility | Boundary |
| --- | --- | --- |
| runic-app | Linux entry point, sample buffer, chrome, scroll viewport and runtime integration tests | Owns the window and binds editing state. Keep Markdown interpretation out. |
| runic-edit | Reusable Rune field, typography, Return behavior and mapping source ranges to visual spans | No app state, storage, window creation or document navigation. |
| runic-markdown | Compute UTF-8 byte ranges from borrowed source | No Rune types, typography, events or file access. Currently dependency-free. |

The two UI crates depend on Rune's facade. The reusable field currently requires Rune. Only the Markdown logic is toolkit-independent. Rune's `TextEdit` is the single source of text and selection state. The app passes it to the field and supplies mutable access through `on_edit`. The view recomputes decorations from the current string, so toggling focus never requires serializing rich text back into Markdown.

The linear scan and per-view allocations suit a small probe. Measure large-document edits before adopting caching, a second buffer or a different text structure. Keep parser ranges in source coordinates so display transforms stay at the UI boundary.

Cargo uses the Git dependency. The submodule provides the matching source and pin checker. Debug symbols are disabled in the dev profile to reduce build size. Use `CARGO_PROFILE_DEV_DEBUG=1` when debugging.
