# v0.3.4 stabilization measurements

NixOS 26.11 x86_64, Ryzen 5 5500, Nix shell, release tests, 2026-12-28.
The historical numbers further down were collected separately. Compare
within this run only. The three annotated tags resolve to f303c52,
68c86ab and e1469b7. The candidate is a404faa. Rune remains e6de46ca13.

Build the test executable in each source tree with
`cargo test --locked --release -p runic-app --no-run`. Copy the printed
binary to a separate name for each revision. Run
`RUNIC_ROUNDS=20 python scripts/compare.py /path/to/v0.3.{1,2,3,4}`
in Bash, then repeat with `--session` and eight rounds. The workload rotates
starting order, uses fresh processes and isolated XDG paths and unsets
RUNIC_FRAMES. A runner interruption after 59 completed processes required
resuming at process 60 with the same order and arguments. All completed
samples are included in the [raw timings](performance-034.csv).

Each version column reports a median across 20 processes. The p95 is the 19th
ordered observation. Left measures a three-key mean, so individual key
tails remain unknown. Mount includes font warmup on the smallest document.
Insert and Left include a Runtime frame. Search counts folded literal hits
without painting the panel. Sizes in bytes are 10,870, 104,352 and 1,050,042.

| ms | 0.3.1 | 0.3.2 | 0.3.3 | 0.3.4 | Candidate p95 | Candidate min–max |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 10 KB mount | 59.913 | 59.952 | 59.981 | 60.016 | 62.311 | 58.545–76.144 |
| 10 KB edit | 1.344 | 1.367 | 1.341 | 1.338 | 1.410 | 1.297–1.460 |
| 10 KB Left | 0.602 | 0.600 | 0.637 | 0.612 | 0.657 | 0.590–0.721 |
| 10 KB search | 0.115 | 0.115 | 0.111 | 0.069 | 0.078 | 0.068–0.082 |
| 100 KB mount | 59.675 | 59.771 | 60.218 | 59.323 | 60.188 | 58.317–61.823 |
| 100 KB edit | 3.530 | 3.605 | 3.772 | 3.424 | 3.666 | 3.207–3.725 |
| 100 KB Left | 2.486 | 2.589 | 2.772 | 2.491 | 2.621 | 2.326–2.649 |
| 100 KB search | 1.111 | 0.898 | 0.756 | 0.638 | 0.671 | 0.621–0.673 |
| 1 MB mount | 559.705 | 556.687 | 563.544 | 557.007 | 562.929 | 551.714–563.111 |
| 1 MB edit | 32.892 | 33.695 | 35.789 | 32.204 | 33.354 | 30.938–34.142 |
| 1 MB Left | 24.439 | 23.831 | 26.216 | 21.914 | 23.245 | 21.590–23.284 |
| 1 MB search | 7.730 | 7.232 | 9.083 | 6.431 | 6.549 | 6.250–6.748 |

100 KB and 1 MB edit and navigation medians beat both 0.3.2 and 0.3.3.
At 10 KB Left still costs 0.012 ms more than 0.3.2, with a 0.721 ms
maximum versus 0.624 ms. The 1 MB mount is within 0.32 ms of 0.3.2 but
still takes over half a second. Neither 1 MB input operation meets 16.67 ms.
Do not extrapolate this result to every Markdown shape or machine.

### Attribution and variance

- The multilingual 1 MB fixture contains 5,796 bullets in quoted lists.
  Inherited italic and bullet color eliminate redundant nested boundaries.
  Runic now submits 23,184 spans, coalesces touching concealed bytes and
  merges sorted public map inputs. Search avoids an approximately 8 MiB
  offset allocation on this 64-bit fixture. A preliminary 20-run candidate
  before the search change had an 11.34 ms search median and a 14.41 ms
  maximum. Different runs include allocator and scheduling variability.
- In three `just profile` samples, bare Rune 1 MB mount had a 309 ms median.
  Parsing took 10.95 ms, presentation 2.31 ms, repeated presentation
  1.49 ms and the dense marker probe about 0.65 ms. The Rune-only probe
  added replacements to a field with fills, spans and concealment. Median
  insert frame rose from 11.41 to 13.67 ms and Left from 10.04 to 11.87 ms.
  These isolation probes are not additive components of the app measurement.
