# v0.1.0 measurements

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

## Follow-up

Full Markdown parsing and span construction still happen on selection-only rebuilds. The arrow result leaves limited evidence for a complex incremental parser at this size. Search avoids recomputing offsets on navigation but dense results still allocate highlights per view. Measure 1 MiB workloads, long single lines and time spent shaping and painting before introducing caches. Profile Unicode folding allocations and slow storage separately. File I/O and parsing currently run on the UI thread.
