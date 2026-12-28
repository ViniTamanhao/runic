# Runic Edit in another Rune app

The [fixture manifest](../examples/external/Cargo.toml) uses local 0.3.4 libraries and Rune `e6de46ca13` without patches.

The [two-pane application](../examples/external/src/main.rs) has its own
[workspace](../examples/external/Cargo.toml) and lockfile. From a Runic checkout,
run `just external-build`, `just external` or `just integration`.
The last command runs library tests, checks the independent graph, exercises
both panes headlessly and verifies strict UTF-8 script I/O under non-UTF-8
locales. `just docs` generates local API documentation.

![Separate light and dark documents](images/external.png)
![Independent Find queries and active matches](images/external-find.png)

## Start outside this checkout

Use Rust 1.99.1 (edition 2024, resolver 3), Git, a C linker, Wayland,
xkbcommon and a Vulkan driver. On Ubuntu install build-essential, git,
libfontconfig1, libwayland-client0, libxkbcommon0, libvulkan1 and mesa-vulkan-drivers.
Use a graphical Wayland session for a window. The desktop portal and a file
chooser are only needed by hosts requesting dialogs.

Create a directory with the following Cargo.toml and paste the
[minimal host](editor-api.md#minimal-host) into src/main.rs. Replace RUNIC_COMMIT with the full SHA of the Runic checkout you are integrating. For an unpublished branch, use the absolute `file:///path/to/runic` Git URL of your local clone. Keep the Runic revision identical for both libraries. Copy the Rune revision from that commit's manifest.

```toml
[workspace]
resolver = "3"

[package]
name = "external-editor"
version = "0.3.4"
edition = "2024"
rust-version = "1.99.1"
publish = false

[dependencies]
runic-edit = { git = "https://github.com/ViniTamanhao/runic.git", rev = "RUNIC_COMMIT" }
rune = { git = "https://github.com/anomalyco/rune", rev = "e6de46ca13a64b4b0752975fc340ef12ca01b518", default-features = false, features = ["embedded-fonts", "desktop-shell", "png", "devtools", "cpu-boot", "metal-backend", "metal-wgsl-compiler", "wayland-csd-title"] }

[profile.dev]
debug = 0
```

```sh
cargo build
cargo tree -i rune
cargo run --locked
```

Commit the consumer's Cargo.lock. For local development replace the
`runic-edit` line with the path line in the fixture, adjusting the relative path
to your clone. Build once to update the lock after changing sources. For a
Markdown-only program use just the following dependency, with no Rune patches.

```toml
[dependencies]
runic-markdown = { git = "https://github.com/ViniTamanhao/runic.git", rev = "RUNIC_COMMIT" }
```

Cargo reads the libraries' workspace metadata from their checkout. It resolves
dependencies using the consumer's lock. Remove legacy Rune patches from the consumer workspace root.
Keep Rune's URL and full rev identical across direct and transitive uses.
Different sources can produce incompatible Rune types. Check for one Rune
with `cargo tree -i rune` and inspect unified features with
`cargo tree -e features -i rune`. The engine selects `text-edit` and `text-full`.
The fixture enables desktop hosting, fonts, rendering backends and snapshot tooling.
Add `x11` for X11. Keep host features in the application manifest.

## Wire the host

1. Store one `Editor::new(markdown)` per live document. Read `source()` to
   borrow committed bytes. Keep paths, save baselines and recovery in the host.
2. For two fields, use `EditorConfig::named("Draft")` and `EditorConfig::named("Notes")`.
   Set label, placeholder, padding and max_width using struct update syntax as
   in [Pane::new](../examples/external/src/main.rs). Call `set_mode` before
   mounting and `set_theme(Some(Theme::new(true)))` for a dark override.
3. Key the scroll parent with the configured viewport. Mount
   `ed.view(access, theme).on_change(callback).build()` in that parent.
   Use a stable accessor to the same editor and request initial focus on mount.
4. Rune routes Ctrl+B and other formatting shortcuts to the focused document.
   The example also binds Ctrl+J to `insert` and Ctrl+Shift+1 to
   `execute(Command::SetHeading(1))`. Observe direct calls by comparing
   `revision()` before and after. Use the callback for interactive edits.
   See the [event table](editor-api.md#change-observation-in-014).
5. Route preview keys to the focused editor or query only. Open Find with
   `open_search(tx)`, render `search_input` while open, and forward navigation
   to `handle_search_key`. Enter advances, Shift+Enter goes back and Esc closes.
   For programmatic search call `set_search_query`, read `search().matches()`
   and navigate with `next_match(tx)` or `prev_match(tx)`.

The graphical engine is Rune-native. The API is experimental. Registry
installation, other GUI frameworks and workspace management are unsupported.

For a local Git check, copy the fixture source and both Cargo files outside
the repository, replace the path dependency with the local Git URL and full
commit above, then run `cargo check`, `cargo test --locked` and
`cargo tree --locked -i rune`. Verify that the consumer lock records the
candidate commit for both libraries. Keep this temporary lock separate from
the committed path fixture. The host needs no new features for list wrapping.

The Linux check at `a404faa` used a fresh directory under /tmp. Both
consumer tests passed. The inverse dependency tree showed one Rune at
`e6de46ca13`, with the host and Git-sourced runic-edit as direct consumers.
Neither runic-app nor rfd appeared in the independent lock. The path fixture
separately rendered both Find inputs and retained distinct query histories.
