# feat(app): add workspace search and fuzzy file navigation for v0.2.2

Local draft from `feat/workspace-search` into `main`. Base `dc47122` was current with successful GitHub push checks. No push or publication.

## Changes

Ctrl+P ranks filenames and workspace-relative paths. Ctrl+Shift+F finds literal occurrences in open buffers and on disk. A single cancellable worker keeps traversal and matching off the Rune thread. A 75 ms debounce, fresh directory walk and session-only text cache keep the implementation independent of explorer expansion and avoid an index. [Architecture](architecture.md#workspace-navigation) · [Limits and ranking](workspace.md#workspace-search)

Only acceptance opens a tab. Activation validates the current editor identity, revision and text or reopens the file without following links and checks metadata and bytes. Selection and post-layout following use the existing public editor API. The Rune pin, dependency graph, editor implementation and save and recovery formats are unchanged.

[Before, workspace tabs](images/tabs-light.png) · [Finder](images/finder-light.png) · [Content](images/search-dark.png) · [Compact](images/search-compact.png)

## Acceptance and evidence

- [x] Rank exact, partial, Unicode and nested duplicate filenames deterministically. Show matched characters and a read-only excerpt.
- [x] Search case-folded and exact text with multiple hits, including unsaved tabs. Skip unsupported, inaccessible, symlinked, oversized and invalid files. Indicate limits.
- [x] Cancel superseded work and reject stale results across query and workspace changes, modified buffers, moved paths and deleted files.
- [x] Reuse open tabs, reveal distant Markdown syntax and restore focus without changing history, dirty bytes or recovery scheduling. Keep Ctrl+F local.
- [x] Run `mise run fmt`, `check`, `integration`, `docs` and `package`. Workspace debug suite passed 87 tests including doctests, with three profiling cases ignored by default. The optimized workspace run passed all 90 including profiles. The independent host passed with its own lockfile. Verified the documented private Git tag v0.1.4 from Cargo's cache outside the checkout at `432d923`.
- [x] Headless Rune — inspected light, dark, compact, jump and both external PNGs and element trees. The jump focused the editor and selected bytes 24..33. Run `mise exec -- python scripts/navigation.py`.
- [x] Native Wayland — `scripts/navigation.py --native` saved the expected replacement in a disposable note. `scripts/native.py` passed save, real SIGKILL recovery and unavailable portal flows.
- [x] Verify SHA-256 `0578e9f867c211fb64c19c85471c42e15d0d49f81c550653d47642fdc689662a`, extract separately, compare executable and lockfile, check notice references for 274 packages and observe the extracted application attach buffers and commit Wayland surfaces.
- [ ] Run branch CI after authorization to push. Complete [physical keyboard and IME checks](manual-testing.md#workspace-navigation-in-022) and review notices before distribution.

## Performance and risks

On 5,000 generated notes, first / median repeat took 89.20 / 37.78 ms for content and 13.14 / 11.67 ms for files. Rapid simulated key frames took 0.56–0.70 ms. Peak search test RSS was 27,516 KiB. See [method, 100-file sample and exclusions](performance.md#workspace-search-in-022). Slow reads can delay cancellation. Opening and laying out an individual file remain synchronous.

Queries cover discoverable paths only. The 200-result, 2 MiB file and directory budgets can omit matches, with status indicators. Linux must allow openat2. Greedy filename scoring can miss a tighter later alignment. There is no live watcher.

Pinned Rune ab451bd scopes key previews to focused descendants. Window capture handles unfocused navigation. Post-layout following still takes a frame. Release builds without the tooling feature ignore snapshot and script arguments (references/rune/crates/rune/src/tooling/args.rs). The initial extracted headless attempt consequently required a compositor. The packaged binary was verified natively, and scripted captures used the debug build.
