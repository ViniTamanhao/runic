# PR: v0.2.4 — Cross-Platform Foundations & Technical Hardening

## Summary
Closes the v0.2.x early-alpha architectural foundation by upgrading Rune to `e53d2ef2f`, introducing a narrow OS boundary in `runic-app` with full native macOS (Apple Silicon) support alongside Linux, establishing cross-platform GitHub CI (Linux desktop, macOS Apple Silicon desktop, Windows engine, and extended targets), adding native `Runic.app` bundle packaging, hardening partial-success explorer mutations, and addressing measured search/presentation performance bottlenecks.

## Commits on `feat/cross-platform-foundations`
1. `5d90102` — `docs(platforms): audit desktop assumptions and define acceptance gates`
2. `961b361` — `test: profile repeatable workloads and wait for committed recovery bytes`
3. `566cb5f` — `chore(deps): upgrade Rune pin to e53d2ef2f and remove legacy patches`
4. `c4fb338` — `feat(app): add cross-platform OS boundary and native macOS support`
5. `398b6bc` — `ci(packaging): add cross-platform CI workflow and macOS .app packaging`
6. `7686fbc` — `perf(edit,app): optimize dense search presentation, warm workspace search, and post-sync explorer reconciliation`
7. Final stabilization commit — `chore(release): align v0.2.4 version metadata and documentation`

## Rune Upgrade
- **Old pin**: `ab451bd21766c6e706ce33dbe2a74636c4eac031`
- **New pin**: `e53d2ef2f1d1ad4a4c577bcc45384ec4edf9d7ef` (includes upstream PR #8581 bidirectional line cursor fix and PR #8577 IME display mapping fix)
- **Dependency graph**: Removed all 5 legacy `[patch.crates-io]` overrides (`winit`, `sctk-adwaita`, `parley_engine`, `wgpu-hal`, `naga`) from both `Cargo.toml` and `examples/external/Cargo.toml`. Workspace `Cargo.lock` shrank from 408 to 84 packages. Zero new third-party crates added for macOS support (FSEvents and ACL checks bind directly to macOS system frameworks `CoreServices`, `CoreFoundation`, and `libSystem`).
- **Feature selection**: Enabled Rune's `devtools` feature in host manifests so `--script`/`--tree`/`--snap` debug headless tooling works while staying compiled out of release builds; enabled `macos-standard-menus` in `runic-app`.

## Architectural Decisions & Filesystem Safety
- Dependency direction preserved: `runic-app → runic-edit → runic-markdown`.
- Narrow OS boundary in `crates/runic-app/src/platform.rs`:
  - **Symlink protection**: Linux `openat2(RESOLVE_NO_SYMLINKS)` / macOS `openat(O_NOFOLLOW_ANY)`.
  - **Atomic saves**: `RenameFlags::EXCHANGE` (`RENAME_EXCHANGE` / `RENAME_SWAP`) and `RenameFlags::NOREPLACE` (`RENAME_NOREPLACE` / `RENAME_EXCL`), failing safely on `ENOTSUP`/`NOSYS`.
  - **Durability**: Linux `fsync` / macOS `F_FULLFSYNC` (`rustix::fs::fcntl_fullfsync`, falling back to `fsync` only on `ENOTSUP`/`EINVAL`/`ENOTTY`).
  - **Metadata safety**: Linux `listxattr`/`getxattr` (preserving matching `security.selinux` only); macOS `flistxattr_query` + `acl_get_fd_np(ACL_TYPE_EXTENDED)` refusing in-place overwrite when xattrs, resource forks, or extended ACLs exist.
  - **Watcher**: Linux `inotify` preserved; macOS native CoreServices `FSEvents` (`FileEvents | NoDefer | WatchRoot`) on a dedicated dispatch queue with exact filesystem byte paths and overflow/root-change full rescans.
  - **Storage**: Linux `$XDG_CONFIG_HOME` / `$XDG_STATE_HOME` unchanged; macOS `~/Library/Application Support/Runic/{config,state}` (honoring explicit absolute XDG overrides for test isolation).
  - **Shortcuts & UX**: `Key::Command` (`⌘` on macOS, `Ctrl` on Linux), `Ctrl+Tab` tab cycling on macOS (preserving `⌘+Tab`), `platform::PRIMARY_MOD_LABEL`, `macos-standard-menus`, and `.on_open_files`.

## CI Coverage Matrix (`.github/workflows/ci.yml`)
- **Required on PR / `main`**:
  - `desktop (ubuntu-24.04)`: pins, fmt, clippy, build, tests, headless smoke, external integration, rustdoc.
  - `desktop (macos-15, arm64)`: pins, fmt, clippy, build, tests, CPU-first headless smoke, external integration, rustdoc, `Runic.app` packaging & verification (`plutil`, `codesign --verify`, `lipo -verify_arch arm64`).
  - `engine (windows-2025)`: `runic-markdown` + `runic-edit` tests & clippy, `examples/external` tests & headless replay.
- **Extended (`schedule` / `workflow_dispatch`)**:
  - Release-mode workspace tests + profiling (locally via `just profile`) + Linux & macOS package artifact uploads.
  - `macos-15-intel` and `ubuntu-24.04-arm` workspace `cargo check --all-targets`.

## Performance Results (Stage B → Stage E, same sandbox environment, median of 3 release samples)
- `profile_dense_markers` (`runic-edit` presentation): **27.11 ms → 0.91 ms** (~30× faster, `O(M log H)` binary search over sorted search hits).
- `5000 target repeat` (warm 5,000-file content search): **244.40 ms → 32.48 ms** (7.5× faster, reusing `statat` metadata on cache hits).
- `100 target repeat`: **4.71 ms → 0.41 ms** (11.4× faster).
- `100 smp0 repeat` / `5000 smp0 repeat`: **5.05 ms → 0.35 ms** (14.5×) / **29.77 ms → 18.82 ms** (1.58×).
- Upstream Rune 1 MiB bare layout remains >50% of 1 MiB mount cost (657 ms host / 838 ms sandbox) and is documented in [docs/performance.md](performance.md).

## Validation & Pending Checks
- **Passed locally (Linux x86_64)**:
  - `scripts/check_pins.py`, `cargo fmt --check` (workspace + external), `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` (94 tests + 2 doctests), `scripts/smoke.py` (inspected `find.png`), `examples/external` clippy/test + `scripts/external.py` (inspected `external-find.png`), `cargo doc --locked --no-deps`, Linux `package.py` + `verify_package.py`.
  - Cross-target offline `cargo clippy --all-targets --locked -- -D warnings`: **passed** for `aarch64-apple-darwin` (full workspace) and `x86_64-pc-windows-gnu` (`runic-markdown` + `runic-edit`).
- **Pending / Unavailable locally**:
  - Native macOS CI run (`macos-15`) and Windows engine CI run (`windows-2025`) will execute once the branch is pushed and PR opened (no push performed without authorization).
  - Physical Apple Silicon macOS desktop verification (Metal rendering, Retina HiDPI, trackpad, macOS IME, `NSOpenPanel`/`NSSavePanel`, Gatekeeper launch) requires human verification using the checklist in [docs/manual-testing.md](manual-testing.md).

## Release Readiness Assessment
- **Implementation**: Complete for v0.2.4 on `feat/cross-platform-foundations`.
- **Release gate before tagging `v0.2.4`**: Push branch with user authorization, confirm green GitHub Actions across `ubuntu-24.04`, `macos-15`, and `windows-2025`, and complete the physical Apple Silicon macOS manual verification checklist.
