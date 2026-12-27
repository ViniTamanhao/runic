use rune::{Color, Family, TextStyle};

/// Shared writing surface and chrome tokens, chosen by the host.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub body: TextStyle,
    pub label: TextStyle,
    pub mono: Family,
    pub mono_size: Option<f32>,
    pub width: f32,
    pub gutter: f32,
    pub radius: f32,
    pub border: f32,
    pub gap: f32,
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
    pub const FOCUS_WIDTH: f32 = 1.5;
    pub const FOCUS_INSET: f32 = -1.;
    pub const CODE_PAD: f32 = 1.5;
    pub const BLOCK_OUTSET: f32 = 10.;
    pub const QUOTE_RAIL: f32 = 2.;
    pub const HOVER_SECONDS: f32 = 0.08;
    pub const BODY: TextStyle = TextStyle::new(17., 400.).lh(28.);
    pub const LABEL: TextStyle = TextStyle::new(13., 500.);

    pub const SECTION: TextStyle = TextStyle::new(14., 600.);
    pub const BADGE: TextStyle = TextStyle::new(12., 600.);
    pub const PANEL: TextStyle = TextStyle::new(15., 650.);
    pub const QUERY: TextStyle = TextStyle::new(16., 500.);
    pub const RESULT: TextStyle = TextStyle::new(14., 550.);
    pub const PREVIEW: TextStyle = TextStyle::new(15., 400.).lh(23.);
    pub const CAPTION: TextStyle = TextStyle::new(12., 500.);
    pub const TITLE: TextStyle = TextStyle::new(20., 600.);

    /// Quiet feedback on either neutral surface.
    pub fn hover(self) -> Color {
        self.ink.alpha(0.08)
    }

    pub fn divider(self) -> Color {
        self.ink.alpha(0.10)
    }

    /// Derive chrome styles from the interface scale.
    pub fn interface(self, base: TextStyle) -> TextStyle {
        let scale = self.label.size / Self::LABEL.size;
        TextStyle {
            family: self.label.family,
            size: base.size * scale,
            line_height: if base.line_height > 0. {
                base.line_height * scale
            } else {
                self.label.line_height * (base.size / Self::LABEL.size)
            },
            ..base
        }
    }

    pub fn space(self, units: f32) -> f32 {
        self.gap * units
    }
    pub fn active_fill(self) -> Color {
        self.accent.alpha(0.08)
    }
    pub fn muted_ring(self) -> Color {
        self.accent.alpha(0.6)
    }
    pub fn menu_shadow(self) -> Color {
        Color::BLACK.alpha(0.16)
    }
    pub fn current_match(self) -> Color {
        self.accent.alpha(0.42)
    }
    pub fn other_match(self) -> Color {
        self.code.alpha(0.22)
    }

    pub(crate) fn hash_bits<H: std::hash::Hasher>(self, h: &mut H) {
        use std::hash::Hash;
        self.body.hash(h);
        self.label.hash(h);
        self.mono.hash(h);
        self.mono_size.map(f32::to_bits).hash(h);
        self.width.to_bits().hash(h);
        self.gutter.to_bits().hash(h);
        self.radius.to_bits().hash(h);
        self.border.to_bits().hash(h);
        self.gap.to_bits().hash(h);
        self.paper.hash(h);
        self.ink.hash(h);
        self.secondary.hash(h);
        self.accent.hash(h);
        self.syntax.hash(h);
        self.code.hash(h);
        self.wash.hash(h);
        self.caret.hash(h);
        self.selection.hash(h);
    }

    pub fn readable(self) -> bool {
        let l = |c: Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
        [self.paper, self.wash, self.selection]
            .into_iter()
            .all(|bg| {
                [
                    self.caret,
                    self.ink,
                    self.secondary,
                    self.accent,
                    self.syntax,
                    self.code,
                ]
                .into_iter()
                .all(|fg| {
                    let (a, b) = (l(fg), l(bg));
                    (a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.5
                })
            })
    }

    pub fn new(dark: bool) -> Self {
        let pair = |light, night| Color::srgb(if dark { night } else { light });
        let accent = pair(0x994013, 0xffa66b);
        Self {
            body: Self::BODY,
            label: Self::LABEL,
            mono: Family::Mono,
            mono_size: None,
            width: Self::WIDTH,
            gutter: Self::GUTTER,
            radius: Self::RADIUS,
            border: 1.,
            gap: 4.,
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
