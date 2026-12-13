# Runic.md

Runic.md is a native Linux Markdown editor in development. The goal is a small, responsive place to write in plain files you own, built with Rust and [Rune](https://github.com/anomalyco/rune).

**v0.0.3 edits in memory. Closing the window discards edits.** Click the sample to write. Hybrid mode styles Markdown as you type and accents the syntax around your caret or selection. Choose Source to accent every recognized marker. Both keep delimiters selectable, with the same typography and undo history. The page follows your system's light or dark appearance. See [design and visibility rules](docs/design.md).

Use Enter for a new line, arrows to move, Shift+arrows to select, Backspace or Delete to erase, Ctrl+A to select all, Ctrl+C/X/V for the clipboard and Ctrl+Z / Ctrl+Shift+Z for undo and redo. Scroll with the wheel. See [Rune findings](docs/rune.md) for Unicode behavior and validation limits.

## Run on Linux

Use Git, a C linker (GCC), curl, [mise](https://mise.jdx.dev/) (tested with 2026.12.7), and a working Vulkan driver. On Ubuntu 24.04 the following includes Mesa software rendering for headless runs.

```sh
sudo apt-get install git build-essential curl libxkbcommon0 libxkbcommon-x11-0 libwayland-client0 libvulkan1 mesa-vulkan-drivers
```

From the repository root, review `mise.toml` before trusting it. The initial install and build need network access. Cargo fetches its own copy of Rune.

```sh
git submodule update --init references/rune
mise trust
mise install
mise run check
mise run run
```

The last command opens a desktop window. For individual steps use `mise run` with `pins`, `fmt` (writes), `format-check`, `lint`, `build`, `test` or `smoke`. The smoke test writes a PNG and element tree under `target/smoke/` without opening a window.

Read the [vision](docs/vision.md), [roadmap](docs/roadmap.md), [architecture](docs/architecture.md), [Rune findings](docs/rune.md) and [contributor guide](docs/contributing.md). Agents must follow [AGENTS.md](AGENTS.md).
