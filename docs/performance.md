# v0.1.4 comparison

One optimized Fedora 45 run using the same workloads and toolchain below.
The 1,050,042-byte fixture compared with v0.1.2 (milliseconds) gave

| Version | Mount | Insert | Left | Search | Parse | Decorate | Cached repeat |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0.1.2 | 1145.78 | 33.90 | 22.79 | 7.64 | 10.11 | 2.86 | 1.13 |
| 0.1.4 | 1104.78 | 33.40 | 23.07 | 8.07 | 10.39 | 2.30 | 1.12 |

Small differences on a shared desktop do not establish a trend. Full layout
and reparsing still exceed the 60 Hz budget. Revision observation adds no
document snapshot. Insert compares the selection and replacement compares
incoming bytes. Programmatic undo/redo still clone the prior text for exact
comparison. Views still recompute presentation per editor. The fixture lock
contains 350 packages versus 408 for the suite, including other targets.
These counts describe resolution, not linked code or memory use.

## v0.1.2 measurements

Fedora 45, Wayland, Ryzen 5 5500, Rust 1.99.1, Rune `ab451bd`. Command:

```sh
mise exec -- cargo test --release --workspace --locked -j 2 profile_workloads -- --ignored --nocapture --test-threads=1
```

[crates/runic-edit/src/workload.rs](../crates/runic-edit/src/workload.rs) repeats nested quote/list emphasis, links, inline code, `café` and Japanese text plus 1,680-byte lines (1,320, 12,672 and 127,512 non-overlapping matches). Times below are milliseconds, **v0.1.1 → v0.1.2** (single optimized runs on a shared desktop).

## Parse and presentation (`runic-edit`)

| Bytes | Parse | Build spans + conceal | Repeat cached | Spans / Concealed (v0.1.2) |
| ---: | ---: | ---: | ---: | ---: |
| 10,870 | 0.183 → 0.155 | 0.019 → 0.042 | 0.007 → 0.009 | 360 / 540 |
| 104,352 | 1.212 → 1.098 | 0.333 → 0.244 | 0.107 → 0.104 | 3,456 / 5,184 |
| 1,050,042 | 9.832 → 10.106 | 3.574 → **2.855** | 1.321 → **1.130** | 34,776 / 52,164 |

During v0.1.2 benchmarking, an initial $O(N^2)$ linear scan over `doc.syntax()` for `Link` and `FencedCode` concealment caused 1 MiB presentation builds to take 103.4 ms. Replacing it with an $O(N)$ pre-indexed `(first_marker, second_marker)` table per owner reduced 1 MiB build time to 2.855 ms and cached repeat calls to 1.130 ms — faster than v0.1.1 because concealed markers emit fewer color spans.

## Runtime frames (`runic-app`, 500 × 320 headless)

| Bytes | Mount + layout | Insert + frame | Left + frame | Folded search |
| ---: | ---: | ---: | ---: | ---: |
| 10,870 | 35.43 → 38.40 | 1.45 → **1.28** | 0.445 → **0.422** | 0.071 → 0.081 |
| 104,352 | 84.24 → 112.76 | 4.75 → **4.40** | 2.132 → 2.206 | 0.672 → 0.817 |
| 1,050,042 | 844.14 → 1,145.78 | 45.29 → **33.90** | 31.285 → **22.79** | 6.901 → 7.642 |

### Observations and remaining bottlenecks

- **Improvements**: On 1 MiB documents, character insertion + frame dropped **25%** (45.29 → 33.90 ms) and caret navigation + frame dropped **27%** (31.29 → 22.79 ms), because concealing 52,164 inactive markers reduces both span count and shaped glyph count.
- **Regressions**: Initial mount + layout on 100 KiB and 1 MiB increased (84.2 → 112.8 ms and 844.1 → 1,145.8 ms) due to first-frame `DisplayMap` construction over 5,184 / 52,164 concealed ranges.
- **Unresolved bottlenecks**: 1 MiB editing (33.9 ms) and navigation (22.8 ms) still exceed a 16.67 ms (60 Hz) frame budget because full-document reparse and full-field Parley layout run on each edit. Incremental parsing and viewport-scoped decoration remain future optimization candidates.
- **Formatting commands**: Pure `runic_markdown::format::apply` reuses the cached `Document` on exact source equality, adding negligible latency before Rune's `undo_group` edit.
- **Multiple editor instances**: Each `Editor` holds its own `ParseCache`, `TextEdit` and `SearchState` with zero shared global state or cross-instance invalidation.

## Historical v0.1.1 measurements

See git history (`v0.1.1` tag) for the full v0.1.1 native `/proc/PID/smaps_rollup` RSS/PSS breakdown (97,848 KiB RSS / 67,081 KiB PSS) and v0.1.0 baseline samples.
