use rune::{Color, TextStyle};

/// Shared writing surface and chrome tokens, chosen by the host.
#[derive(Clone, Copy)]
pub struct Theme {
    pub paper: Color,
    pub ink: Color,
    pub secondary: Color,
    pub accent: Color,
    pub syntax: Color,
    pub code: Color,
    pub wash: Color,
    pub caret: Color,
    pub selection: Color,
}

impl Theme {
    pub const HEADING: [f32; 6] = [32., 26., 23., 21., 19., 18.];
    pub const WIDTH: f32 = 780.;
    pub const GUTTER: f32 = 36.;
    pub const RADIUS: f32 = 6.;
    pub const HOVER_SECONDS: f32 = 0.12;
    pub const BODY: TextStyle = TextStyle::new(18., 400.).lh(28.);
    pub const LABEL: TextStyle = TextStyle::new(13., 500.);

    pub fn new(dark: bool) -> Self {
        let pair = |light, night| Color::srgb(if dark { night } else { light });
        let accent = pair(0x096960, 0x83d4bf);
        Self {
            paper: pair(0xfcfbf7, 0x191e20),
            ink: pair(0x242b2e, 0xe9e7df),
            secondary: pair(0x566465, 0xb2bfbd),
            syntax: pair(0x818985, 0x899895),
            code: pair(0x864628, 0xf4b589),
            wash: pair(0xf0efea, 0x262e31),
            accent,
            caret: accent,
            selection: accent.alpha(if dark { 0.28 } else { 0.19 }),
        }
    }
}
