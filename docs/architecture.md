# Architecture

The local dependency direction is `runic-app → runic-edit → runic-markdown`. Cargo uses Rune's Git revision and root patches. The submodule provides matching source and the pin checker. Dev builds omit debug symbols for size. Use `CARGO_PROFILE_DEV_DEBUG=1` when debugging.

## Ownership and updates

- **runic-app** owns a document `TextEdit`, optional query field, presentation mode, file baseline, Linux window, chrome and scrolling viewport. Its runtime tests exercise the real view.
- **runic-edit** builds a plain multiline Rune field with `editor_with(edit, access, mode, theme)`. Choose `Mode::Hybrid` or `Mode::Source` and pass `Theme::new(dark)`. The two-argument `editor(edit, access)` uses Source and the light palette. The host passes an immutable reference for rendering and a function returning the same mutable edit from host state for Rune callbacks. This keeps selection, composition and history on the original model. The field enables newline insertion and handles [CRLF paste](rune.md). It has no window or persistence policy.
- **runic-markdown** exposes `Document::parse(&str)`, a borrowed snapshot with `source()`, `elements()` and `at(byte)`. It has no Rune dependency. The source is authoritative even for incomplete syntax, escapes, entities, HTML and other unrepresented text.

The app keeps one runic-edit ParseCache. The immutable Document uses borrowed text during parsing and can retain an owned snapshot. Each render compares its source key byte for byte with Rune's committed text. On mismatch it drops old vectors before a full reparse. This covers paste, undo, redo, IME commits, direct changes, recovery and unrelated models of equal length. Matching bytes imply the same structure even with a different history. Spans, fills and highlights still reflect the current selection, focus, theme, mode and Find state. The extra source copy and retained metadata trade memory for less work during navigation. See [measurements](performance.md).

## Parser and source coordinates

We chose pulldown-cmark 0.13.6 with default features disabled and task lists enabled. Its CommonMark offset iterator supplies balanced events with original byte ranges. We discard decoded text and keep selected structures in one vector. This requires only unicase in addition to the parser and existing locked packages. A full AST such as Comrak's would give richer traversal but require adapting line and column positions to Rune bytes. A Tree-sitter grammar could support incremental updates and finer delimiter tokens at the cost of maintaining an edit-aware tree and grammar integration. These are design comparisons. Only pulldown-cmark was measured.

`Element` contains a `Kind`, half-open UTF-8 byte range and optional parent index into this snapshot. Entries are in parser order. For example, at the first byte of 東 in `**a *東京***`, the matching elements are paragraph, strong and emphasis. Slice the original source with `element.range.clone()`. Ranges include syntax and may include trailing line endings or intervening block prefixes. Tight lists can omit paragraph events. List starts distinguish bullets from ordered lists. Task markers carry checked state.

`at` scans for enclosing elements from outermost to innermost. It returns no matches inside a multibyte scalar, at EOF or beyond. This is byte containment, with no caret affinity policy. Indices and ranges apply only to one parse.

## Presentation and mapping

`Document::syntax()` exposes `Syntax { owner, range }` in snapshot coordinates. Owners index elements. Marker ranges come from parser-confirmed structures and their original delimiters. The final label child event gives the start of a link suffix, avoiding a search for brackets in code. Ranges may arrive out of byte order. The model does not resolve targets for navigation.

The field emits structural Rune spans and line fills, then color-only marker spans. Rune combines overlapping styles. The [visibility policy](design.md) lives in runic-edit. Both modes have identity mapping between committed source and displayed UTF-8 bytes outside IME composition. No zero-width concealment, replacement text or parallel editable state is involved. Rune shifts decorations for transient composition and uses the actual shaped layout for hit testing, wrapping, caret affinity and selection. The host changes only its mode on a toggle. This keeps presentation out of history and avoids reflow from revealing syntax.

## File transitions

The app keeps committed editor text and history separate from the saved UTF-8 snapshot, path and filesystem stamp. Dirty compares actual bytes so undoing back to the snapshot clears the dot. New and successful Open replace the edit model and reset search and scroll. Resolve an Open dialog before requesting discard consent. Read and validate before replacing the model. A failed Open retains the old buffer.

Save writes a private, exclusively created sibling. Existing documents require the same inode, device, timestamp, owner, group, mode, link count and contents, plus write permission. Reject hard links, special bits and extended attributes other than the system SELinux label. The staged file must expose the same SELinux label as the original. Recheck the pair after exchange. Custom labeling is never copied. Copy ordinary permission bits, sync the staged file and use rustix renameat_with. A new path requires NOREPLACE. EXCHANGE preserves a racing replacement under the staging name for a second comparison. Sync the directory before checking the displaced file and installed identity. Report the retained path on failure. Otherwise unlink the displaced version, sync the directory again and verify installed identity and bytes before updating the baseline. A failure after unlink can leave the target installed without the old copy. Errors distinguish this from a failure before rename. Dirty edits trigger an immediate draft attempt on save failure.

This assumes ordinary trusted local directories. An error after exchange may mean the new file is already visible. Inspect the target and use Save As before closing. There is no continuous monitoring, distributed locking or protection against malicious path substitution or subsequent writes through a stale open descriptor. Reads, comparisons and writes are synchronous.

## Search

A separate query field owns query history. runic-edit computes non-overlapping ranges only on input or case changes. Unicode folding uses the already locked unicase crate and records the original endpoint for each folded scalar. Partial expansions cannot produce invalid source slices. Search state and current index belong to the app. Rendering never inserts marker replacements or search text into the document.

## Interrupted sessions

runic-app owns the recovery lifecycle. Rune's on_input_change schedules a keyed wake, with a 650 ms quiet period capped at three seconds from the first edit. AppSpec.poll examines the logical deadline and serializes the latest committed bytes synchronously. No stale timer carries an old buffer. Reset on successful save, confirmed discard or undo to clean. Read a requested replacement before retiring the previous checkpoint. Cancellation and failed Open preserve the live draft.

Under the absolute XDG state directory (fallback ~/.local/state), runic/recovery is private (0700). Each 0600 record has RMD1, a little-endian CRC32 of the payload, then a JSON tuple of absolute Unix path bytes or null, saved stamp or null, saved UTF-8 and current UTF-8. The stamp includes signed mtime seconds and nanoseconds. serde, serde_json and crc32fast were already locked. CRC detects accidental damage only. This assumes a trusted user state directory and local filesystem. Records include the full baseline, with no encryption or size cap.

Lock the staged inode before publishing. Sync its contents and install with NOREPLACE on first use or rename over the session's own record while holding both locks. Sync the directory. On startup try a nonblocking exclusive lock, verify the name still points to that inode and retain the lock while offering or editing the draft. A process exit releases it. Skip locked slots, reject malformed records without deleting them and ignore incomplete staging names. Inspect leftover files manually after crashes. Directory order determines the first offer. Later releases the lock. Discard removes the offered record and scans again. Recovery starts fresh history and restores the original stamp even if the file disappeared or changed. It never saves on startup. A crash between original installation and cleanup may offer a stale draft, so compare before saving.
