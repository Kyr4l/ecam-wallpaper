//! Colours of the display, by theme.

use crate::alerts::Level;
use crate::config::Config;

pub type Rgba = [u8; 4];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Palette {
    pub bg: Rgba,
    pub panel: Rgba,
    pub white: Rgba,
    pub line: Rgba,
    pub green: Rgba,
    pub cyan: Rgba,
    pub amber: Rgba,
    pub red: Rgba,
    pub dim: Rgba,
    pub grey: Rgba,
    pub track: Rgba,
}

/// Darkens an opaque colour.
pub(crate) fn shade([r, g, b, a]: Rgba, by: f32) -> Rgba {
    let [r, g, b] = [r, g, b].map(|c| (f32::from(c) * by.clamp(0.0, 1.0)).round() as u8);
    [r, g, b, a]
}

impl Palette {
    /// 0 ECAM, 1 CRT, 2 ICE, 3 NIGHT. Amber and red are the same in every
    /// theme: an alert must look like one.
    pub fn theme(theme: u8) -> Self {
        let [white, line, green, cyan] = match theme {
            1 => [[0xdf, 0xe3, 0xda, 255], [0xae, 0xb5, 0xa8, 255], [0x6f, 0xd3, 0x6a, 255], [0x6c, 0xc3, 0xd6, 255]],
            2 => [[0xf1, 0xf4, 0xf5, 255], [0x8f, 0xa3, 0xb0, 255], [0xd5, 0xec, 0xff, 255], [0x7f, 0xb6, 0xff, 255]],
            3 => [[0xb9, 0x8a, 0x80, 255], [0x7d, 0x5a, 0x53, 255], [0xd0, 0x70, 0x5f, 255], [0xa8, 0x78, 0x6e, 255]],
            _ => [[0xf1, 0xf4, 0xf5, 255], [0xc9, 0xd1, 0xd6, 255], [0x2f, 0xe3, 0x5b, 255], [0x3f, 0xd8, 0xf5, 255]],
        };
        Self {
            bg: [0x12, 0x18, 0x1c, 255],
            panel: [0x02, 0x04, 0x05, 255],
            white,
            line,
            green,
            cyan,
            amber: [0xff, 0x9d, 0x26, 255],
            red: [0xff, 0x41, 0x36, 255],
            dim: [0x59, 0x65, 0x6c, 255],
            grey: [0x9a, 0xa6, 0xad, 255],
            track: [0x29, 0x34, 0x3a, 255],
        }
    }

    fn custom(c: &Config) -> Self {
        Self {
            white: c.color_text,
            line: c.color_lines,
            green: c.color_normal,
            cyan: c.color_units,
            amber: c.color_caution,
            red: c.color_warning,
            dim: shade(c.color_lines, 0.45),
            grey: shade(c.color_text, 0.65),
            track: shade(c.color_lines, 0.25),
            ..Self::theme(0)
        }
    }

    pub fn desktop(c: &Config) -> Self {
        let p = if c.theme == 4 { Self::custom(c) } else { Self::theme(c.theme.clamp(0, 3) as u8) };
        match c.background {
            1 => p,
            2 => Self { bg: c.color_background, panel: c.color_panel, ..p },
            _ => Self { bg: [0, 0, 0, 255], panel: [0, 0, 0, 255], ..p },
        }
    }

    /// The colour of a value, given the worst alert about it.
    pub fn status(&self, worst: Option<Level>) -> Rgba {
        match worst {
            Some(Level::Warning) => self.red,
            Some(Level::Caution) => self.amber,
            None => self.green,
        }
    }

    pub fn dimmed(self, by: f32) -> Self {
        let f = |c| shade(c, by);
        Self {
            bg: f(self.bg),
            panel: f(self.panel),
            white: f(self.white),
            line: f(self.line),
            green: f(self.green),
            cyan: f(self.cyan),
            amber: f(self.amber),
            red: f(self.red),
            dim: f(self.dim),
            grey: f(self.grey),
            track: f(self.track),
        }
    }
}
