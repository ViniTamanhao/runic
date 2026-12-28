# Themes (schema 1)

Copy [the complete example](../examples/light.toml) to `light.toml` beside your
[global config.toml](platforms.md), or to `.runic/light.toml` in a workspace.
Use `dark.toml` for the other slot. The file name selects its parent. Each
slot starts from the matching built-in, inherits global values, then takes
workspace overrides field by field. For example, a workspace can change
only the width of the global light theme.

```toml
version = 1
width = 700
```

Leave `[appearance]` set to `theme = "system"` in config.toml for Rune’s
system appearance, or choose `"light"` or `"dark"`. The toolbar and primary
modifier + Shift + L/K switch immediately and persist the appearance choice.
Use the primary modifier + Shift + J to return to system appearance.
Files are read at startup and workspace transitions. Shift + F5 reloads both
theme files during editing. There is no live filesystem watcher for themes.

## File format

Use one flat TOML assignment per line, with optional # comments, UTF-8 and
at most 16 KiB. Use quoted strings and unsigned decimal integers without
leading zeros. Only version is required. Dimensions are in points.

| Key | Value |
| --- | --- |
| version | 1 |
| paper, wash, selection | Background colors as quoted #RRGGBB |
| ink, secondary, syntax, code, accent, caret | Foreground colors in the same format |
| interface_font, writing_font, mono_font | sans, mono, system-mono or a single installed family name up to 96 bytes |
| interface_size, interface_height | 11–16 and 13–22. Omitted height defaults to Rune’s automatic leading unless inherited |
| writing_size, writing_height | 12–32 and 16–64. The writing line box also covers inline and block code |
| mono_size | 10–32, otherwise follows the body |
| width, gutter | 320–1600 including 8–48 padding on each side |
| gap, border, radius | 2–6 spacing unit, 1–3 border width, 0–14 corner radius |

Text must reach 4.5:1 against all three backgrounds. Choose a distinct
caret. Line heights must accommodate their font sizes. The app reports
unknown keys, duplicates, unsupported versions and invalid values and
keeps the entire inherited slot. An unavailable font retains just that
inherited family and produces a warning. Use portable slots in shared
workspaces. No paths, font downloads, CSS, scripts or includes are supported.
Theme files are read-only to Runic. Directory and file symlinks at the
theme boundary are refused.

## Embedding

Start from `Theme::new(false)`, customize its public fields and pass it to
`Editor::view` and `search_input`, or install an editor-local override with
`set_theme(Some(theme))`. Clear it with `set_theme(None)`. The default
EditorConfig width and padding follow the theme. Nondefault constraints
and full-width fields stay host-controlled. See [the independent
host](../examples/external/src/main.rs). Use `Theme::readable()` to check
text contrast. The engine does no configuration I/O.

On Linux, Rune opens `libfontconfig.so.1` dynamically. Re-enter the Nix
shell after updating to 0.3.1. Without that library, even a family listed by
`fc-list` may be unavailable to the app and the mono slot may resolve to
the embedded proportional face. Inspect the editor's resolved family in the
Rune tree. On macOS Rune uses CoreText. Named families use the spelling
reported by Rune, and files never specify a local path.

## Motion and effects

Set these optional booleans in the existing `[appearance]` table in
`config.toml`. Both default to true. The workspace wins per key over the
global file. Restart or reopen the workspace after editing preferences.
Shift+F5 reloads the palette files only.

```toml
version = 1
[appearance]
motion = true
effects = true
```

Set `motion = false` for immediate shell transitions and hover changes
while retaining eligible menu blur. Set `effects = false` for static,
opaque chrome, including when motion is enabled. System Reduce Motion
always suppresses shell motion. Reduce Transparency independently selects
solid menu paper. Custom palettes use the same rules. Neither key belongs
in light.toml or dark.toml.

## Settings window

Use the sliders control or Ctrl+, (Cmd+, on macOS). **Appearance** cycles the
light, dark and system choice. Custom theme files can be disabled without
editing them. Transparency requires effects and system permission. Blur also
requires the backdrop blur preference and Rune support. Reducing motion
leaves appearance and keyboard focus intact.

The [config keys](workspace.md#schema-version-1) under **Editor** override
the resolved theme slots. Reset a key to inherit the global preference or,
when neither scope sets it, the theme value. The line box grows to fit the
larger writing or code size. The typeface control switches between sans and
the theme's code face. Use a theme file for a specific installed family.

### Effective values in 0.3.4

Increasing line height starts from the rendered line box. Its minimum is
the largest of 16 points, the writing size and the code size. The stored
height can remain lower until explicitly changed. The steppers disable
directions that would exceed the limits. The tree uses the full accent for
keyboard focus. Contrast validation covers foreground colors on paper,
wash and selection. Check composited hover and search overlays separately.
