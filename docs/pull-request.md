# feat(app): restore sessions and stabilize Linux editing for v0.2.3

Local draft for `feat/early-alpha-stabilization` into `main`. Base ea7c216 was current with [successful v0.2.2 CI](https://github.com/ViniTamanhao/runic/actions/runs/49650669063). [Release notes](../CHANGELOG.md) · [Architecture](architecture.md#session-and-filesystem-lifecycle-023) · [Limits](workspace.md#session-restoration)

## Changes and tradeoffs

Keep all filesystem responsibilities in runic-app. Lock a private directory per session and atomically replace versioned metadata. Load bounded current disk files synchronously, mount one editor and offer recovery separately. Accepting a draft reuses a matching clean tab and restores its original saved baseline. The global restore switch leaves recovery available. No engine API, Rune pin, toolchain or third-party version changes.

Use existing rustix inotify on a 150 ms keyed wake. Coalesce bursts and invalidate search work. Structural reconciliation still scans the tree synchronously. Preserve every changed editor until an explicit clean reload or a user-directed file action. F5 retries failed watches. Route shell shortcuts when no descendant has focus.

[Before interruption](images/session-before.png) · [After recovering against a modified original](images/session-conflict.png)

## Acceptance and evidence

- [x] Reopen independent workspaces with ordered unique tabs, active file, reversed UTF-8 selection, 213-point scroll offset and valid expanded directories. Reject malformed metadata, unsafe paths and stale offsets. A concurrent reader cannot overwrite the writer.
- [x] Recover an interrupted named and untitled buffer together without duplicating a restored path. Keep the changed original intact. Save conflicts retain live edits. Checkpoints clean up independently.
- [x] Observe real inotify creation, modification bursts, moves and deletion. Refresh active search, handle a disappearing root, retry with F5, switch and close without stale events. Require explicit reload for clean tabs and withhold it from dirty tabs.
- [x] Run mise fmt, check, integration, docs and package tasks. Both debug and optimized workspace runs passed 93 tests including doctests. Run five ignored profiling cases separately. Verify both lockfiles, the isolated consumer and the documented v0.1.4 private Git pin outside the checkout from Cargo cache at 432d923e.
- [x] Inspect Rune headless PNGs and trees for editing, Find, embed, both external views, navigation, recovery and conflict. The recovered selection stayed at byte 13. The distant workspace jump selected bytes 24..33 and focused the editor.
- [x] Script Wayland restart, external modification, reload, navigation, explicit save, real SIGKILL and recovery. Unavailable-portal replay missed Dismiss and then Discard on two attempts. Final replay passed after increasing the intervals between actions.
- [x] Verify SHA-256 `a6bf7dbb269c4dd794d2240a5bcbe1ffeaa2141e4060db27c364189c696c0dfc`. Extract separately, compare binary, lockfile and changelog, check 274 dependency notice entries and observe native startup.
- [ ] Run branch CI following push authorization. Complete the [physical desktop checklist](manual-testing.md#sessions-and-filesystem-changes-in-023), including successful portal selection, IME, clipboard, accessibility and scaling. Review attribution before redistribution.

## Readiness

Ready for early-alpha review. Hold release pending the open checks. A 100-tab warm session loaded in 2.93 ms before layout. Across 5,000 notes, content first / repeat took 96.20 / 41.13 ms versus 89.20 / 37.78 previously. The finder took 18.08 / 14.10 versus 13.14 / 11.67 ms. See [measurements](performance.md) for memory, variance and methods.

Rune ab451bd took 686 ms to mount a bare 1 MiB field. Full editor mount took 1.42 s and editing remains above frame budget. Caret following still needs a post-layout frame. Restoration caps are 256 files and 32 MiB of source. Slow storage can block the shell. External moves do not rebind tabs. Overflow uses full reconciliation, but actual kernel queue exhaustion was not forced. Watcher setup can miss races. Preserve independent backups.
