# Writing in Runic.md

The page is a single editable Markdown string. Click **Live Preview** for contextual concealment or **Markdown** for permanently accented raw syntax. Switching preserves the editor model, focus on pointer presses, selection direction and undo history, and keeps a distant caret in view.

## Contextual concealment and reveal

In **Live Preview** mode (`Mode::Hybrid`), inactive Markdown delimiters are genuinely removed from the visual layout (zero advance width via Rune's `El::conceal` and `DisplayMap`), not merely dimmed or hidden with background color.

- **Concealed when inactive**:
  - Strong (`**`, `__`), emphasis (`*`, `_`) and inline code (`` ` ``) delimiters.
  - ATX heading prefixes (`# ` through `###### ` including the separating space when title text is present), optional closing hashes (` ##`), and Setext underlines (`\n===` / `\n---`).
  - Non-empty link brackets and suffixes (`[` and `](url)`), and autolink angle brackets (`<` and `>`).
  - Blockquote prefixes (`> `) while keeping the vertical left quote rail.
  - Closed, non-empty fenced code delimiters (opening fence line and closing fence line) while keeping the monospace wash background.
- **Kept visible when inactive** (quieted in secondary syntax ink, accented when active):
  - List bullets and ordinals (`-`, `*`, `+`, `1.`), task checkboxes (`[ ]`, `[x]`), thematic breaks (`---`), empty headings (`# `), empty links (`[](url)`), and unclosed or empty fenced code blocks.
- **When syntax reveals**:
  - With editor focus, a collapsed caret anywhere from the opening edge through the closing edge (`start..=end`, excluding trailing CR/LF) activates and reveals the structure in warm orange accent.
  - A non-empty selection activates every structure it overlaps by at least one byte (`lo < end && hi > start`), regardless of direction.
  - Containing structures activate independently, so entering nested emphasis (`*b*` inside `**a *b* c**`) reveals both inner and outer markers.
  - When Find is open, any construct whose concealable marker is overlapped by a search match reveals automatically so the highlight has visible width.
- **Navigation and editing**:
  - Visual arrow motion steps cleanly across inactive concealed boundaries into the construct, which immediately reveals its delimiters; once revealed, every source byte is reachable and editable.
  - Selection, clipboard copy/cut/paste, undo/redo, Find and file saves always operate on the authoritative UTF-8 Markdown source.

In **Markdown** mode (`Mode::Source`), zero ranges are concealed and all recognized markers use the warm orange accent.

## Formatting commands

Formatting commands operate on the underlying Markdown source in both **Markdown** and **Live Preview** modes, record one logical undo step per command, ignore OS key repeats when held, preserve selection direction and UTF-8/grapheme boundaries, and leave fenced/indented code blocks untouched:

- `Ctrl+B` / `Ctrl+I`: genuine semantic toggles for bold (`**`) / italic (`*`).
  - Repeated presses alternate cleanly between formatted and unformatted states without accumulating delimiters.
  - Preserves nested bold+italic (`***hello***`, `**_hello_**`), alternate valid delimiters (`_`, `__`), flanking whitespace, and block-level prefixes (task checkboxes `- [ ]` / `- [x]`, list markers, blockquotes `> `, ATX headings).
  - For mixed formatted and unformatted selections, removes formatting if all eligible content already has it; otherwise applies formatting to eligible unformatted segments without duplicating existing delimiters.
  - Whitespace-only selections and contexts where CommonMark flanking rules would reject the generated delimiters are explicit no-ops (no undo entry, no dirty state).
- `` Ctrl+` ``: semantic toggle for inline code across single or multiple paragraphs, preserving block prefixes, choosing a backtick run longer than any inner backticks, and handling CommonMark §6.1 edge padding cleanly.
- `Ctrl+K`: insert `[]()` on a collapsed caret, `[selection]()` on text (preserving block prefixes), `[](url)` on URL-like selections, or select the destination URL when invoked inside an existing inline link or autolink (without mutating text or history).
- `Ctrl+1`–`Ctrl+6`: set or toggle off ATX heading levels on touched lines without stacking `#` prefixes (preserving leading blockquote `> ` prefixes).
- `Ctrl+Shift+X`: cycle plain lines → `- [ ] ` → `- [x] ` → `- [ ] ` on touched lines (preserving leading blockquote `> ` prefixes).

## Visual tokens

[Theme](../crates/runic-edit/src/theme.rs) pairs warm paper (#fbf9f4) and near-black (#151515) with neutral secondary surfaces. Orange marks active syntax, links, caret and selected controls. Hover uses neutral ink. The centered writing field caps at 756 points with 32-point gutters. Body type is 17 on 28, headings descend from 32 to 18, controls use 13 and secondary labels use 12. Default text colors are tested at 4.5:1 on paper, wash and selection. Existing hover feedback respects reduced motion.

## Chrome and orientation

The Rex and Tern brief calls for restraint. [Bear’s editor-only workflow](https://blog.bear.app/2021/04/celebrate-shakespeare-day-with-bear-10-tips-to-read-and-write-more-efficiently/) informed the collapsible sidebar. [Zed’s project panel](https://zed.dev/docs/project-panel) informed the link between active tab, tree highlight and keyboard navigation.

The 46-point header combines the document tabs and writing controls. The selected tab shares the page’s paper color and meets its top edge flush, with only the upper corners rounded. The folder icon opens the [File menu](images/file-menu.png). The **+** stays visible as tabs scroll. Use the wheel or Ctrl+Tab to traverse overflow. Each tab shows its own dirty dot and close button. The magnifier opens and closes Find. **Aa** toggles case sensitivity. Find reveals matching syntax and retains separate query history.

The eye and code icons switch between Live Preview and Markdown. Labels appear at 700 points, or 860 with a visible sidebar. In smaller windows hover for names. The empty window pairs each action with its shortcut.

When the sidebar is visible, its divider continues through the header. The tab strip starts at the page edge, even without an open folder. Navigation and file rows share a 28-point height and the same icon and label columns.

The [workspace](images/workspace-light.png) puts Find file and Search text above the tree. Create files and folders beside **Files**. Click the workspace name to [switch, close or refresh](images/workspace-actions.png). A selected path appears above its Rename, Move and Delete actions. Right-click another entry to act on it without opening it. Arrow keys navigate menus, Enter invokes the focused item and Escape dismisses the menu. F6 focuses the tree and Esc returns to writing. Confirmation banners keep the document visible.

Compare [previous light](images/before-light.png) and [previous dark](images/before-dark.png) with [light](images/runic-light.png) and [dark](images/after-dark.png). See also [Find](images/runic-dark.png) and [compact Find](images/compact-find.png). Inspect [light tabs](images/tabs-light.png), [dark tabs](images/tabs-dark.png), [the empty state](images/empty.png) and [dirty close](images/dialog.png).

## Workspace picker

[Find file](images/finder-light.png) and [Search workspace](images/search-dark.png) temporarily use the writing area and header space. A single focused input owns typing and undo. The counter shows the current position, limits and skipped entries. Only the rows around the selection mount. A warm tint marks the active row, with stronger tinted spans for fuzzy characters or the literal occurrence. Relative paths identify duplicates. Content rows add one-based line numbers and a short excerpt.

The read-only pane shows raw source so Markdown punctuation stays visible. Windows narrower than 700 points and at least 480 points tall [stack the preview below the list](images/search-compact.png). Shorter windows keep both panes side by side. Arrows move the selection, Enter or a row click opens it, and Esc returns to the original field or explorer. Ctrl+F keeps the document's own query and history separate.

## Returning to a session

Reopen the last active named tab and reveal it in the strip. Keep anchor and focus in source byte order, including reversed selections. Only the active editor mounts. Rune clamps scroll to current layout. Theme, sidebar visibility and mode come from config. Local Find and the transient workspace picker start closed.

An exclamation mark identifies an externally changed tab even when inactive. The active tab explains the conflict below the strip. A clean tab offers **Reload**. A dirty tab directs the writer to **Save As** and keeps the existing dirty dot. Dismiss an error to see the persistent conflict. Compare [before interruption](images/session-before.png) with [recovered edits after an external write](images/session-conflict.png).
