//! Resolve both appearance slots at configuration boundaries only.
use crate::config::{parse_toml_string, strip_comment};
use rune::Family;
use runic_edit::Theme;
use std::{
    collections::HashSet,
    io::{self, Read},
    path::Path,
};

/// App-only surface policy. Keep animation tracks in Rune, outside editor state.
#[derive(Clone, Copy)]
pub(super) struct Effects {
    pub animate: bool,
    pub glass: bool,
    pub blur: bool,
}

impl Effects {
    pub fn resolve(
        config: crate::config::EffectiveConfig,
        reduced: bool,
        blur_allowed: bool,
    ) -> Self {
        Self {
            animate: config.effects && config.motion && !reduced,
            glass: config.effects && blur_allowed && config.transparency.unwrap_or(true),
            blur: config.blur.unwrap_or(true),
        }
    }

    pub fn feedback(self) -> rune::Anim {
        if self.animate {
            rune::Spring::new(0.13, 0.).into()
        } else {
            rune::Anim::INSTANT
        }
    }

    fn surface(self, el: rune::El, transition: rune::Transition) -> rune::El {
        use rune::{Spring, Transition};
        if !self.animate {
            return el.transition(Transition::none()).instant_changes();
        }
        el.animated_changes()
            .transition(transition)
            .transition_motion(Spring::new(0.22, 0.), Spring::new(0.16, 0.))
            .enter_in_instant()
    }

    pub fn sidebar(self, panel: rune::El) -> rune::El {
        self.surface(
            panel,
            rune::Transition::offset(-14., 0.).combined(rune::Transition::opacity()),
        )
    }

    pub fn overlay(self, panel: rune::El) -> rune::El {
        let mut transition = rune::Transition::offset(0., -10.)
            .combined(rune::Transition::opacity())
            .combined(rune::Transition::scale(0.985));
        transition.insertion.opacity = 0.42;
        self.surface(panel, transition)
    }

    pub fn menu(self, panel: rune::El, t: Theme) -> rune::El {
        let mut transition = rune::Transition::offset(0., -4.);
        transition.insertion.opacity = 0.88;
        self.surface(self.material(panel, t), transition)
    }

    pub fn search(self, panel: rune::El, t: Theme) -> rune::El {
        self.overlay(self.material(
            panel.border_sides([t.border; 4], Self::surface_border(t)),
            t,
        ))
    }

    pub fn dialog(self, panel: rune::El, t: Theme) -> rune::El {
        self.overlay(self.material(
            panel.border_sides([t.border; 4], Self::surface_border(t)),
            t,
        ))
    }

    pub fn backdrop(self, el: rune::El) -> rune::El {
        self.surface(el, rune::Transition::opacity())
    }

    pub fn scrim(self, dark: bool) -> rune::Color {
        let alpha = match (dark, self.glass) {
            (true, true) => 0.46,
            (true, false) => 0.36,
            (false, true) => 0.22,
            (false, false) => 0.16,
        };
        rune::Color::BLACK.alpha(alpha)
    }

    pub fn surface_border(t: Theme) -> rune::Color {
        t.ink.alpha(0.16)
    }

    pub fn destructive(t: Theme) -> rune::Color {
        let luma = 0.2126 * t.paper.r + 0.7152 * t.paper.g + 0.0722 * t.paper.b;
        if luma < 0.25 {
            rune::Color::srgb(0xf08074)
        } else {
            rune::Color::srgb(0xa63228)
        }
    }

    fn material(self, panel: rune::El, t: Theme) -> rune::El {
        let panel = if self.glass {
            panel
                .backdrop_blur(if self.blur { 8. } else { 0. })
                .fill(t.paper.alpha(0.93))
        } else {
            panel.fill(t.paper)
        };
        panel.shadow(4., 16., t.menu_shadow())
    }

    pub fn tab(self, tab: rune::El) -> rune::El {
        if self.animate {
            tab.press_scale(0.985)
                .press_motion(self.feedback(), self.feedback())
        } else {
            tab
        }
    }
}

pub fn defaults() -> [Theme; 2] {
    [Theme::new(false), Theme::new(true)]
}

fn read(dir: &Path, name: &str) -> io::Result<String> {
    use rustix::fs::{Mode, OFlags, open, openat};
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK;
    let root = open(dir, flags | OFlags::DIRECTORY, Mode::empty())?;
    let file = std::fs::File::from(openat(root, name, flags, Mode::empty())?);
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("expected regular theme file"));
    }
    let mut data = String::new();
    file.take(16385).read_to_string(&mut data)?;
    if data.len() > 16384 {
        return Err(io::Error::other("theme exceeds 16 KiB"));
    }
    Ok(data)
}

