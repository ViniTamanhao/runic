# v0.1.1 measurements

Fedora 45, Wayland, Ryzen 5 5500, Rust 1.99.1, Rune ab451bd. Use `mise exec -- cargo test --release --workspace --locked -j 2 profile_workloads -- --ignored --nocapture --test-threads=1`. Compare the uncached harness in ee9e0dd with the cached implementation. These are local observations with warm caches on a shared desktop.

[scripts/workload.rs](../scripts/workload.rs) repeats nested quote/list emphasis, links, inline code, café and Japanese text plus 1,680-byte lines. The three inputs produce 1,320, 12,672 and 127,512 non-overlapping matches. Times below are milliseconds, before → after.

| Bytes | Parse | Build spans from parse | Repeat decoration request | Span count |
| ---: | ---: | ---: | ---: | ---: |
| 10,870 | 0.196 → 0.183 | 0.018 → 0.019 | 0.121 → 0.007 | 900 |
| 104,352 | 1.106 → 1.212 | 0.346 → 0.333 | 1.102 → 0.107 | 8,640 |
| 1,050,042 | 10.560 → 9.832 | 3.737 → 3.574 | 12.493 → 1.321 | 86,940 |

One optimized test run per version. Repeat is the mean of five calls, including dropping results, after warming the cache where available. Exact comparison avoids parsing unchanged bytes. The parser and span policy themselves are unchanged. A miss still parses everything and copies a source key. Drop the old snapshot first to limit peak allocation.

| Bytes | Mount + layout | Insert + frame | Left + frame | Folded search |
| ---: | ---: | ---: | ---: | ---: |
| 10,870 | 35.80 → 35.43 | 1.37 → 1.45 | 0.514 → 0.445 | 0.073 → 0.071 |
| 104,352 | 84.80 → 84.24 | 4.66 → 4.75 | 2.852 → 2.132 | 0.783 → 0.672 |
| 1,050,042 | 844.52 → 844.14 | 42.96 → 45.29 | 30.492 → 31.285 | 7.246 → 6.901 |

Medians over five alternating runs of the release test binaries. Mount includes Runtime setup, first frames and font initialization on the first size. Input inserts one ASCII character near the middle, then averages three Left keys. These are 500 × 320 Runtime frames without desktop presentation, disk writes or live recovery timers. Search times cover range calculation only. GPU painting and dense highlight rendering were not isolated. The 1 MiB navigation and edit observations got slightly worse despite cheaper repeated decoration. The cache helps smaller navigation workloads. Large fields still exceed a 60 Hz budget. Profile shaping, highlight geometry and allocation before further changes.

## Native process

Single launches of extracted optimized archives on scripts/carriage.md, isolated empty XDG state, WAYLAND_DEBUG=client. Time from spawn to first surface commit after buffer attachment was 51.7 → 26.1 ms. This proxy is sensitive to caches and does not establish a startup speedup. After four seconds, /proc/PID/smaps_rollup RSS was 96,344 → 97,848 KiB and PSS 81,302 → 67,081 KiB. Shared page accounting changes with other clients.

| Mapping group in smaps | Earlier RSS KiB | Current RSS KiB |
| --- | ---: | ---: |
| Executable | 36,516 | 37,036 |
| Graphics drivers, LLVM and device paths | 30,216 | 30,344 |
| Unnamed, heap and stack | 13,828 | 14,380 |
| Other shared libraries | 9,924 | 10,160 |
| Remaining mappings | 5,860 | 5,928 |

Path grouping is approximate. The executable includes statically linked Rune and fonts. Anonymous pages can include framework, driver and editor allocations. The previous 129,328 KiB observation below was not reproduced. RSS alone cannot identify a leak, separate Rust crates or cover all GPU memory.

## Historical v0.1.0 measurements

Fedora Linux 45 Workstation, x86_64 GNU/Linux, AMD Ryzen 5 5500, 15 GiB reported RAM, Rust 1.99.1, mise 2026.11.12, pinned Rune ab451bd. These are single local observations with warm caches and a shared desktop. They establish neither percentile guarantees nor hardware requirements.

Run `mise exec -- cargo test --release --workspace --locked -j 1 -- --nocapture --test-threads=1`. The fixtures use Instant around the operations below. All 32 tests passed in optimized and debug builds.

| Operation | Sample |
| --- | ---: |
| Create and sync 180,000 bytes on /tmp tmpfs | 0.239 ms |
| Reopen and validate that file | 0.299 ms |
| Parse 107,500 bytes, 2,500 sections | 4.00 ms |
| Fold and search 195,000 bytes, 5,000 matches | 2.37 ms |
| Four character edits with Rune runtime frames around byte 5,000 of 10,000 | 3.44 ms |
| Four subsequent Left keys and frames | 2.18 ms |

The file times exclude layout and do not estimate physical disk latency. The runtime tests include view and layout work without desktop presentation. A separate debug Find smoke replay at 60 fps reported 4.54 ms median frame CPU and 12.16 ms p95 over 46 frames, one over budget after the first. Debug timing is sensitive to system load.

## Native startup and packaging

Extracted the SHA-256-verified archive in a new temporary directory. Launched ./runic example.md there with a minimal session environment, system PATH and WAYLAND_DEBUG=client. Measured from before process creation until the first observed surface commit after a buffer attachment using a monotonic clock. This took 63.1 ms and is a proxy for startup, not a measure of input readiness. The process reported 129,328 KiB VmRSS in /proc after four seconds without input. This includes resident shared pages and excludes separate GPU allocations. Terminated the test process after sampling. No second distribution was tested.

Two archive assemblies from the same optimized binary produced identical SHA-256 values. The archive normalizes entry order, modes, ownership and timestamps. Independent toolchain rebuilds have not been proven bit-identical. ldd resolved libc, libm, libgcc_s and the dynamic loader on this host. Graphics and desktop integrations also load libraries at runtime.
