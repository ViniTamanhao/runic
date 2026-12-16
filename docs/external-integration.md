# Runic Edit in another Rune app
For the 0.2.4 checkout use the [fixture manifest](../examples/external/Cargo.toml) with Rune e53d2ef2f and no patches. The private tag example below retains its matching older Rune graph. Change that example only after an authorized tag has passed a fresh external build and replay.

The [two-pane application](../examples/external/src/main.rs) has its own
[workspace](../examples/external/Cargo.toml) and lockfile. From a Runic checkout,
run `mise run external-build`, `mise run external` or `mise run integration`.
The last command runs library tests, checks the independent graph and exercises
both panes headlessly. `mise run docs` generates local API documentation.

![Separate light and dark documents](images/external.png)
![Independent Find queries and active matches](images/external-find.png)

## Start outside this checkout

Use Rust 1.99.1 (edition 2024, resolver 3), Git, a C linker, Wayland,
xkbcommon and a Vulkan driver. On Ubuntu install build-essential, git,
libwayland-client0, libxkbcommon0, libvulkan1 and mesa-vulkan-drivers.
Use a graphical Wayland session for a window. The desktop portal and a file
chooser are only needed by hosts requesting dialogs.

Create a directory with the following Cargo.toml and paste the
[minimal host](editor-api.md#minimal-host) into src/main.rs. The private
repository requires SSH access. Use your authorized Git identity or SSH agent.
The pin below targets the finalized `v0.1.4` release tag; Cargo records the
exact commit in `Cargo.lock`, or you can pin that full `rev` directly. Keep
the exact same Runic tag or revision for both libraries.

```toml
[workspace]
resolver = "3"

[package]
name = "external-editor"
version = "0.1.4"
edition = "2024"
rust-version = "1.99.1"
publish = false

[dependencies]
runic-edit = { git = "ssh://git@github.com/ViniTamanhao/runic.git", tag = "v0.1.4" }
rune = { git = "https://github.com/anomalyco/rune", rev = "ab451bd21766c6e706ce33dbe2a74636c4eac031", default-features = false, features = ["embedded-fonts", "wayland-csd-title"] }

[profile.dev]
debug = 0

[patch.crates-io]
winit = { git = "https://github.com/anomalyco/rune", rev = "ab451bd21766c6e706ce33dbe2a74636c4eac031" }
sctk-adwaita = { git = "https://github.com/anomalyco/rune", rev = "ab451bd21766c6e706ce33dbe2a74636c4eac031" }
parley_engine = { git = "https://github.com/anomalyco/rune", rev = "ab451bd21766c6e706ce33dbe2a74636c4eac031" }
wgpu-hal = { git = "https://github.com/anomalyco/rune", rev = "ab451bd21766c6e706ce33dbe2a74636c4eac031" }
naga = { git = "https://github.com/anomalyco/rune", rev = "ab451bd21766c6e706ce33dbe2a74636c4eac031" }
```

```sh
export CARGO_NET_GIT_FETCH_WITH_CLI=true
mise exec rust@1.99.1 -- cargo build
mise exec rust@1.99.1 -- cargo tree -i rune
mise exec rust@1.99.1 -- cargo run --locked
```

Commit the consumer's Cargo.lock. For local development replace the
`runic-edit` line with the path line in the fixture, adjusting the relative path
to your clone. Build once to update the lock after changing sources. For a
Markdown-only program use just the following dependency, with no Rune patches.

```toml
[dependencies]
runic-markdown = { git = "ssh://git@github.com/ViniTamanhao/runic.git", tag = "v0.1.4" }
```

Cargo reads the libraries' workspace metadata from their checkout. It resolves
dependencies using the consumer's lock and only applies patches from the
consumer workspace root. Put the five entries there even for a nested app.
Keep Rune's URL and full rev identical across direct and transitive uses.
Different sources can produce incompatible Rune types. Check for one Rune
with `cargo tree -i rune` and inspect unified features with
`cargo tree -e features -i rune`. The engine requests no optional Rune features.
This host enables fallback fonts and a titled Wayland frame. A host supplying
fonts and its own window decorations can omit those features (the Adwaita
patch can then be unused). Add `x11` for X11. Avoid enabling Rune defaults
unless you need that wider feature set.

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
