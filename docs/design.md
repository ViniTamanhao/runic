# Writing in Runic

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
  - Ordered list numbers, thematic breaks (`---`), empty headings (`# `), empty links (`[](url)`), and unclosed or empty fenced code blocks.
- **Replaced when inactive**. Unordered markers use •. Tasks use ☐ or ☑ in secondary or accent ink. An unordered task hides the prefix up to its checkbox. Item selection, caret and overlapping Find hits reveal the original notation. Nested indentation remains authored whitespace.
- **When syntax reveals**:
  - With editor focus, a collapsed caret anywhere from the opening edge through the closing edge (`start..=end`, excluding trailing CR/LF) activates and reveals the structure in warm orange accent.
  - A non-empty selection activates every structure it overlaps by at least one byte (`lo < end && hi > start`), regardless of direction.
  - Containing structures activate independently, so entering nested emphasis (`*b*` inside `**a *b* c**`) reveals both inner and outer markers.
  - When Find is open, any construct whose concealable marker is overlapped by a search match reveals automatically so the highlight has visible width.
- **Navigation and editing**:
  - Visual arrow motion steps cleanly across inactive concealed boundaries into the construct, which immediately reveals its delimiters; once revealed, every source byte is reachable and editable.
  - Selection, clipboard copy/cut/paste, undo/redo, Find and file saves always operate on the authoritative UTF-8 Markdown source.

- **Transient Setext list-dash suppression**: CommonMark parses a lone `-` (or `- `) immediately beneath a paragraph as a level-two Setext heading. In Live Preview, actively typing a single `-` (and optional trailing space) after a paragraph suppresses premature H2 styling until the list item is completed, while preserving CommonMark parsing and rendering intentional Setext headings (existing documents, multiline headings, `--`, Enter, caret move, focus loss, and Markdown mode) normally without rewriting source bytes.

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

