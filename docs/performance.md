# v0.3.0 editing measurements

Linux x86_64, Ryzen 5 5500, pinned Nix shell, Rust 1.99.1. Run `just profile` on main at `716d81d`, the Rune-only commit `6755d14` and candidate `7df7c10`. These are medians of three optimized Runtime samples in milliseconds. The fixture inserts one character at the UTF-8 midpoint and averages three subsequent Left presses. Each event includes a frame. These CPU measurements exclude native presentation. Desktop load was uncontrolled.

| Bytes | Operation | 0.2.5 | Rune upgrade alone | 0.3.0 |
| ---: | --- | ---: | ---: | ---: |
| 10,870 | Mount | 21.78 | 16.61 | 16.03 |
| | Edit | 1.44 | 1.28 | 1.27 |
| | Left | 0.46 | 0.63 | 0.65 |
| 104,352 | Mount | 133.51 | 75.48 | 74.97 |
| | Edit | 4.62 | 6.94 | 6.06 |
| | Left | 3.03 | 5.74 | 5.16 |
| 1,050,042 | Mount | 1,383.20 | 748.56 | 741.85 |
| | Edit | 43.11 | 57.50 | 58.73 |
| | Left | 32.16 | 53.30 | 54.67 |

The large fixture mounted 46% faster. Midpoint editing took 36% longer and navigation took 70% longer. The regression already appears with the old UI and new Rune. This comparison cannot identify the responsible upstream change. Retain the pin for the first-layout improvement and verified editing behavior. Investigate large-field event layout and paint before the 0.3.4 stabilization milestone. See `profile_workloads` and `profile_rune_layout` in [the app tests](../crates/runic-app/src/tests.rs).

# v0.2.4 performance investigation

Fedora 45 x86_64, Ryzen 7 5700U, Rust 1.99.1. Reproduce the v0.2.4 measurements with `just profile` (`scripts/profile.py`: 3 repeated samples, isolated state/config, release build).

> [!NOTE]
> **Environment caveat**: Stage A (`ab451bd`) was measured directly on the host by Codex (`a-perf`). Stage B (`e53d2ef2f`, before Runic optimizations) and Stage E (`e53d2ef2f`, after Runic optimizations) were both measured inside the same isolated sandbox environment (`b_clean_perf.txt` and `e_clean_perf.txt`), where filesystem/CPU overhead shifts absolute numbers upward relative to the host (note pure `pulldown-cmark` parse moved from 11.9 ms on host to 17.0 ms / 14.0 ms in sandbox). Compare **Stage B vs Stage E** for Runic's optimizations in the exact same environment.

## Three-stage comparison (median of 3 samples, ms)

| Workload | Stage A (v0.2.3, host) | Stage B (Rune `e53d2ef2f`, sandbox) | Stage E (v0.2.4 optimized, sandbox) | Stage B → E change |
| --- | ---: | ---: | ---: | ---: |
| `10,870 B` mount | 20.21 | 37.77 | 31.49 | -16.6% |
| `10,870 B` edit | 1.78 | 2.67 | 2.19 | -18.2% |
| `10,870 B` nav | 0.75 | 1.16 | 0.88 | -24.7% |
| `104,352 B` mount | 127.36 | 199.17 | 154.78 | -22.3% |
| `104,352 B` edit | 6.68 | 9.75 | 5.64 | -42.2% |
| `104,352 B` nav | 3.40 | 5.14 | 4.01 | -22.0% |
| `1,050,042 B` mount | 1307.86 | 2005.73 | 1616.26 | -19.4% |
| `1,050,042 B` edit | 48.70 | 81.64 | 62.48 | -23.5% |
| `1,050,042 B` nav | 33.39 | 57.77 | 46.15 | -20.1% |
| `bare Rune 1 MiB` | 656.73 | 1041.07 | 837.58 | -19.5% |
| `1 MiB` parse / build / repeat | 11.90 / 3.73 / 2.01 | 17.03 / 4.65 / 3.16 | 13.97 / 3.62 / 2.25 | -18% / -22% / -29% |
| **`profile_dense_markers`** | — | **27.11** | **0.91** | **~30× faster** |
| `workspace + watch` (100 notes) | 0.37 | 1.26 | 0.92 | -26.9% |
| `session load` (100 tabs) | 2.59 | 7.22 | 6.39 | -11.5% |
| `first frame` / `switch mean` | 22.70 / 5.21 | 34.72 / 8.70 | 27.95 / 5.32 | -19.5% / -38.8% |
| `idle watcher mean` | 0.001 | 0.001 | 0.001 | unchanged |
| `100 target` first / **repeat** | 1.72 / 0.63 | 6.66 / **4.71** | 6.02 / **0.41** | **11.4× faster** |
| `5000 target` first / **repeat** | 91.83 / 38.92 | 368.59 / **244.40** | 313.79 / **32.48** | **7.5× faster** |
| `100 smp0` first / **repeat** | 1.53 / 0.55 | 6.17 / **5.05** | 4.50 / **0.35** | **14.5× faster** |
| `5000 smp0` first / **repeat** | 14.35 / 11.97 | 33.61 / **29.77** | 32.15 / **18.82** | **1.58× faster** |

