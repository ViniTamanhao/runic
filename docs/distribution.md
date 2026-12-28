# Distribution review for v0.3.4

Build locally with `just package` and verify in an isolated extraction directory with `just verify-package`.

Build distributable archives with the manual desktop CI workflow on Ubuntu and macOS using host toolchains. Only manual runs upload archives. Both desktop jobs package and verify on pull requests. Keep session data, drafts and local PR notes out of the archive.

## Linux (`x86_64-unknown-linux-gnu`)

The Nix development shell produces a local test build with a Nix store loader and library paths. Do not redistribute that archive as a portable Linux build. The Ubuntu job checks the system loader and rejects Nix store linkage. The resulting binary still requires compatible glibc and desktop libraries.

Produces `target/dist/runic-0.3.4-linux-x86_64.tar.gz` and `.sha256`. Unpack to a fresh directory outside the checkout, verify `sha256sum -c`, and run `python scripts/native_profile.py /absolute/path/to/extracted/runic` under Wayland. Release binaries omit Rune `devtools` flags; debug builds produce headless evidence.

## macOS Apple Silicon (`aarch64-apple-darwin`, macOS 13.0+)

Produces `target/dist/runic-0.3.4-macos-aarch64.tar.gz` and `.sha256` containing a native `Runic.app` bundle:
- `Runic.app/Contents/MacOS/runic` (arm64 executable)
- `Runic.app/Contents/Info.plist` (`CFBundleDisplayName: Runic`, `CFBundleIdentifier: md.runic.Runic`, `LSMinimumSystemVersion: 13.0`, `NSHighResolutionCapable: true`, Markdown `.md`/`.markdown`/`.mdown` document types)
- `Runic.app/Contents/Resources/` (`LICENSE`, `README.md`, `CHANGELOG.md`, `Cargo.lock`, `docs/`, `licenses/` including `dependencies.json`, Rune notices, and font licenses)

### Signing, Gatekeeper, Installation & Uninstallation (macOS)
- v0.3.4 bundles are **ad-hoc signed** (`codesign --force --deep --sign - Runic.app`), not Developer ID signed or Apple notarized.
- **Installation**: Extract the archive and drag `Runic.app` to `/Applications` (or `~/Applications`).
- **Gatekeeper**: Downloaded unsigned/ad-hoc-signed archives will trigger macOS Gatekeeper on first launch. Do **not** globally disable Gatekeeper (`spctl --master-disable`). Instead, use macOS System Settings → Privacy & Security → **Open Anyway** (or right-click → Open) for the verified archive after checking its SHA-256 digest.
- **Data locations**: Global config lives in `~/Library/Application Support/Runic/config/config.toml`; machine state, sessions, and crash recovery drafts live in `~/Library/Application Support/Runic/state/`.
- **Uninstallation**: Remove `Runic.app` from `/Applications`. User configuration and state in `~/Library/Application Support/Runic/` are retained unless manually deleted.

## Release Tag Gate

Both workspaces use 0.3.4. Verify [Git consumption](external-integration.md) from an independent directory at the candidate revision. Publication and tagging require separate authorization.

## Historical registry review for v0.1.4

Both MIT libraries keep `publish = false`. Cargo package file lists limit the
payload to library source, tests, examples, README, license and Cargo metadata.
The public sparse index returned HTTP 404 for both names on 2026-12-14.
Recheck ownership and availability before any publication. No names were reserved.

- `cargo package --offline -p runic-markdown` produced and verified a local
  package. Its parser is a registry dependency. Review the final archive and
  authorize publishing separately before changing the publication guard.
- `cargo package -p runic-edit` rejects the Git-only Rune requirement.
  Cargo would remove the Git location when packaging a versioned dependency.
  A matching registry release of Rune and its patched graph must be available
  and validated first. Publish compatible Markdown first if authorized.
  The path dependency also requires exactly 0.1.4. Use the tested
  [Git setup](external-integration.md) while these constraints remain.
- `runic-app` is distributed as a local Linux archive with notices.
  Applications embedding either library must audit their own feature graph.

Runic is licensed under [MIT](../LICENSE). Retain its copyright and permission notice. Third-party components retain their own licenses. Review the binary and its notices before distributing this experimental build.

## Local archive audit

The Linux x86_64 Cargo metadata inventory covers 72 non-workspace packages, including build tools and possible unused code. It cannot establish which code reached the executable. Cargo.lock also contains other platforms. See licenses/dependencies.json in the archive for versions, sources, declared expressions and notice paths. The packager checks that each dependency has a declaration and notice coverage. File presence alone cannot verify attribution completeness.

- Pinned Rune and its internal crates use the upstream MIT license. Include the full framework THIRD_PARTY_NOTICES.md as well, including the cursor attributions. It describes optional assets outside this build too.
- pulldown-cmark declares MIT. unicase, serde, serde_json and crc32fast offer MIT or Apache-2.0. rustix also offers an LLVM exception option. Check conjunctions independently, especially unicode-ident (Unicode plus MIT or Apache).
- Rune's native default_fonts.rs embeds three Inter faces. Keep Inter and IBM Plex Mono [SIL OFL 1.1](https://openfontlicense.org/open-font-license-official-text/) notices from Rune's assets. Plex is included conservatively for the web font set. Runic supplies its own SVG paths for the settings and close icons. No fonts were added.

## Historical supplemental notices

The following four crates are absent from both current lockfiles. The supplemental copies under docs/notices come from the exact commits in each crate's .cargo_vcs_info.json. Review them again on any version change.
  - [accesskit 0.25.2](https://raw.githubusercontent.com/AccessKit/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/LICENSE-MIT)
  - [profiling 1.0.18](https://raw.githubusercontent.com/aclysma/profiling/8271551172eb6fa4cba47369aedd93790c623df9/LICENSE-MIT)
  - [spirv 0.4.0+sdk-1.4.341.0](https://raw.githubusercontent.com/gfx-rs/rspirv/8afc3d0ac8e158128cd1410bb2e4b4c26ab11bb4/LICENSE)
  - [taffy 0.15.1](https://raw.githubusercontent.com/DioxusLabs/taffy/0064bd54cbe38bf1d8bcd6ec6ab0704d45fb048a/LICENSE)

## Candidate evidence

The local Linux archive includes the raw 0.3.4 workload CSV alongside
the guides and list captures. Validate the adjacent checksum from the
archive directory, then unpack to a fresh directory for a native launch.
The Linux package remains local to the Nix environment. Apple bundle
verification and Gatekeeper behavior remain open for this candidate.