- A trial setting per-line offsets even on quoted items raised 1 MB edit
  from 33.35 to 42.24 ms and Left from 23.86 to 27.72 ms across three
  rotations. Quoted markers share the rail instead. A separate unquoted
  list fixture with hanging offsets measured 22.93 / 13.38 ms median
  insertion / Left. It has different Markdown structure and no quote fills.
- Whole-source equality still guards the parse cache. A local edit can
  change subsequent fences, list membership and references. No verified
  incremental CommonMark invalidation contract was available. Restricting
  transforms to the viewport would change wrap, offscreen search, selection
  and accessible text. Memoization still includes all presentation inputs.
- Twenty interactions per profile sample on 100 KB gave median / worst
  sample p95 / maximum of 0.28 / 0.50 / 0.71 ms for wheel frames,
  3.42 / 3.95 / 4.23 ms for theme changes and 1.99 / 2.48 / 2.56 ms for
  Settings size changes. During a separate debug run with build load,
  Rune reported up to 25 ms for a synchronous preference press. Preserve
  durable installation before changing Settings state. The 1 MB sidebar
  key plus first frame peaked at 19.56 ms, subsequent ticks at 5.18 ms.
- Worker query `target` over 5,000 files measured 95.86 ms cold and
  18.60 ms first repeat, with cold maximum 96.59 ms. At 100 files the
  medians were 1.77 and 0.29 ms. These omit panel debounce.
- Eight interleaved 100-tab session runs before the final search-only
  change measured 20-switch mean medians of 1.502, 1.693, 1.539 and
  1.585 ms in version order. Candidate range 1.503–1.766 ms, RSS 37,360
  KiB, idle watcher call 1.155 µs. Session means can conceal slower switches.
  The watcher drains events without rescanning the entire idle workspace.

### Wayland resources

Three launches per fixture with `scripts/native_profile.py`. Launch is
wall time to first observed buffer commit with WAYLAND_DEBUG=client.
CPU and memory come from separate untraced release processes. CPU is a
two-second sample of one core after the initial sample and a one-second
pause. RSS and PSS are from smaps_rollup. This short window does not
measure long-term retention or prove that caret timers stopped.

| Input | Launch median / max ms | Settled CPU range | Median RSS / PSS KiB |
| --- | ---: | ---: | ---: |
| Empty | 38.19 / 40.53 | 0% | 91,856 / 84,177 |
| 10 KB | 50.67 / 52.99 | 0–0.5% | 133,976 / 124,840 |
| 100 KB | 116.89 / 125.91 | 0.5% | 140,784 / 131,730 |
| 1 MB | 752.76 / 753.75 | 0.5% | 218,076 / 208,916 |

The first untraced CPU sample reached 2.5%. The release process keeps
the active field, parser snapshot, layout and rendered resources resident.
No long-session memory ceiling is established.

### Motion and stalls

`python scripts/native_motion.py /path/to/tagged-debug-runic` traced
Wayland buffer attachments and sampled process CPU and DRM gfx engine
time. With effects enabled, the tagged 0.3.3 and candidate debug builds
measured 553 and 548 within-burst intervals. Median / p95 were
8.66 / 11.72 ms and 8.79 / 11.87 ms. CPU was 61.1% and 60.9% of one
core. Gfx time was 2.2% for each. With effects disabled the candidate
used 7.2% CPU and 0.1% gfx, with just 16 short intervals between events.
These measure submissions, not physical presentation.