## Attribution: Runic vs Rune

- **Resolved Runic bottlenecks**:
  1. `crates/runic-edit/src/presentation.rs`: replaced linear `search_hits.iter().any(...)` scan over every concealable syntax marker (`O(M × H)`) with binary search via `partition_point` (`O(M log H)`), dropping `profile_dense_markers` from **27.11 ms** to **0.91 ms** (~30× faster).
  2. `crates/runic-app/src/search.rs`: reused the `statat` metadata already collected during `Scan::walk` to validate `Cache::entries` on cache hits without reopening and re-statting every file (`5,000 × (openat2 + fstat + close)` eliminated), dropping warm 5,000-file content search from **244.40 ms** to **32.48 ms** (7.5× faster) while preserving fresh no-symlink re-verification in `Hit::reopen`.
- **Remaining upstream Rune bottleneck**:
  - Plain 1 MiB multiline `text_input` mount (`bare Rune 1 MiB`) accounts for >50% of total 1 MiB mount latency (657 ms host / 838 ms sandbox) even with zero Markdown parsing, spans, or concealment. Runic's own 1 MiB parse + presentation is ~17.6 ms total (2.25 ms cached repeat). Large-document layout optimization remains an upstream Rune concern.

# v0.2.3 early-alpha baseline

Fedora 45 x86_64, Ryzen 7 5700U, Rust 1.99.1 and Rune ab451bd. Single optimized samples on a shared machine. Rebuild with `cargo test --release --workspace --locked --no-run`. Run the app test binary with `profile_ --ignored --nocapture --test-threads=1` and the editor test binary with `profile_workloads --ignored --nocapture`. Isolate XDG state and config. Repeat the [0.2.2 search commands](#workspace-search-in-022) separately.

## Native Wayland

Run `just release` then `python scripts/native_profile.py`. Three empty launches using one fresh temporary XDG home reached a Wayland buffer attach followed by a commit in 87.52, 48.51 and 43.77 ms. The trace is sampled every 2 ms and can include decoration surfaces. This measures a protocol milestone, not input readiness. After two more seconds, /proc/PID/smaps_rollup RSS/PSS in KiB was 122172/101509, 89448/80212 and 88588/79506. The last two launches reused state. The historical 0.1.1 sample was 97848/67081 KiB under different conditions. GPU allocations are outside this accounting.

## Runtime and layout

Back-to-back `profile_workloads` runs of main ea7c216 and the candidate, same 500 × 320 fixture as below. Milliseconds, 0.2.2 → 0.2.3. Navigation averages three Left presses.

| Bytes | Mount | Insert | Left | Folded search |
| ---: | ---: | ---: | ---: | ---: |
| 10,870 | 71.66 → 45.71 | 2.20 → 1.88 | 1.23 → 0.74 | 0.12 → 0.12 |
| 104,352 | 155.67 → 137.71 | 9.20 → 6.34 | 4.20 → 2.92 | 1.25 → 1.14 |
| 1,050,042 | 1475.90 → 1417.20 | 52.82 → 56.68 | 40.15 → 39.16 | 10.43 → 9.73 |

The large sample also exceeds the historical 0.1.4 values of 1104.78, 33.40 and 23.07 ms for mount, insert and Left. The paired runs do not isolate a version effect. Under competing work the candidate mount reached 2251 ms. The fixture uses Runtime without native input or compositor timing.

The [minimal Rune reproduction](../crates/runic-app/src/tests.rs) is `profile_rune_layout`. Mount one multiline Rune text_input in a scroll column, run two frames and omit Markdown, spans, concealment and the shell. The same sizes took 34.90, 68.81 and 686.05 ms. Even plain first layout is expensive. The larger Runic mount includes additional work and the difference cannot be attributed to DisplayMap alone. Separate 1 MiB parse, presentation and cached repeat took 13.44, 3.85 and 3.04 ms. Large document latency remains open. No changes to Rune or source mapping.

## Workspace, session and recovery

The `profile_session` test used 100 warm 4 KiB notes in one directory. Opening the workspace and installing watches took 0.40 ms. Reopening it with 100 tabs took 2.93 ms before mounting. The 860 × 720 first frame took 23.37 ms. Twenty successive tab switches including frames averaged 6.58 ms. Process VmRSS was 31,380 KiB after restore, 36,872 KiB after mounting and 40,328 KiB after switching. The same process had already run the bare field test. These are process totals.

Ten thousand direct idle watcher polls averaged 1.14 µs including the keyed wake request. This excludes host wakeup cost, kernel storage and event-time scans. Twenty synchronous checkpoint writes for a 4 KiB baseline and seven changed bytes averaged 42.51 µs under /tmp, excluding debounce. Filesystem sync latency on persistent or busy storage can be much higher.

| Notes | Content first / repeat | Finder first / repeat | Search peak RSS | With Runtime |
| ---: | ---: | ---: | ---: | ---: |
| 100 | 1.90 / 0.64 ms | 1.52 / 0.58 ms | 7,148 KiB | 31,292 KiB |
| 5,000 | 96.20 / 41.13 ms | 18.08 / 14.10 ms | 27,656 KiB | 69,724 KiB |

Same freshly written notes, warm cache, queries and median of five repeats as 0.2.2. The large first queries exceeded 89.20 and 13.14 ms previously. Peak memory was close to the previous 27,516 and 70,004 KiB. Simulated query key frames took 0.61–0.67 ms and 1.04–1.69 ms respectively. Searches still perform discovery each time.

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
cargo test --release --workspace --locked -j 2 profile_workloads -- --ignored --nocapture --test-threads=1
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

## Workspace search in 0.2.2

Release tests on a Ryzen 7 5700U, Fedora 45 x86_64, Linux 7.3.8, pinned Rust 1.99.1. The fixture writes 100 notes per directory, each with 4,050 bytes of ASCII prose and one extra `TARGET` per 100 notes. Files were just written, so the OS page cache was warm. Each mode starts with an empty application cache. Times include discovery, matching and excerpts. Repeat times are the median of five further runs with the same query.

| Notes | Text `target` first / repeat | Files `smp0` first / repeat | Peak RSS, search test | Peak RSS, with Runtime |
| ---: | ---: | ---: | ---: | ---: |
| 100 | 2.46 / 0.93 ms | 1.89 / 0.56 ms | 6,828 KiB | 31,172 KiB |
| 5,000 | 89.20 / 37.78 ms | 13.14 / 11.67 ms | 27,516 KiB | 70,004 KiB |

The large content query returned 50 occurrences, the finder reached its 200-candidate limit. The cache reduced repeated content latency while keeping a fresh directory walk. In separate 500 × 320 Rune Runtime runs, five successive key-plus-frame calls typing `arget` after dispatching `t` took 0.39–0.57 ms each for 100 files and 0.56–0.70 ms for 5,000. The final query returned the expected count. These are CPU-side headless calls with simulated frame time. The measurements exclude native input and display latency, the 75 ms debounce and completion polling from the worker timings. Peak RSS is for the entire test process, including fixture setup. The Runtime variant also mounts the app and explorer. Neither figure measures native GPU memory.

To reproduce, run `cargo test --locked --release -p runic-app --no-run`. Use the printed test executable in place of `$TEST_BIN` and repeat with 100 and 5000 files.

```sh
export XDG_STATE_HOME="$(mktemp -d)" XDG_CONFIG_HOME="$(mktemp -d)" RUNIC_FILES=5000
/usr/bin/time -f '%M KiB' "$TEST_BIN" measure_workspace_queries --ignored --nocapture
RUNIC_FRAMES=1 /usr/bin/time -f '%M KiB' "$TEST_BIN" measure_workspace_queries --ignored --nocapture
```

Slow storage, huge directories, many dirty tabs and dense Unicode matches can cost more. The literal matcher allocates temporary folded offsets and all ranges for one bounded file before the result cap is applied. Discovery, cache and editor snapshots have [separate budgets](workspace.md#workspace-search). There is no global RSS guarantee. A cold or blocked filesystem call may delay cancellation. Large-document first mount and post-layout caret following retain the Rune costs discussed above.