pub fn load(paths: [Option<&Path>; 2]) -> ([Theme; 2], Vec<String>) {
    let mut pair = defaults();
    let mut warnings = Vec::new();
    for dir in paths.into_iter().flatten().filter_map(Path::parent) {
        for (slot, name) in pair.iter_mut().zip(["light.toml", "dark.toml"]) {
            let path = dir.join(name);
            let result = match read(dir, name) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => Err(e.to_string()),
                Ok(input) => parse(&input, *slot),
            };
            match result {
                Ok((theme, notes)) => {
                    *slot = theme;
                    for note in notes {
                        warnings.push(format!("{} · {note}", path.display()));
                    }
                }
                Err(e) => {
                    warnings.push(format!("{} · {e} · using inherited theme", path.display()))
                }
            }
        }
    }
    (pair, warnings)
}

fn parse(input: &str, mut t: Theme) -> Result<(Theme, Vec<String>), String> {
    let mut seen = HashSet::new();
    let mut notes = Vec::new();
    for (i, line) in input.lines().enumerate() {
        let line = strip_comment(line)?.trim();
        if line.is_empty() {
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| format!("line {} expected key = value", i + 1))?;
        let (key, v) = (key.trim(), value.trim());
        if !seen.insert(key) {
            return Err(format!("duplicate {key}"));
        }
        let number = |min: u16, max: u16| {
            v.parse::<u16>()
                .ok()
                .filter(|n| n.to_string() == v && (min..=max).contains(n))
                .map(f32::from)
                .ok_or_else(|| format!("{key} expected integer {min}..{max}"))
        };
        let color = || {
            let s = parse_toml_string(v)?;
            s.strip_prefix('#')
                .filter(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .map(rune::Color::srgb)
                .ok_or_else(|| format!("{key} expected #RRGGBB"))
        };
        match key {
            "version" if v == "1" => (),
            "version" => return Err("expected version = 1".into()),
            "paper" => t.paper = color()?,
            "wash" => t.wash = color()?,
            "ink" => t.ink = color()?,
            "secondary" => t.secondary = color()?,
            "syntax" => t.syntax = color()?,
            "code" => t.code = color()?,
            "selection" => t.selection = color()?,
            "accent" => t.accent = color()?,
            "caret" => t.caret = color()?,
            "width" => t.width = number(320, 1600)?,
            "gutter" => t.gutter = number(8, 48)?,
            "radius" => t.radius = number(0, 14)?,
            "gap" => t.gap = number(2, 6)?,
            "border" => t.border = number(1, 3)?,
            "writing_size" => t.body.size = number(12, 32)?,
            "writing_height" => t.body.line_height = number(16, 64)?,
            "interface_size" => t.label.size = number(11, 16)?,
            "interface_height" => t.label.line_height = number(13, 22)?,
            "mono_size" => t.mono_size = Some(number(10, 32)?),
            "writing_font" | "interface_font" | "mono_font" => {
                let name = parse_toml_string(v)?;
                if name.trim().is_empty()
                    || name.len() > 96
                    || name.contains(['/', '\\', ',', '"'])
                    || name.chars().any(char::is_control)
                {
                    return Err(format!("invalid family for {key}"));
                }
                let dest = match key {
                    "writing_font" => &mut t.body.family,
                    "interface_font" => &mut t.label.family,
                    _ => &mut t.mono,
                };
                *dest = match name.as_str() {
                    "sans" => Family::Sans,
                    "mono" => Family::Mono,
                    "system-mono" => Family::SystemMono,
                    _ if rune::text::installed_families()
                        .iter()
                        .any(|f| f.name() == name) =>
                    {
                        Family::try_intern(&name).ok_or("Rune font name pool full")?
                    }
                    _ => {
                        notes.push(format!("{key} {name:?} unavailable, using inherited font"));
                        continue;
                    }
                }
            }
            _ => return Err(format!("unknown theme key {key}")),
        }
    }
    if !seen.contains("version") {
        return Err("missing version = 1".into());
    }
    if t.body.line_height < t.body.size.max(t.mono_size.unwrap_or_default())
        || t.label.line_px() < t.label.size
    {
        return Err("increase line height to cover font size".into());
    }
    if !t.readable() {
        return Err("text contrast below 4.5 on paper, wash or selection".into());
    }
    Ok((t, notes))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layered_theme() {
        let base = Theme::new(false);
        let (global, notes) = parse(include_str!("../../../examples/light.toml"), base).unwrap();
        assert!(notes.is_empty());
        let (local, notes) = parse(
            "version=1\nwidth=640\nmono_font='Missing Runic 314159'",
            global,
        )
        .unwrap();
        assert_eq!(local.width, 640.);
        assert_eq!(local.body, global.body);
        assert_eq!(local.mono, global.mono);
        assert_eq!(notes.len(), 1);
        assert_ne!(local.paper, base.paper);
    }
    #[test]
    fn invalid_layers() {
        for s in [
            "version=2",
            "width=0",
            "width=500\nwidth=700",
            "foo=true",
            "ink='#fbf9f4'",
            "writing_height=16",
            "mono_font='../bad'",
            "ink='#zzzzzz'",
        ] {
            assert!(
                parse(&format!("version=1\n{s}"), Theme::new(false)).is_err(),
                "{s}"
            );
        }
        assert!(parse("", Theme::new(true)).is_err());
    }
}