The above percentiles use gaps below 100 ms only. Including scripted
pauses the longest gaps were 601 and 600 ms. An earlier run during other
activity produced only 78 short candidate intervals (13.87 / 18.78 ms)
and gaps up to 1,002 ms. The earlier comparison window had no short
intervals. Visibility was uncontrolled. On the final v0.3.4 refinement,
an occluded Wayland `scripts/native_motion.py` run again recorded 0 short
intervals and ~1,000 ms (966–1,035 ms) buffer-attach intervals with
7.3–7.6% CPU and 0.0% gfx time, confirming those ~1 s gaps come from
compositor 1 Hz `wl_surface.frame` throttling on occluded/unfocused
surfaces (distinct from the ~600 ms scripted pauses in `motion.json` and
from real active frame misses). Smooth foreground 60 Hz presentation on
physical hardware still requires controlled visible-window verification.

### Final v0.3.4 refinement verification (`just profile`, 3 samples)

Re-running `just profile` after the final v0.3.4 interaction, drag-and-drop,
modal confirmation, transient Setext, and branding refinements confirmed zero
regressions against the candidate baselines:

- `100 KB`: edit `3.26–3.35 ms`, nav `2.40–2.51 ms`, search `0.61–0.62 ms`.
- `1 MB`: edit `29.98–30.95 ms`, nav `21.62–21.66 ms`, search `6.23–6.26 ms`.
- `100-tab session`: switch mean `1.46–1.50 ms`, idle watcher `1.11–1.13 µs`.
- `interactions`: scroll `0.28–0.30 ms`, theme `3.26–3.53 ms`, settings `1.78–1.95 ms`.
- `1 MB sidebar motion`: 102 ticks median `1.60–1.70 ms`, p95 `2.70–3.04 ms`.

1 MB mount (`535–560 ms`), edit (`~30–31 ms`), and navigation (`~21.6 ms`)
still exceed the 16.67 ms (60 Hz) frame budget due to full-document reparsing
and full-field Rune layout.

# v0.3.3 interaction measurements

Linux x86_64, Nix development shell, Rune `e6de46ca13`. Compare tag
`v0.3.2` (68c86ab) with ce9fbd4. Both ran `just profile`. To control
for warmup, `python scripts/compare.py` rotated their optimized test
executables over three fresh processes per version. Values are medians in
milliseconds for mount, midpoint insertion and Left, including one Runtime
frame. These isolated mounts have different font-cache warmup from the
full profile suite.

| Source bytes | v0.3.2 | v0.3.3 |
| ---: | ---: | ---: |
| 10,870 | 62.20 / 1.88 / 0.96 | 63.89 / 1.87 / 0.96 |
| 104,352 | 66.38 / 4.79 / 3.69 | 68.27 / 4.97 / 4.04 |
| 1,050,042 | 627.15 / 46.52 / 32.09 | 623.56 / 49.70 / 35.72 |

The largest fixture contains 5,796 unordered markers. Insertion took
6.8% longer and Left took 11.3% longer. The full profile suite also
showed a slowdown on that input. Rune materializes replacement strings
and rebuilds its display map when transforms change. The editor indexes
task ownership during parsing and installs the smaller replacement set
before concealment. Large-document parity remains open.

Five alternating `--session` runs gave 100-tab mean switch medians of
2.477 and 2.481 ms. Session RSS was 37,272 and 37,576 KiB. Across three
`just profile` samples the median 100-tab animation tick rose from
0.750 to 0.887 ms. The 1 MiB sidebar tick was 3.22 and 3.23 ms.

## Native Wayland

Three empty release launches per build with `scripts/native_profile.py`
gave median first buffer commits of 39.59 and 44.01 ms. Median RSS was
92,572 and 93,000 KiB and PSS was 59,871 and 60,271 KiB. Settled CPU
ranged from 0 to 0.5% of one core for each version over two-second samples.

