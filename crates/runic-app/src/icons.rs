//! Static 16-point strokes. Rune rasterizes and tints them with the control.
use rune::Icon;

macro_rules! glyph {
    ($name:ident, $path:literal) => {
        pub static $name: Icon = Icon {
            name: concat!("runic-", stringify!($name)),
            view: 16.,
            body: concat!(r#"<path fill="none" stroke="currentColor" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round" d=""#, $path, r#""/>"#),
        };
    };
}

glyph!(FILES, "M2 2.5H14V13.5H2Z M6 3V13");
glyph!(
    SEARCH,
    "M11 6.5A4.5 4.5 0 1 1 2 6.5A4.5 4.5 0 1 1 11 6.5 M10 10L14 14"
);
glyph!(PLUS, "M3 8H13 M8 3V13");
glyph!(CLOSE, "M4 4L12 12 M4 12L12 4");
glyph!(UP, "M3 10L8 5L13 10");
glyph!(DOWN, "M3 6L8 11L13 6");
glyph!(RIGHT, "M6 3L11 8L6 13");
glyph!(NOTE, "M3 2H10L13 5V14H3Z M6 7H10 M6 10H9");
glyph!(
    APPEARANCE,
    "M8 2A6 6 0 1 0 8 14A6 6 0 1 0 8 2Z M8 2V14 M10 3V13 M12 5V11"
);
