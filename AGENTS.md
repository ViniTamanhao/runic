# Engineering rules for Runic.md

- Activate the [Nix development shell](README.md#develop) with direnv or `nix develop`. Use `just --list` for recipes. Keep `flake.lock` and `rust-toolchain.toml` changes explicit and reviewed.
- Read [architecture](docs/architecture.md) and [contributing](docs/contributing.md). After the v0.0.1 bootstrap use descriptive topic branches, atomic Conventional Commits and focused PRs with test evidence and acceptance criteria. Never push without authorization.
- Inspect the pinned source in `references/rune` before using unfamiliar APIs. Initialize the submodule if missing. Never fabricate framework APIs or assume upstream HEAD matches. Prefer existing Rune primitives over custom implementations.
- Keep Rune source untouched. Reproduce framework limitations, record evidence and report them explicitly. Avoid speculative compatibility layers.
- Never silently upgrade Rune, development tools or dependencies. Follow [Rune integration](docs/rune.md), maintain matching Git pins and gitlink, commit the lockfile and review dependency changes.
- Keep Markdown semantics independent of the UI framework. Preserve source bytes and valid UTF-8 boundaries. Keep window and persistence policy out of runic-edit. Avoid unnecessary complexity, dependencies and abstractions.
- Write regression tests for editing behavior. Follow [design](docs/design.md) for syntax visibility and preserve selection and caret geometry across mode changes. Verify UI changes with Rune headless snapshots, element trees and relevant scripted interactions. Inspect the results. Distinguish native validation from headless results.
- Run `just fmt` and `just check` before handoff. Update docs when behavior, setup, boundaries or known limitations change. Report incomplete work, failed or skipped checks and technical limitations explicitly.
- Keep paths, disk baselines and destructive-action consent in runic-app. Commit a saved baseline only after durable installation. Preserve racing writes and test failures in isolated fixtures.
- Find ranges address committed source bytes. Keep query history separate and check offscreen navigation and focus in Runtime.
- Validate packages with `just package`, checksum verification and a separate extraction. Record native and headless evidence independently.

- Isolate XDG_STATE_HOME in replays. Keep drafts private and instance-locked, restore the saved baseline and never write originals on recovery. Test real termination separately from simulated restarts.
- Reuse Markdown metadata only on exact committed source equality. Recompute focus, selection, theme and search presentation from current state.
- Keep `runic-edit::Editor` self-contained and independent of `runic-app`. Hosts interact through the public API (`Editor`, `Command`, `Mode`, `HistoryMode`, `SearchState`) rather than raw Rune `TextEdit` internals.
- Keep formatting transformations pure in `runic-markdown::format`, record one logical Rune undo group per command, and never mutate document bytes or dirty state on presentation-only changes.
- Keep examples/external independently locked and free of runic-app and native dialogs. Match both root patch lists to the exact upstream manifest (currently empty). Run `just integration` and `just docs`, inspect both external trees and PNGs, and validate private Git pins outside the checkout.
- Count only committed byte mutations in revision. Use the view callback for interactive edits and compare revisions for direct calls. Keep host-specific Rune features in host manifests.
