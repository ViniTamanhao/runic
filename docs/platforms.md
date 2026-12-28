# Platform Architecture, Support Matrix & Guarantees (v0.3.4)

Runic keeps `runic-markdown` pure and platform-independent, keeps `runic-edit` independently embeddable across desktop OSes, and isolates OS-specific filesystem, watcher, storage, and shortcut policies behind `crates/runic-app/src/platform.rs` and `crates/runic-app/src/watcher.rs`.

## Support Matrix

CI entries describe the configured jobs. NixOS 26.11 x86_64 Wayland scripted windows verified UTF-8 save, recovery after SIGKILL, unavailable portal handling, restart, external reload and navigation. Separate headless runs checked editor and Find snapshots. Physical input, a dedicated Xorg session and the [Apple Silicon checklist](manual-testing.md#native-macos-apple-silicon-checklist-v034) remain open.

| Target | Scope | Automated Validation | Desktop Validation | Status |
| --- | --- | --- | --- | --- |
| Linux `x86_64` | Full desktop app (`runic-app`) + engine | CI (`ubuntu-24.04`), unit/Runtime/headless/package | Scripted Wayland and X11 clients on NixOS | **Supported (reference)** |
| macOS Apple Silicon (`aarch64-apple-darwin`, macOS 13.0+) | Full desktop app (`runic-app`) + engine + `Runic.app` | Local cross-target `clippy --all-targets -D warnings`; CI (`macos-15` full test/headless/package) | Pending human verification on Apple Silicon hardware (see [manual-testing.md](manual-testing.md)) | **Implemented; pending native macOS desktop sign-off** |
| Windows `x86_64` | Engine only (`runic-markdown`, `runic-edit`, `examples/external`) | Local cross-target `clippy --all-targets -D warnings`; CI (`windows-2025` tests + external replay) | N/A (`runic-app` out of scope) | **Engine validated (not a Windows desktop app)** |
| macOS Intel (`x86_64-apple-darwin`) | Full desktop app compilation target | Scheduled/dispatch CI (`macos-15-intel` `cargo check`) | Not validated | **Compilation-only until exercised** |
| Linux `aarch64` (`aarch64-unknown-linux-gnu`) | Full desktop app compilation target | Scheduled/dispatch CI (`ubuntu-24.04-arm` `cargo check`) | Not validated | **Compilation-only until exercised** |

## Platform-Specific Boundaries (`runic-app`)

### Filesystem Safety & Durability
- **No-symlink opens**: Linux uses `openat2(..., RESOLVE_NO_SYMLINKS)`. macOS uses `openat(..., O_NOFOLLOW_ANY)`.
- **Atomic saves & conflict protection**:
  - Replacement saves use `RenameFlags::EXCHANGE` (`RENAME_EXCHANGE` on Linux; `RENAME_SWAP` via `renameatx_np` on macOS) so any racing external writer's inode remains preserved at the temporary path if validation or directory sync fails.
  - New-file / Save As / explorer rename/move use `RenameFlags::NOREPLACE` (`RENAME_NOREPLACE` on Linux; `RENAME_EXCL` via `renameatx_np` on macOS). Volumes that do not support exclusive/exchange renames (`ENOTSUP`/`NOSYS`) fail safely instead of silently overwriting.
  - Partial-success explorer operations (`create_file`, `create_dir`, `rename_entry`, `move_entry`, `delete_entry`) reconcile workspace state and open-document paths even if a post-mutation directory sync fails, surfacing a durability warning.
- **Durability**: Linux calls `fsync` (`File::sync_all`). macOS requests `F_FULLFSYNC` (`rustix::fs::fcntl_fullfsync`) and falls back to `fsync` only when the filesystem returns `ENOTSUP`, `EINVAL`, or `ENOTTY`.
- **Metadata & ACL safety**:
  - Linux inspects extended attributes (`listxattr`/`getxattr`), allowing only matching `security.selinux` labels and refusing all other xattrs/POSIX ACLs.
  - macOS inspects extended attributes (`flistxattr_query`, covering resource forks, Finder info, quarantine) and extended ACLs (`acl_get_fd_np(fd, ACL_TYPE_EXTENDED)`), refusing in-place replacement rather than silently stripping metadata.

### Filesystem Monitoring
- **Linux**: `inotify` (`CLOEXEC | NONBLOCK`) watching workspace directories and standalone document parents.
- **macOS**: Native CoreServices `FSEvents` (`kFSEventStreamCreateFlagFileEvents | NoDefer | WatchRoot`) on a dedicated libSystem dispatch queue (zero extra Cargo crates). Exact filesystem bytes are preserved via `CFStringCreateWithFileSystemRepresentation` / `OsStr::from_bytes`. Overflow, dropped events, mount/unmount, and root changes trigger a full structural rescan.
- **Shared policy**: Both platforms debounce events (`0.12s`), never poll the workspace on idle ticks, invalidate search caches, and preserve explicit reload (external changes never silently overwrite a live editor buffer).

### Native Application Directories
- **Linux**:
  - Global config: `$XDG_CONFIG_HOME/runic/config.toml` (default `~/.config/runic/config.toml`)
  - Machine state / sessions / recovery: `$XDG_STATE_HOME/runic/{state.json,sessions/,recovery/}` (default `~/.local/state/runic/...`)
- **macOS**:
  - Global config: `~/Library/Application Support/Runic/config/config.toml`
  - Machine state / sessions / recovery: `~/Library/Application Support/Runic/state/{state.json,sessions/,recovery/}`
  - Explicit absolute `XDG_CONFIG_HOME` / `XDG_STATE_HOME` overrides remain honored on macOS so automated tests and headless replays stay isolated from real user data.
- **Portable workspace config**: `<workspace>/.runic/config.toml` is identical and portable across Linux and macOS.

### Keyboard Conventions & Native Integration
- Rune's `Key::Command(c)` maps automatically to `⌘` on macOS and `Ctrl` on Linux/Windows for primary shortcuts (New, Open, Save, Save As, Close Tab, Quit, Undo/Redo, Clipboard, Find, Formatting, Quick Open, Workspace Search).
- Tab cycling uses `Ctrl+Tab` / `Ctrl+Shift+Tab` on macOS (avoiding conflict with macOS `⌘+Tab` app switching) and `Ctrl+Tab` on Linux.
- Shortcut hint labels adapt via `platform::PRIMARY_MOD_LABEL` (`⌘` on macOS, `Ctrl+` on Linux).
- `runic-app` enables Rune's `macos-standard-menus` (no-op off macOS) and `.on_open_files` for Finder "Open With" and Dock file/folder drops.

## Known Platform Limitations & Residual Debt
- Native macOS physical desktop behavior (Metal rendering, Retina HiDPI, trackpad inertia, macOS IME, `NSOpenPanel`/`NSSavePanel`, Gatekeeper launch) requires human verification on Apple Silicon hardware; CI runs headless CPU-first validation (`RUNE_CPU_FIRST=only`).
- `runic-app` does not target Windows in v0.3.4; only `runic-markdown`, `runic-edit`, and `examples/external` are validated on Windows.
- Case-insensitive / Unicode-normalizing APFS volumes: Runic preserves exact filesystem bytes in session/recovery metadata and relies on kernel `RENAME_EXCL` / `RENAME_SWAP` collision checks rather than lossy string normalization.
- Large-document initial layout (~557 ms for 1 MiB in Hybrid, ~309 ms in bare Rune) remains dominated by upstream Rune text layout (see [performance.md](performance.md)).

## Surface effects in 0.3.2

Rune's `BlurPolicy::Auto` permits in-app backdrop sampling on supported
hardware and excludes CPU rendering, software tiers, GL and reduced
transparency. Runic uses opaque paper on those paths. The test Niri
session advertised `ext_background_effect_manager_v1` version 1 and
60.003 Hz. That protocol concerns the desktop behind a window. Runic keeps
the window opaque and requests no compositor blur. The menu samples only
Runic content. Physical macOS changes to Reduce Motion and Reduce
Transparency, Metal output and native dialogs still need device testing.
Windows coverage remains engine and independent host only.

## 0.3.4 validation boundary

The candidate ran on NixOS 26.11 x86_64. Native debug replays exercised
Wayland with DISPLAY unset and the X11 client path with WAYLAND_DISPLAY
and WAYLAND_SOCKET unset. The latter uses the available display in this
session and does not establish a separate physical Xorg desktop test.
Both exercised save, failure dialogs and real process termination, including
two dirty tabs. Recovery inspection used a separate headless process.
Only the Wayland replay exercised restart, external reload and workspace search.
The 27 headless configurations per build and AccessKit assertions measure
layout and semantics independently of physical input and assistive technology.

The local topic branch has no hosted CI result. Linux, Apple Silicon and
Windows engine jobs remain required. Extended targets retain their scheduled
and manual jobs. Physical Apple Silicon, VoiceOver and Orca remain open.
See [manual sign-off](manual-testing.md#034-sign-off).
