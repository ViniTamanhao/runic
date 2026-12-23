# Contributing

Follow the [setup](../README.md#develop) and read [architecture](architecture.md) before editing. The direct-to-main exception ends with v0.0.1.

1. Start from current main on a descriptive branch such as `feat/parse-headings`, `fix/unicode-selection`, `docs/linux-setup` or `refactor/field-layout`.
2. Keep each commit atomic and buildable. Use Conventional Commits, for example `fix(edit): preserve selection across wrapped lines`. Explain the reason for non-obvious changes in the body. Separate unrelated cleanup and dependency upgrades.
3. Add a regression test for every editing change. Test semantic ranges in runic-markdown and event routing with Rune's Runtime. Format with `just fmt`, then run `just check`. This checks pins, formatting, Clippy with warnings denied, compilation, workspace tests and headless replay. Desktop CI checks the same stages independently of the local Nix shell. Verify both lockfiles with the upstream checker even when Rune has no patches.
4. For UI work inspect PNGs and trees as described in [Rune validation](rune.md). Exercise changed flows natively when possible. Record which environment was used and any untested behavior.
5. Update affected docs and open a focused pull request with a Conventional Commit title. Describe the problem, approach, tradeoffs, test results and remaining risks. Include a checklist of observable acceptance criteria, such as “Shift+Left selects one visible grapheme after a line break.” Attach before and after images for visual changes. Require passing checks and satisfied criteria before merging.

Justify new dependencies against existing primitives, cost and maintenance. Keep shared versions at the workspace root, commit Cargo.lock and use locked builds. Propose toolchain or Rune upgrades explicitly and review them separately using the [upgrade procedure](rune.md). Preserve a minimal reproduction for upstream limitations. Document the affected revision, impact and any deferred work.

For file changes test failures against isolated temporary files. Run the [native replay and visual checks](rune.md#reproduce-the-checks-on-linux) when a desktop is available. Run `just package` and `just verify-package`, then launch a separate extraction outside the checkout. Use [native CI artifacts](distribution.md) for distribution. Packaging includes Cargo.lock and discovers dependency notices at crate roots. Review completeness and project licensing before redistribution. Do not publish, push, tag or merge without authorization.

## Development environment and pins

Use the development shell for all commands in these guides. Run `just --list` to list recipes from the [justfile](../justfile). For a shorter feedback loop run `just test` or `just lint`. Before opening a PR, run `just check`, `just integration` and `just docs` separately.

- [flake.lock](../flake.lock) pins nixpkgs and rust-overlay to exact revisions and content hashes. The overlay reads [rust-toolchain.toml](../rust-toolchain.toml) for Rust 1.99.1, rustfmt and Clippy. Review and commit intentional pin changes separately. Re-enter the shell or run `direnv reload` after changing pins.
- Cargo resolves Rust dependencies separately. Keep the workspace and `examples/external` lockfiles committed. Use `just pins` to verify both against the Rune revision and submodule. Follow the [Rune upgrade procedure](rune.md) for coordinated changes.