[Theme](../crates/runic-edit/src/theme.rs) pairs warm paper (#fbf9f4) and near-black (#151515) with neutral secondary surfaces. Orange marks active syntax, links, caret and selected controls. Hover uses neutral ink. The centered writing field caps at 756 points with 32-point gutters. Body type is 17 on 28, headings descend from 32 to 18, controls use 13 and secondary labels use 12. Default text colors are tested at 4.5:1 on paper, wash and selection. Hover feedback uses a short, critically damped spring and respects reduced motion.

## Chrome and orientation

The Rex and Tern brief calls for restraint. [Bear’s editor-only workflow](https://blog.bear.app/2021/04/celebrate-shakespeare-day-with-bear-10-tips-to-read-and-write-more-efficiently/) informed the collapsible sidebar. [Zed’s project panel](https://zed.dev/docs/project-panel) informed the link between active tab, tree highlight and keyboard navigation.

The 46-point header combines the document tabs and writing controls. The selected tab rises 32 points above the paper. Its 10-point upper corners turn inward and its lower curves sweep outward into the page. The first tab starts 16 points inside the strip, leaving six points between the curve and the sidebar. The filename, six-point dot, 26-point close target and writing controls share a centerline above a four-point base. Tabs reserve 176 points, or 118 with the sidebar at compact desktop widths. The optically centered 9-point close glyph uses rounded caps inside its 26-point hit target. Long names fade and expose the title on hover.

[Chromium’s tab geometry](https://chromium.googlesource.com/chromium/src/%2B/bfe4d0f3141035d46858b92f00807452ca7bf1e9/chrome/browser/ui/views/tabs/tab_style_views.cc) informed the outward curves. [Apple’s design guidance](https://developer.apple.com/videos/play/wwdc2025/356/?time=726) informed the relationship between the mode switch’s inner and outer radii. The dimensions are specific to Runic.

The folder icon opens the [File menu](images/file-menu.png). The **+** stays visible as tabs scroll. Use the wheel or Ctrl+Tab to traverse overflow. Each tab reserves space for its dirty dot so the first edit, undo and save leave the other tabs in place. The magnifier opens and closes Find. **Aa** toggles case sensitivity. Find reveals matching syntax and retains separate query history.

The mode switch shows Live Preview and Markdown as labels at 700 points, or 860 with a visible sidebar. Below those widths it uses the eye and code icons. In smaller windows hover for names. The empty window pairs each action with its shortcut.

When the sidebar is visible, its divider continues through the header. The tab strip aligns with the page edge, even without an open folder. Switching tabs brings the selected tab and its close button into view. The document, tab and file highlight change together on the first frame. Writing mode and theme changes also apply immediately. Navigation and file rows share a 28-point height and the same icon and label columns.

The [workspace](images/workspace-light.png) puts Find file and Search text above the tree. Create files and folders beside **Files**. Explorer navigation and file rows use flat, full-width highlighting with distinct subtle fills for hover, selection and the active document. Inline rename edits the filename in place with matching icon, baseline and typography, cancelling uncommitted edits on focus loss or outside clicks while executing the clicked target immediately. Dragging entries beyond a 6-point threshold moves files and empty folders into folders or the workspace root, with edge auto-scroll, collapsed-folder hover expansion and modal confirmation for non-empty folders. Click the workspace name to [switch, close or refresh](images/workspace-actions.png). A selected path appears above its Rename, Move and Delete actions. Right-click another entry to act on it without opening it. Arrow keys navigate menus, Enter invokes the focused item and Escape dismisses the menu. F6 focuses the tree and Esc returns to writing. Modal confirmation dialogs keep the document mounted and stationary beneath a translucent scrim, default to a safe action (`Save` or `Cancel`), trap focus, and restore prior focus on Escape.

Compare [previous light](images/before-light.png) and [previous dark](images/before-dark.png) with [light](images/runic-light.png) and [dark](images/after-dark.png). See also [Find](images/runic-dark.png) and [compact Find](images/compact-find.png). Inspect [light tabs](images/tabs-light.png), [dark tabs](images/tabs-dark.png), [the empty state](images/empty.png) and [dirty close](images/dialog.png).

## Workspace picker

[Find file](images/finder-light.png) and [Search workspace](images/search-dark.png) share a modal palette over the mounted writing area, framed by a subtle 1-point theme-aware perimeter border and header divider so floating surfaces stay distinct in light, dark, custom and effects-disabled configurations. A single focused input owns typing and undo. The counter shows the current position, limits and skipped entries. Only the rows around the selection mount. A warm tint marks the active row, with stronger tinted spans for fuzzy characters or the literal occurrence. Relative paths identify duplicates. Content rows add one-based line numbers and a short excerpt.

The read-only pane shows raw source so Markdown punctuation stays visible. Palettes narrower than 700 points and at least 480 points tall [stack the preview below the list](images/search-compact.png). Shorter windows keep both panes side by side. Arrows move the selection, Enter or a row click opens it, and Esc returns to the original field or explorer. Ctrl+F keeps the document's own query and history separate.

## Returning to a session

Reopen the last active named tab and reveal it in the strip. Keep anchor and focus in source byte order, including reversed selections. Only the active editor mounts. Rune clamps scroll to current layout. Theme, sidebar visibility and mode come from config. Local Find and the transient workspace picker start closed.

An exclamation mark identifies an externally changed tab even when inactive. The active tab explains the conflict below the strip. A clean tab offers **Reload**. A dirty tab directs the writer to **Save As** and keeps the existing dirty dot. Dismiss an error to see the persistent conflict. Compare [before interruption](images/session-before.png) with [recovered edits after an external write](images/session-conflict.png).

## Theme customization

[Schema 1](themes.md) derives headings from the writing scale and chrome
from the interface scale. Built-ins retain the warm paper and near-black
surfaces. Code shares the writing line box. The editor, chrome and Find
switch together. Use the external example for per-pane overrides.

### Appearance captures

| Light | Dark | Custom |
| --- | --- | --- |
| ![Warm light](images/theme-light.png) | ![Near black](images/theme-dark.png) | ![Blue writing surface](images/theme-custom.png) |

Run `just smoke` for the 860 × 780 captures. Both built-ins use the same
756-point field at x=52. The custom field starts at x=100 and measures
660 points. All three trees report editor focus. The
[independent panes](external-integration.md) use a custom light override
alongside the default dark palette.

## Motion and depth

The file pane travels 14 points from the left and fades in. Its column
takes its final width immediately so the document wraps once. Menus enter from four points above at 88% opacity. Find and workspace navigation start ten points above at 42% opacity and 98.5% scale. The query takes focus immediately. Find reserves its space so it stays clear of the caret.
The menu uses a fine border and soft shadow in both themes. Its fill takes
93% of the current paper color over an eight-point backdrop blur where
available. The editor and window stay opaque.

Spring parameters use zero bounce and responses of 130 ms for hover and
tab press feedback, 220 ms for entry and 160 ms for exit. The response
parameter describes the spring, not a deadline. A tab compresses to 98.5%
on press. Selection, focus and document changes commit immediately.
Native choosers keep their platform behavior.

| Sidebar entering | Menu over light paper | Menu over dark paper |
| --- | --- | --- |
| ![Sidebar in progress](images/motion-sidebar.png) | ![Light menu](images/motion-light.png) | ![Dark menu](images/motion-dark.png) |

## Settings layout

The [Apple settings guidance](https://developer.apple.com/design/human-interface-guidelines/settings)
and [Rex settings categories](https://www.superlogical.com/rex/docs/reference/mac-settings)
informed the dedicated window and short category list. The main workspace
retains the quiet surfaces and keyboard emphasis of [Rex](https://www.superlogical.com/rex)
and [Tern](https://stencil.so/tern). An opaque sidebar separates category
selection from scope. Rows reserve a common value column and space for Reset.
The preview uses the selected scope. Orange identifies the chosen category
and scope. The [Editor capture](images/settings-editor.png) shows a workspace override.

## Stabilization in 0.3.4

The writing surface stays a single editable field. Live Preview adds a
hanging offset to soft wraps of ordinary unordered, ordered and task list
lines. Explicit line breaks keep their authored spacing. Quote rails retain
their own alignment. The offset estimates marker widths from type size and
caps at 96 points. Unusual fonts, tabs and extra separator spaces can differ
from the estimate. Checkbox outlines remain font glyphs.

| Theme | v0.3.3 | Candidate |
| --- | --- | --- |
| Light | [Before](images/list-before-light.png) | [After](images/list-light.png) |
| Dark | [Before](images/list-before-dark.png) | [After](images/list-dark.png) |
| Custom | [Before](images/list-before-custom.png) | [After](images/list-custom.png) |

The file tree caps visual indentation at seven levels, keeps the rename
field aligned and shows the relative path for truncated titles. Keyboard
focus uses the full accent. Accessible descriptions distinguish an open
file from the tree selection and report dirty or externally changed tabs.
The main toolbar reserves pressed states for actual toggles. Result rows
expose selection while keyboard focus remains on the query.
