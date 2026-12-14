# Distribution review for v0.1.1

Experimental local evaluation only. Runic has no project license. Do not publish, upload an archive or assume the third-party permissions cover Runic. Maintainer approval, contributor rights review and a final review of the binary and its notices remain outstanding.

I recommend MIT for the maintainer to consider. Its short notice fits the reusable editor and matches Rune. [MIT](https://opensource.org/license/mit) permits proprietary reuse subject to retaining its notices. It has no express patent grant. [Apache-2.0](https://www.apache.org/licenses/LICENSE-2.0) adds explicit patent terms and more conditions around modifications and notices. Dual licensing offers both choices at a higher maintenance cost. None has been applied.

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
