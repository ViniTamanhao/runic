# v0.2.3 early-alpha baseline

Fedora 45 x86_64, Ryzen 7 5700U, Rust 1.99.1 and Rune ab451bd. Single optimized samples on a shared machine. Rebuild with `mise exec -- cargo test --release --workspace --locked --no-run`. Run the app test binary with `profile_ --ignored --nocapture --test-threads=1` and the editor test binary with `profile_workloads --ignored --nocapture`. Isolate XDG state and config. Repeat the [0.2.2 search commands](#workspace-search-in-022) separately.

## Native Wayland

Run `mise run release` then `mise exec -- python scripts/native_profile.py`. Three empty launches using one fresh temporary XDG home reached a Wayland buffer attach followed by a commit in 87.52, 48.51 and 43.77 ms. The trace is sampled every 2 ms and can include decoration surfaces. This measures a protocol milestone, not input readiness. After two more seconds, /proc/PID/smaps_rollup RSS/PSS in KiB was 122172/101509, 89448/80212 and 88588/79506. The last two launches reused state. The historical 0.1.1 sample was 97848/67081 KiB under different conditions. GPU allocations are outside this accounting.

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

## Workspace search in 0.2.2

Release tests on a Ryzen 7 5700U, Fedora 45 x86_64, Linux 7.3.8, pinned Rust 1.99.1. The fixture writes 100 notes per directory, each with 4,050 bytes of ASCII prose and one extra `TARGET` per 100 notes. Files were just written, so the OS page cache was warm. Each mode starts with an empty application cache. Times include discovery, matching and excerpts. Repeat times are the median of five further runs with the same query.

| Notes | Text `target` first / repeat | Files `smp0` first / repeat | Peak RSS, search test | Peak RSS, with Runtime |
| ---: | ---: | ---: | ---: | ---: |
| 100 | 2.46 / 0.93 ms | 1.89 / 0.56 ms | 6,828 KiB | 31,172 KiB |
| 5,000 | 89.20 / 37.78 ms | 13.14 / 11.67 ms | 27,516 KiB | 70,004 KiB |

The large content query returned 50 occurrences, the finder reached its 200-candidate limit. The cache reduced repeated content latency while keeping a fresh directory walk. In separate 500 × 320 Rune Runtime runs, five successive key-plus-frame calls typing `arget` after dispatching `t` took 0.39–0.57 ms each for 100 files and 0.56–0.70 ms for 5,000. The final query returned the expected count. These are CPU-side headless calls with simulated frame time. The measurements exclude native input and display latency, the 75 ms debounce and completion polling from the worker timings. Peak RSS is for the entire test process, including fixture setup. The Runtime variant also mounts the app and explorer. Neither figure measures native GPU memory.

To reproduce, run `mise exec -- cargo test --locked --release -p runic-app --no-run`. Use the printed test executable in place of `$TEST_BIN` and repeat with 100 and 5000 files.

```sh
export XDG_STATE_HOME="$(mktemp -d)" XDG_CONFIG_HOME="$(mktemp -d)" RUNIC_FILES=5000
/usr/bin/time -f '%M KiB' "$TEST_BIN" measure_workspace_queries --ignored --nocapture
RUNIC_FRAMES=1 /usr/bin/time -f '%M KiB' "$TEST_BIN" measure_workspace_queries --ignored --nocapture
```

Slow storage, huge directories, many dirty tabs and dense Unicode matches can cost more. The literal matcher allocates temporary folded offsets and all ranges for one bounded file before the result cap is applied. Discovery, cache and editor snapshots have [separate budgets](workspace.md#workspace-search). There is no global RSS guarantee. A cold or blocked filesystem call may delay cancellation. Large-document first mount and post-layout caret following retain the Rune costs discussed above.
