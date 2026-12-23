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
| v0.1.4 | External engine integration | Independent two-editor Rune workspace and lockfile, `EditorConfig::named` and host-controlled Rune features, committed-byte `revision()` contract, MIT crate metadata and tested Rustdoc examples, green workspace/external CI, private Git `v0.1.4` tag validation outside the checkout and Linux x86_64 release archive. |
| v0.2.0 | Workspace foundation & file explorer | Ordinary local-directory workspaces, hierarchical keyboard-accessible file explorer sidebar (consolidating the former v0.2.1 file explorer milestone), safe create/rename/move/delete with active-document sync, typed versioned TOML configuration (`defaults → global → workspace`), private XDG state for last workspace restoration, preserved standalone editing and engine independence. |
| v0.2.1 | Multi-document editing & tabs | Independent per-tab `runic-edit::Editor` ownership with stable `DocId`, horizontal overflow tab strip with disambiguated filenames and empty state, `Ctrl+T`/`Ctrl+W`/`Ctrl+Tab`/`Ctrl+Shift+Tab` shortcuts, Save/Discard/Cancel dirty tab closing, Save As open-tab collision rejection, multi-document workspace/quit guards, multi-document explorer rename/move/delete sync, and independent per-document crash recovery (`Recover All`). |
| v0.2.2 | Workspace search and fuzzy navigation | Ctrl+P file ranking, Ctrl+Shift+F literal matches in disk files and open buffers, read-only previews, validated jumps, cancellation and [resource measurements](performance.md#workspace-search-in-022). |
| v0.2.3 | Session restoration and stabilization | Private workspace sessions, coordinated recovery, live filesystem detection, explicit reload, tested distribution and updated baselines. |
| v0.2.4 | Cross-platform foundations & technical hardening | Upgraded Rune (`e53d2ef2f`, empty patch list), narrow `runic-app` OS boundary with native macOS support (`F_FULLFSYNC`, `renameatx_np`, `O_NOFOLLOW_ANY`, ACL/xattr safety, CoreServices FSEvents, `~/Library/Application Support/Runic`, `⌘` shortcuts, `macos-standard-menus`, `.on_open_files`), cross-platform CI (Linux, macOS Apple Silicon, Windows engine), native `Runic.app` packaging, partial-success explorer reconciliation, and ~30× dense-search / 7.5× warm workspace-search speedups. |
| v0.2.5 | Release cleanup | Pinned Nix development environment, shared Just workflows, native CI packaging and updated platform validation guidance. |

## Visual identity series

| Milestone | Scope | Acceptance |
| --- | --- | --- |
| v0.3.0 | Visual identity and design foundations | Inspect both palettes, responsive chrome, focus and editing baselines on the new Rune pin. |
| v0.3.1 | Theme architecture and customization | Define extension points and validate custom contrast and defaults across hosts. |
| v0.3.2 | Animations, transparency and blur | Validate Rune springs, interruption, reduced motion, opaque fallbacks and idle cost. |
| v0.3.3 | Native settings interface | Expose global and workspace preferences with clear precedence and safe persistence. |
| v0.3.4 | Visual stabilization, accessibility and performance | Audit keyboard traversal, screen readers, scaling and input latency across desktops. |

## Planned phases

| Series | Direction |
| --- | --- |
| v0.1.x | Editor foundation and pre-alpha stabilization through 0.1.4 |
| v0.2.x | Workspace experience and early alpha |
| v0.3.x | Visual identity and customization |
| v0.4.x | Third-party synchronization |
| v0.5.x | Public beta and stabilization |
| v1.0.0 | Stable application and mature editor API |

Physical desktop testing and large-document profiling remain open across phases.
Registry distribution and a stable API are separate future decisions.