The debug `scripts/native_motion.py` sidebar and menu replay measured
301 and 299 within-burst Wayland buffer intervals. Median / p95 was
16.74 / 28.20 ms and 16.76 / 29.34 ms. CPU was 43.6% and 44.7% of
one core. Graphics engine time was 4.5% for both. An earlier candidate
run reached 42.34 ms p95. These are client submissions, not compositor
presentation times. Use the [search captures](rune.md#033-interaction-evidence)
to inspect focus during animation.

# v0.3.2 motion and resource measurements

Linux x86_64 on the same Ryzen 7 5700U, Nix development shell, Rune
`e6de46ca13`. The baseline is tagged v0.3.1 (`f303c52`). Medians of three
`just profile` runs per build, in milliseconds. Each cell gives mount,
midpoint insertion and Left. Key timings include one Runtime frame.

| Source bytes | v0.3.1 | v0.3.2 |
| ---: | ---: | ---: |
| 10,870 | 15.84 / 1.72 / 0.82 | 13.84 / 1.65 / 0.85 |
| 104,352 | 63.50 / 4.60 / 3.59 | 63.55 / 4.61 / 3.56 |
| 1,050,042 | 613.65 / 45.04 / 34.42 | 605.92 / 44.32 / 31.41 |

The 100-tab session first frame and mean switch went from 11.46 and
2.15 ms to 12.02 and 2.43 ms. To check that difference, 12 more
alternating fresh-process runs of `profile_session` alone gave median
first frames of 18.51 and 18.28 ms and switches of 2.28 and 2.30 ms.
Switch ranges overlapped at 2.19–2.64 and 2.25–2.40 ms. This isolated
test starts with cold text caches. Wall times varied considerably with
machine load. One additional five-pair run saw 1 MB mounts from 605 ms
to 1.23 s across the two builds. These timings cannot establish exact parity.

## Interruption and latency

The release probe toggles Files eight times. It reverses after four
frames for the first four toggles, then allows each transition to finish.
Each fixture produced 102 animated ticks per run and reached rest. Values
are medians across three runs in milliseconds.

| Fixture | Shortcut through first frame | Subsequent CPU tick | Tick p95 |
| --- | ---: | ---: | ---: |
| 10 KiB target | 0.88 | 0.11 | 0.15 |
| 100 open tabs and files | 5.69 | 0.76 | 1.28 |
| 1 MiB target | 23.15 | 3.27 | 4.33 |

A width change still incurs a synchronous rewrap. The large document's
first frame, edits and navigation exceed the 16.67 ms budget. Moving the
sidebar in paint avoids paying for a different wrap width on every tick.
These CPU measurements exclude hardware input and display latency.

## Wayland and GPU

Niri at 60.003 Hz, AMD RADV Renoir. Rune's ordinary release omits
script tooling. Build a separate optimized probe, then restore the
ordinary release before packaging.

```sh
cargo build --locked --release -p runic-app --features rune/tooling
cp target/release/runic target/runic-probe
just release
RUNIC_BINARY=target/runic-probe python scripts/native_motion.py
python scripts/native_profile.py
```

The native probe repeats the motion replay three times. It samples
process CPU and Linux DRM graphics engine time for 8.5 seconds with
Wayland tracing enabled. It measures successive buffer attaches on the
busiest surface and excludes gaps of 100 ms or more between bursts.
This also excludes long stalls. Buffer submission does not measure
scanout. Some runs yielded no short intervals and were unusable for
cadence. Keep the window visible.

| Optimized run | Intervals | Median / p95 ms | CPU, one core | DRM gfx |
| --- | ---: | ---: | ---: | ---: |
| Effects on, first | 319 | 16.67 / 18.24 | 8.2% | 2.7% |
| Effects on, repeat | 321 | 16.72 / 17.89 | 7.6% | 2.9% |
| Effects off, repeat | 39 | 16.80 / 83.08 | 1.8% | 0.9% |

Static submissions are sparse and include pauses between actions. The
animated median approaches 60 Hz but the tail misses the target. In a
separate unoptimized debug comparison, v0.3.1 and v0.3.2 drew 64 and 237
short intervals with medians of 19.79 and 21.29 ms. CPU rose from 25.3%
to 60.5% of a core and graphics time from 1.7% to 5.6% during interaction.

The optimized GPU headless replay at 860 × 640, scale 1, reported 104
animating frames with CPU p50/p95 of 0.13/0.71 ms. Startup took 29.73 ms
for the first frame. None of the following 156 CPU frames exceeded budget.
See [visual and static checks](rune.md#032-motion-validation).

Three untraced release launches per build gave median settled CPU of 0%
for both over two-second samples. Median RSS/PSS moved from 91,612/60,165
to 92,744/60,635 KiB. The separately extracted build showed 0–2.5% CPU
in short settled samples. Sampling resolution is about 0.5 percentage
points. Existing file watches, session work and caret wakes remain.
The shell adds no polling loop. RSS excludes dedicated GPU allocations.

# v0.3.1 editing and resource measurements

Linux x86_64, AMD Ryzen 7 5700U, Rust 1.99.1, Nix shell with Fontconfig.
Three interleaved release runs per build, median milliseconds. Each cell
gives **mount / midpoint insert / Left**, with one frame per key.

| Bytes | v0.2.5 (716d81d) | v0.3.0 (190d411) | App changes on old pin | v0.3.1 (d494251) |
| ---: | ---: | ---: | ---: | ---: |
| 10,870 | 61.19 / 2.02 / 0.75 | 62.03 / 2.04 / 1.11 | 75.89 / 2.08 / 1.11 | 62.26 / 1.81 / 0.87 |
| 104,352 | 123.63 / 5.46 / 3.65 | 72.85 / 7.40 / 6.03 | 70.95 / 5.93 / 5.42 | 67.23 / 4.47 / 3.35 |
| 1,050,042 | 1206.68 / 51.71 / 38.97 | 700.47 / 71.53 / 64.20 | 667.05 / 60.79 / 53.95 | 626.50 / 43.42 / 31.62 |

For the 1.05 MB fixture this recovers the same-machine v0.2.5 edit and
navigation times and retains the faster initial layout. Compared with
v0.3.0, mount dropped 11%, insertion 39% and navigation 51%. The historical
43.11 ms edit on another CPU remains 0.31 ms faster. Neither event fits
a 16.67 ms frame. The small document still takes about 0.12 ms longer
to navigate than on v0.2.5. The intermediate build used the theme and
presentation changes through daccce0 with 0.3.1 manifests and the original
6e57ad774e Rune pin. The final column includes the new pin and range ordering.

### Rune field isolation

Single release runs of the same standalone probe, insert / Left frame
in ms. Dispatch took less than 8 µs in these runs. No Markdown parsing
or Runic views are involved.

| Field | e53d2ef2 | 6e57ad77 | e6de46ca |
| --- | ---: | ---: | ---: |
| Plain | 2.19 / 0.95 | 1.79 / 0.92 | 1.98 / 1.07 |
| Concealment | 6.60 / 4.83 | 15.99 / 18.97 | 5.98 / 5.24 |
| Spans before fills | 22.95 / 20.11 | 32.82 / 31.18 | 21.26 / 17.09 |
| Fills before spans | 20.53 / 16.62 | 28.48 / 29.37 | 16.73 / 13.67 |

A separate 52,164-range check timed TextEdit::set_concealed and then
display_map on 1,050,042 spaces. Generate four two-byte ranges per 80
bytes at offsets 0, 14, 4 and 8 for 13,041 groups. Clone the ranges
before timing. For ordered input, include sorting by start in the first
timer. The middle sample of 12 ordered runs took 7.58 + 8.96 ms at
6e57ad77 and 1.50 + 2.74 ms at e6de46ca. Unordered input at e6de46ca
still took 6.75 + 3.08 ms. This explains the need for both changes.

### Native Wayland and session resources

Medians of three launches of the optimized binary per fixture, with
DISPLAY unset and WAYLAND_DEBUG=client. Run
`python scripts/native_profile.py target/release/runic 10240` and repeat
with 102400 and 1048576. Each launch opens the generated note. Launch
ends at the first observed surface commit after a buffer attachment.
CPU is a percentage of one core during seconds 0–2 and 3–5 after that
commit without input. RSS and PSS are from smaps_rollup after five
seconds. These measurements include tracing overhead.

| Bytes | Launch ms | Initial CPU | Settled CPU | RSS KiB | PSS KiB |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 10,870 | 114.98 | 8% | 2.5% | 129804 | 98141 |
| 104,352 | 264.00 | 7% | 2.5% | 136376 | 104673 |
| 1,050,042 | 1709.08 | 30.99% | 9% | 208552 | 176827 |

The separate full `just profile` run gave 646.28 / 43.97 / 31.68 ms
for the largest document. The first sample slowed across all stages
including search (73.61 ms edit versus 43.89–43.97 ms in the next two).
The 1.05 MB fixture produces 34,776 spans and 52,164 hidden ranges.
Median parse time was 12.27 ms, presentation 3.36 ms, repeat 2.53 ms.
Bare Rune initial layout was 341.61 ms.

With 100 open 4 KiB notes, the median of three 20-switch means was
4.53 ms in the full profile. In separate session-only processes the
medians were 4.05, 4.99 and 6.45 ms for 0.2.5, 0.3.0 and 0.3.1.
The last group ranged from 5.11 to 7.72 ms with watcher poll times also
increasing. Session-only RSS after switching was 35,776, 37,216 and
37,356 KiB respectively. Tab switching needs further investigation.
No general speedup across every workload is claimed.

A second interleaved session-only check during native validation gave
6.38 / 8.15 / 7.85 ms respectively. Absolute timings changed with load.
In the Rune replay of scripts/edit.json, 8 frames were animating and
52 at rest. The settled appearance captures each had zero animating
frames. App::poll schedules keyed file, session and recovery checks,
returning a view change only when needed. A separate 1 MB Wayland trace
counted two buffer attachments per two-second interval at rest. This
is consistent with periodic redraws, including Rune's caret timer.
It does not establish the cause of all idle CPU usage. The large document's
idle cost remains significant.

### v0.3.1 idle CPU and tab-switching refinement

Same host (Linux x86_64, AMD Ryzen 7 5700U, Rust 1.99.1, Nix shell, Rune
`e6de46ca13`). Measured after memoizing `EditorView::build`, tab items, and
explorer rows with `rune::memo`, caching per-document dirty state and
per-owner marker indices, and removing idle-poll and view-path allocations.

#### Tab switching (100 open 4 KiB notes)

Five interleaved rotated rounds of `profile_session` via
`python scripts/compare.py --session`, reporting medians across
`v0.2.5 (716d81d)`, `v0.3.0 (190d411)`, pre-refinement `v0.3.1 (1b959bd)`,
and the refined build.

| Revision | First frame ms | Switch mean ms | Idle watcher µs | RSS KiB |
| --- | ---: | ---: | ---: | ---: |
| v0.2.5 (`716d81d`) | 25.33 | 4.02 | 1.04 | 35,740 |
| v0.3.0 (`190d411`) | 20.87 | 4.62 | 1.03 | 36,844 |
| v0.3.1 before (`1b959bd`) | 20.52 | 4.60 | 1.03 | 37,144 |
| v0.3.1 refined | **18.05** | **2.41** | **0.95** | **37,064** |

Interleaved measurement isolated the true `v0.2.5 → v0.3.0` regression
(4.02 → 4.62 ms; earlier non-interleaved 6.45–8.15 ms figures reflected
load variance). `v0.3.0` added per-tab close icons, sidebar file icons,
truncation fades, and curved active tabs while rebuilding all 100 tab
subtrees and 100 explorer rows—plus allocating `tab_titles` / `visible_rows`
and byte-comparing all 100 documents in `dirty()`—on every switch. Memoizing
each tab item and tree row with `rune::memo` (using stack-formatted keys),
caching `OpenDocument::dirty()` by `(editor.revision(), doc.saved_gen())`,
and eliminating view-path allocations cut switch mean by **47.5%** vs
`1b959bd` and **40.0%** below `v0.2.5` (full `just profile` switch mean
dropped from 4.53 ms to **2.32 ms**).

#### Editing, navigation, and initial layout (preserved and improved)

Three interleaved rotated rounds of `profile_workloads` via
`python scripts/compare.py` (median ms: **mount / midpoint insert / Left**):

| Bytes | v0.2.5 (`716d81d`) | v0.3.0 (`190d411`) | v0.3.1 before (`1b959bd`) | v0.3.1 refined |
| ---: | ---: | ---: | ---: | ---: |
| 10,870 | 60.37 / 2.25 / 0.75 | 61.16 / 2.07 / 1.29 | 60.13 / 1.81 / 0.86 | 59.61 / 1.84 / 0.89 |
| 104,352 | 123.73 / 5.56 / 3.88 | 70.33 / 6.95 / 6.04 | 67.18 / 4.71 / 3.45 | 64.51 / 4.57 / 3.54 |
| 1,050,042 | 1203.80 / 55.72 / 38.60 | 681.70 / 71.80 / 63.29 | 625.68 / 44.21 / 31.22 | 600.28 / 43.66 / 31.08 |

Wrapping `text_input` inside a lightweight container as the child of
`rune::memo` prevents `BuiltRc::placeholder()` from cloning the rich field
(`String` text, 34,776 spans, 52,164 concealed ranges) on active edits and
navigation. In the full `just profile` run (median of 3 samples), the
1,050,042-byte fixture measured **598.54 / 41.89 / 30.75 ms** (mount /
insert / Left), parse / build / repeat **13.27 / 2.83 / 2.11 ms**, dense
markers **0.72 ms**, and bare Rune 1 MiB layout **338.64 ms**.

#### Native Wayland idle CPU (measured without `WAYLAND_DEBUG`)

Interleaved 3-round comparison of `1b959bd` vs the refined release binary
on native Wayland (`DISPLAY` and `WAYLAND_DEBUG` unset), measuring settled
idle CPU during seconds 3.5–8.5 and `/proc/PID/smaps_rollup` RSS/PSS:

| Bytes | Before CPU (`1b959bd`) | After CPU (refined) | Before RSS / PSS KiB | After RSS / PSS KiB |
| ---: | ---: | ---: | ---: | ---: |
| 10,870 | 0.60% | **0.20%** | 132,100 / 97,262 | 129,256 / 94,354 |
| 104,352 | 2.00% | **1.60%** | 135,412 / 100,600 | 137,452 / 102,641 |
| 1,050,042 | 5.00% (4.0–7.4%) | **1.80%** (1.6–2.6%) | 204,516 / 169,464 | 194,548 / 159,671 |

Updated `scripts/native_profile.py` (3-launch medians on the refined
release binary; launch-to-commit traced with `WAYLAND_DEBUG=client`,
initial 0–2 s and settled 3–5 s idle CPU and RSS/PSS measured in a
separate untraced process without `WAYLAND_DEBUG`):

| Bytes | Launch ms | Initial CPU (untraced) | Settled CPU (untraced) | RSS KiB | PSS KiB |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 10,870 | 58.54 | 0.5% | 0.5% | 132,376 | 97,552 |
| 104,352 | 138.11 | 0.5% | 0.5% | 139,824 | 104,991 |
| 1,050,042 | 848.93 | 8.5% | 1.5% (1.0–1.5%) | 196,140 | 161,347 |

#### Idle CPU attribution: Runic vs Rune (`e6de46ca13`)

Release `rune/frame-profile` (`RUNE_FRAME_LOG`) traces isolated every
source of idle activity without Wayland tracing overhead:

- **Resolved Runic bottlenecks**:
  - **Unchanged editor rebuilds**: Before refinement, any `view()` commit
    on a 1 MiB document re-ran `presentation::build`, `.conceal()` (52,164
    ranges), and `.spans()` (34,776 spans), spending **45–56 ms** in
    `view()` alone. Memoizing `EditorView::build` with `rune::memo`
    dropped unchanged 1 MiB `view()` time to **0.09–0.17 ms** (~400×
    faster) and `layout` to **0.01–0.02 ms**, reducing settled 1 MiB idle
    CPU by 64% (5.0% → 1.8% interleaved; 9% traced → 1.5% untraced in
    `native_profile.py`).
  - **Idle polling allocations**: `App::poll_files` (150 ms) takes ~1 µs
    of nonblocking `inotify` read with no redraw when quiet. `App::poll_session`
    (1.0 s) previously allocated a fresh `Snapshot` every second to check
    for changes; `App::matches_snapshot` now compares in place with zero
    heap allocations when unchanged.
- **Unresolved upstream Rune limitations (`e6de46ca13`, untouched)**:
  - **Visible & focused caret blink**: Rune's caret timer fires every
    0.600 s until its 10 s `DEFAULT_IDLE_TIMEOUT_SECS` on the in-place
    fast path (`view=0.00 ms`, `commit=0.00 ms`, `paint=0.10 ms`,
    `upload=1.0–1.5 ms`, `total=1.6–2.4 ms`, ~0.3–0.5% CPU). Once
    unfocused or past the blink timeout, a settled visible window draws
    zero frames.
  - **Occluded / background-throttled Wayland surface**: When the
    compositor throttles `wl_surface.frame` to ~1 Hz while a frame or
    animation is pending, Rune's 250 ms `TIMER_FRAME_STALL` marks
    `live_visible(false)` and each 1 Hz `wl_callback.done` restores
    `live_visible(true)` and triggers `settle_reveal()` (`why=['dirty',
    'settle', 'instant']`), sustaining a ~0.8–1.0 Hz full-commit/paint
    cycle. Runic memoization eliminated the ~48–56 ms `view()`
    amplification, leaving Rune's ~3.1–5.0 ms paint, ~1.0–1.9 ms commit,
    and ~0.7–0.8 ms upload (~7–10 ms per cycle, ~1–2% CPU on 1 MiB).
  - **Active 1 MiB edit/navigation**: Full-document reparse (~13 ms) and
    Rune's full-field decorated layout (~28–31 ms) still exceed the
    16.67 ms (60 Hz) frame budget.

### Reproduction and attribution

Use the same Nix shell, release settings, host and power mode throughout.
For each revision extract a clean tree with `git archive REV | tar -x -C DIR`.
Build each separately with `cargo test --release --workspace --locked --no-run`.
Keep the resulting runic-app test binaries separate. Wait for all builds
to finish. From the candidate checkout run the following, substituting
the paths printed by Cargo.

```sh
python scripts/compare.py "$V025" "$V030" "$APP_ONLY" "$V031"
python scripts/compare.py --session "$V025" "$V030" "$BEFORE" "$V031"
just profile
python scripts/native_profile.py target/release/runic 1048576
```

The [comparison](../scripts/compare.py) rotates the starting binary over
three rounds, using fresh XDG config and state for every process. The
[fixture](../crates/runic-edit/src/workload.rs) and profile_workloads are
unchanged. Each run mounts a 500 × 320 Runtime, places the caret at the
UTF-8 midpoint, inserts one character and averages three Left keys.
Timings include the frame. They exclude compositor and physical latency.
Normal desktop activity and frequency changes can affect these short runs.

The [Rune-only test](../crates/runic-app/src/rune_probe.rs) uses a separate
1,040,012-byte field. To compare an older release, copy just that file
into its runic-app/src and include it as a test module, or compile the
file with rustc --test -O --edition 2024 against that build's Rune rlib.
Run the test binary with `profile_rune_events --ignored --nocapture
--test-threads=1`. It checks the insertion and resulting caret. The first
timing measures key dispatch, the second measures the Runtime frame.
The field has 16,000 repeated lines surrounding an undecorated insertion
line. Variants add 32,000 concealed ranges, then 32,000 spans and 4,000
line fills. The last two build the same field in different setter order.

The [pin investigation](rune.md) identified two costs. Rune was sorting
already canonical display transforms through a general heap sort, and
Runic was making Rune flatten decorations twice. The editor now supplies
ordered ranges and adds spans last. It also computes owner activation
during the element walk, skips hybrid work in source mode and only checks
for search-driven reveal when there are matches. It no longer materializes
an optional range per marker. Exact source equality still gates parse reuse.
Theme resolution happens at configuration boundaries. Selection, focus,
search and appearance are read for every view.

The frame probe includes layout and paint preparation. It does not isolate
GPU raster time or attribute all first-layout gains to a single change.
No editor timer or animation loop was added. Rune still remaps the entire
decorated field, and changing bytes requires a full Markdown parse.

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
