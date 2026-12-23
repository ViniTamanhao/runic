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
    pub const WIDTH: f32 = 756.;
    pub const GUTTER: f32 = 32.;
    pub const RADIUS: f32 = 7.;
    pub const HOVER_SECONDS: f32 = 0.12;
    pub const BODY: TextStyle = TextStyle::new(17., 400.).lh(28.);
    pub const LABEL: TextStyle = TextStyle::new(13., 500.);

    pub const CAPTION: TextStyle = TextStyle::new(12., 500.);
    pub const TITLE: TextStyle = TextStyle::new(20., 600.);

    /// Quiet feedback on either neutral surface.
    pub fn hover(self) -> Color {
        self.ink.alpha(0.08)
    }

    pub fn divider(self) -> Color {
        self.ink.alpha(0.10)
    }

    pub fn new(dark: bool) -> Self {
        let pair = |light, night| Color::srgb(if dark { night } else { light });
        let accent = pair(0x994013, 0xffa66b);
        Self {
            paper: pair(0xfbf9f4, 0x151515),
            ink: pair(0x292722, 0xeceae6),
            secondary: pair(0x615d56, 0xb8b5af),
            syntax: pair(0x665f55, 0xa6a19b),
            code: pair(0x73442c, 0xe6c1a6),
            wash: pair(0xf1eee7, 0x212121),
            accent,
            caret: accent,
            selection: pair(0xf1e2d6, 0x382b22),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writing_colors_have_readable_contrast() {
        // Rune stores linear sRGB.
        let luminance = |c: Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
        for dark in [false, true] {
            let t = Theme::new(dark);
            for bg in [t.paper, t.wash, t.selection] {
                for fg in [t.ink, t.secondary, t.accent, t.syntax, t.code] {
                    let (a, b) = (luminance(fg), luminance(bg));
                    assert!(
                        (a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.5,
                        "{fg:?} on {bg:?}"
                    );
                }
            }
        }
    }
}
