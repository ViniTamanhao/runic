//! Static vector shapes. Rune rasterizes and tints them with the control.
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
// Optically balanced 9-point cross centered inside the 16-point icon box;
// slightly heavier diagonal stroke matches axis-aligned strokes in weight.
pub static CLOSE: Icon = Icon {
    name: "runic-CLOSE",
    view: 16.,
    body: r#"<path fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" d="M4.25 4.25L11.75 11.75 M11.75 4.25L4.25 11.75"/>"#,
};
glyph!(UP, "M3 10L8 5L13 10");
glyph!(DOWN, "M3 6L8 11L13 6");
glyph!(RIGHT, "M6 3L11 8L6 13");
glyph!(NOTE, "M3 2H10L13 5V14H3Z M6 7H10 M6 10H9");
glyph!(
    APPEARANCE,
    "M8 2A6 6 0 1 0 8 14A6 6 0 1 0 8 2Z M8 2V14 M10 3V13 M12 5V11"
);
glyph!(FOLDER, "M1.5 4V3H6L8 5H14.5V13H1.5Z");
glyph!(
    ADD_FOLDER,
    "M1.5 13V3H6L8 5H14.5V7 M9 11H15 M12 8V14 M2 13H6"
);
glyph!(ADD_FILE, "M7 14H2V2H9L12 5V7 M9 2V5H12 M9 11H15 M12 8V14");
glyph!(
    PREVIEW,
    "M1 8Q8 -2 15 8Q8 18 1 8Z M10 8A2 2 0 1 1 6 8A2 2 0 1 1 10 8"
);
glyph!(SOURCE, "M5 5L2 8L5 11 M11 5L14 8L11 11 M9 3L7 13");

// Concave quarter circles connecting the selected tab to the paper.
pub static TAB_LEFT: Icon = Icon {
    name: "runic-tab-left",
    view: 10.,
    body: r#"<path fill="currentColor" d="M0 10A10 10 0 0 0 10 0V10Z"/>"#,
};
pub static TAB_RIGHT: Icon = Icon {
    name: "runic-tab-right",
    view: 10.,
    body: r#"<path fill="currentColor" d="M0 0A10 10 0 0 0 10 10H0Z"/>"#,
};
glyph!(
    SETTINGS,
    "M2 4H5 M9 4H14 M2 12H7 M11 12H14 M5 4A2 2 0 1 0 9 4A2 2 0 1 0 5 4 M7 12A2 2 0 1 0 11 12A2 2 0 1 0 7 12"
);
