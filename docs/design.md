# Writing in Runic.md

The page is a single editable Markdown string. Click **Hybrid** for contextual syntax or **Source** for permanently accented markers. Both are syntax-highlighted views. Switching preserves the field, its focus on pointer presses, and the direction of any selection. Both use identical heading sizes, weights, italics and monospace runs so the same content wraps in the same place. See the [caret-follow experiment](rune.md#presentation-and-caret-following).

## What becomes visible

Hybrid keeps inactive markers readable in a quieter gray. Active markers use the teal accent. Every byte keeps its place, including spaces, blank lines, backslashes and link destinations. Arrow keys can enter a marker and a drag can select only part of one. No special deletion, hit testing or clipboard rules apply to syntax.

- With focus, a caret anywhere from the opening edge through the closing edge activates the structure. Adjacent ranges can both activate at their shared edge. A nonempty primary selection activates every structure it overlaps by at least one byte, regardless of direction. Trailing CR and LF bytes are excluded from block extents. Without focus all markers are quiet.
- Strong, emphasis and inline code activate both ends. A link activates its opening bracket and the suffix starting at the closing bracket, including any destination or reference. Autolinks accent the angle brackets. Containing structures activate independently, so entering nested emphasis also reveals its outer strong markers.
- Headings activate leading and optional closing hashes or the Setext underline. A quote activates its line prefixes and a fenced block its fences throughout the block. A list item activates its own bullet or ordinal and task marker, including when editing a descendant. Siblings remain independent. A thematic break activates as a unit.
- The parser decides when a construct exists. Unmatched inline markers stay literal. An open fence can already be a code block through EOF. Marker extraction covers common spellings and is deliberately narrower than a Markdown tokenizer. Unusual indentation, container prefixes and malformed fence endings may receive imprecise color. Unrecognized bytes stay editable.

In Source, all identified markers use the accent. Hybrid adds underlined links, a quote rail, an inline code background and a full-width code wash. Tasks, links and breaks remain editable text. There is no link navigation or checkbox widget.

## Visual tokens

[Theme](../crates/runic-edit/src/theme.rs) defines two palettes and shared measurements. The app follows Rune's system appearance. Warm paper or charcoal surrounds a centered field capped at 780 points including two 36-point gutters. The body uses 18-point type on a 28-point line. Heading sizes descend from 32 to 18 points with stronger weight. Paragraph gaps come from authored blank lines. Code uses Rune's monospace face and warm copper ink. Teal marks the caret, translucent selection and active controls. Tests check opaque ink, syntax, code, secondary text and accent against paper and code backgrounds at 4.5:1 or higher.

The mode controls use a 120 ms hover fill transition, instant under reduced motion. Text updates have no animation. Blur adds no useful separation on a single writing surface.

## Shell and Find

The header keeps the current filename and dirty dot visible alongside file commands, Find, modes and the action for switching appearance. Appearance starts from the desktop and an override lasts until exit. Find and confirmation rows appear only when requested. They share the page colors and leave the document in place. Find paints the active occurrence in teal and the other results in copper without changing advances.

See the headless [light page](images/runic-light.png) and [dark search](images/runic-dark.png) at 860 × 780 points. [Capture procedure](rune.md#reproduce-the-checks-on-linux).

## Recovery

The interrupted draft row uses the code wash, a teal Recover control and separate Later and Discard actions. It identifies the original path or Untitled and the committed byte count. It adds no animation. Error and confirmation messages take priority. Editing dismisses the offer without deleting it. Save errors report installation status separately from whether an unsaved checkpoint exists. Dialog callbacks return focus to the editor. [Light](images/recovery-light.png) and [dark](images/recovery-dark.png) show headless captures of the startup prompt.
