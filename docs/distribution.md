# Distribution review for v0.2.3

Build locally with `mise run package`. In `target/dist` verify `sha256sum -c runic-0.2.3-linux-x86_64.tar.gz.sha256`, then unpack the archive to a fresh directory outside the checkout. Compare the installed binary and Cargo.lock against the build. Run `mise exec -- python scripts/native_profile.py /absolute/path/to/extracted/runic` under Wayland. The release binary lacks Rune tooling flags. Debug builds produce the headless evidence. The archive excludes session files, recovery data and the local PR draft.

The editor dependency now pins runic-markdown 0.2.3. The independent example uses matching local paths. The private Git example continues to use the existing v0.1.4 tag until a new tag is authorized.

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

The Linux x86_64 Cargo metadata inventory covers 274 non-workspace packages, including build tools and possible unused code. It cannot establish which code reached the executable. Cargo.lock also contains other platforms. See licenses/dependencies.json in the archive for versions, sources, declared expressions and notice paths. The packager checks that each dependency has a declaration and notice coverage. File presence alone cannot verify attribution completeness.

- Pinned Rune and its internal crates use the upstream MIT license. Include the full framework THIRD_PARTY_NOTICES.md as well, including the cursor attributions. It describes optional assets outside this build too. Keep vendored patch notices independently.
- pulldown-cmark declares MIT. unicase, serde, serde_json and crc32fast offer MIT or Apache-2.0. rustix also offers an LLVM exception option. Check conjunctions independently, especially dpi (Apache-2.0 AND MIT) and unicode-ident (Unicode plus MIT or Apache). Other declarations include BSD, ISC, Unicode, Zlib, CC0 and Unlicense alternatives.
- Rune's native default_fonts.rs embeds three Inter faces. Keep Inter and IBM Plex Mono [SIL OFL 1.1](https://openfontlicense.org/open-font-license-official-text/) notices from Rune's assets. Plex is included conservatively for the web font set. No new Runic fonts or icons were added.
- Four registry archives lack root notice files. The supplemental copies under docs/notices come from the exact commits in each crate's .cargo_vcs_info.json. Review them again on any version change.
  - [accesskit 0.25.2](https://raw.githubusercontent.com/AccessKit/accesskit/f3026222559c7f5f46d8f25cb7404de68eb149f0/LICENSE-MIT)
  - [profiling 1.0.18](https://raw.githubusercontent.com/aclysma/profiling/8271551172eb6fa4cba47369aedd93790c623df9/LICENSE-MIT)
  - [spirv 0.4.0+sdk-1.4.341.0](https://raw.githubusercontent.com/gfx-rs/rspirv/8afc3d0ac8e158128cd1410bb2e4b4c26ab11bb4/LICENSE)
  - [taffy 0.15.1](https://raw.githubusercontent.com/DioxusLabs/taffy/0064bd54cbe38bf1d8bcd6ec6ab0704d45fb048a/LICENSE)
