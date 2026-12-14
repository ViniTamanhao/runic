# feat(app): stabilize interrupted writing and document saves for v0.1.1

Local draft from `feat/pre-alpha-stabilization` into `main`. Experimental Linux build only. No push, tag, release or merge.

## Changes and decisions

Recover named and untitled drafts from private XDG state. Keep recovery in runic-app, lock each session through atomic replacement and restore the old baseline so a save must still pass conflict checks. Keep the displaced entry through the first directory sync. Report post-install failures without advancing the baseline. Compare SELinux labels and preserve unsupported metadata restrictions.

Avoid repeat parsing on exact source matches. Keep decorations selection-aware. The strong and emphasis probe skips source positions on the pinned Rune, so Hybrid retains contextual colors. Restore editor focus after dialog callbacks and guard against New during Save As. Preserve the locked toolchain and dependency versions. Include Rune notices, supplemental licenses and an indexed dependency inventory.

[Before](images/runic-light.png) · [Recovery in light](images/recovery-light.png) · [Recovery in dark](images/recovery-dark.png) · [Architecture](architecture.md) · [Measurements](performance.md) · [Rune evidence](rune.md)

## Acceptance and evidence

- [x] Reopen interrupted text without touching the original, reject external changes, isolate concurrent sessions, skip damaged records and clean up on save or discard.
- [x] Retain a racing version and test failed directory sync. Preserve source navigation, history, search and IME behavior with caching enabled.
- [x] Run mise fmt and check, including pins, Clippy, build, 41 debug tests and both headless replays. Run all 43 optimized tests including two profiling fixtures.
- [x] Complete the scripted Wayland save, process kill, recovery, unavailable portal, cancelled dirty Quit and discard sequence. Inspect recovery trees and screenshots separately. One repeat after adding startup delay still left the original and draft intact without recovering. Five isolated recovery probes and the final full sequence passed. The cause remains unresolved.
- [x] Package locally, verify checksum, extract separately, check 487 entries including notice paths for 274 packages and launch the extracted executable. Archive SHA-256 `f8caa944645e43746f06c9df5d23c9809810e2a61730774645b7403855238e5a`.
- [ ] Complete the [physical desktop checklist](manual-testing.md) and investigate native replay variability.
- [ ] Obtain maintainer licensing and distribution approval before publishing. See [distribution](distribution.md).

## Remaining risks

Recent changes before the first or next checkpoint can be lost. Recovery is plaintext and synchronous. Power loss and real filesystem failures need broader testing. Open file descriptors can outlive a rename. Large-document navigation is still slow. At 1 MiB median Left time was 30.49 → 31.29 ms despite the reduction in repeated decoration work. Prioritize desktop interaction and large-field profiling next.
