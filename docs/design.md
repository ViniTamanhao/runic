# Writing in Runic.md

The page is a single editable Markdown string. Click **Hybrid** for live-preview contextual concealment or **Source** for permanently accented raw syntax. Switching preserves the editor model, focus on pointer presses, selection direction and undo history, and keeps a distant caret in view.

## Contextual concealment and reveal

In **Hybrid** mode, inactive Markdown delimiters are genuinely removed from the visual layout (zero advance width via Rune's `El::conceal` and `DisplayMap`), not merely dimmed or hidden with background color.

- **Concealed when inactive**:
  - Strong (`**`, `__`), emphasis (`*`, `_`) and inline code (`` ` ``) delimiters.
  - ATX heading prefixes (`# ` through `###### ` including the separating space when title text is present), optional closing hashes (` ##`), and Setext underlines (`\n===` / `\n---`).
  - Non-empty link brackets and suffixes (`[` and `](url)`), and autolink angle brackets (`<` and `>`).
  - Blockquote prefixes (`> `) while keeping the vertical left quote rail.
  - Closed, non-empty fenced code delimiters (opening fence line and closing fence line) while keeping the monospace wash background.
- **Kept visible when inactive** (quieted in secondary syntax ink, accented when active):
  - List bullets and ordinals (`-`, `*`, `+`, `1.`), task checkboxes (`[ ]`, `[x]`), thematic breaks (`---`), empty headings (`# `), empty links (`[](url)`), and unclosed or empty fenced code blocks.
- **When syntax reveals**:
  - With editor focus, a collapsed caret anywhere from the opening edge through the closing edge (`start..=end`, excluding trailing CR/LF) activates and reveals the structure in teal accent.
  - A non-empty selection activates every structure it overlaps by at least one byte (`lo < end && hi > start`), regardless of direction.
  - Containing structures activate independently, so entering nested emphasis (`*b*` inside `**a *b* c**`) reveals both inner and outer markers.
  - When Find is open, any construct whose concealable marker is overlapped by a search match reveals automatically so the highlight has visible width.
- **Navigation and editing**:
  - Visual arrow motion steps cleanly across inactive concealed boundaries into the construct, which immediately reveals its delimiters; once revealed, every source byte is reachable and editable.
  - Selection, clipboard copy/cut/paste, undo/redo, Find and file saves always operate on the authoritative UTF-8 Markdown source.

In **Source** mode, zero ranges are concealed and all recognized markers use the teal accent.

## Formatting commands

Formatting commands operate on the underlying Markdown source in both Source and Hybrid modes, record one logical undo step per command, preserve UTF-8/grapheme boundaries and ignore fenced/indented code blocks:

- `Ctrl+B` / `Ctrl+I`: toggle bold (`**`) / italic (`*`), handling collapsed carets (inserting/removing empty pairs), flanking whitespace, nested bold+italic, partial unformatting inside a span, and multi-paragraph selections.
- `` Ctrl+` ``: toggle inline code, automatically choosing a backtick run longer than any backticks inside the selection and adding CommonMark edge padding when needed.
- `Ctrl+K`: insert `[]()` on a collapsed caret, `[selection]()` on text, `[](url)` on URL-like selections, or select the destination URL when invoked inside an existing link.
- `Ctrl+1`–`Ctrl+6`: set or toggle off ATX heading levels on touched lines without stacking `#` prefixes.
- `Ctrl+Shift+X`: cycle plain lines → `- [ ] ` → `- [x] ` → `- [ ] ` on touched lines.

## Visual tokens

[Theme](../crates/runic-edit/src/theme.rs) defines light and dark palettes and shared measurements. Warm paper or charcoal surrounds a centered field capped at 780 points including two 36-point gutters. The body uses 18-point type on a 28-point line. Heading sizes descend from 32 to 18 points with stronger weight. Code uses Rune's monospace face and warm copper ink. Teal marks the caret, translucent selection and active controls. Automated tests check contrast at 4.5:1 or higher.

## Shell, Find and Recovery

The header keeps the current filename and dirty dot visible alongside file commands, Find, Hybrid/Source and appearance toggle. Find uses `Alt+C` for Match case (freeing `Ctrl+I` for italic), paints the active occurrence in teal and other results in copper, and reveals any concealed syntax overlapped by matches. Recovery prompts use the code wash with separate Recover, Later and Discard controls.

See the updated headless [light page](images/runic-light.png) (showing active `#` reveal alongside concealed inline code, quote, heading, bold, italic, link and fenced code) and [dark search](images/runic-dark.png) at 860 × 780 points.
