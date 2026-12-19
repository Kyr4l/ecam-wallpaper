//! Coloured triangles and text runs, and the shapes everything is drawn with.
//!
//! Edges are antialiased with a one-pixel transparent fringe, so the front end
//! needs no multisampling and no shaders of its own.

use crate::desktop::{Basis, Plan};
use crate::palette::{Palette, Rgba};
use std::f32::consts::PI;

/// Advance width of every B612 Mono glyph, in ems.
pub(crate) const ADVANCE: f32 = 0.65;

/// Matches Qt's `QSGGeometry::ColoredPoint2D`; colour is premultiplied.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub x: f32,
    pub y: f32,
    pub rgba: Rgba,
}

/// Text at a left edge and baseline. The characters are
/// `Scene::text[offset..offset + len]`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextRun {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub offset: u32,
    pub len: u32,
    pub rgba: Rgba,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct View {
    pub width: f32,
    pub height: f32,
    /// Physical pixels per logical pixel.
    pub dpr: f32,
    /// Counts up whenever the next system page is due.
    pub page: u32,
    /// Counts up whenever the picture should move against burn-in.
    pub shift: u32,
}

#[derive(Default)]
pub struct Scene {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
    pub runs: Vec<TextRun>,
    pub text: String,
    pub(crate) scale: f32,
    pub(crate) dx: f32,
    pub(crate) dy: f32,
    /// One physical pixel, in design units.
    pub(crate) px: f32,
    pub(crate) pal: Palette,
    /// Factor on every line's thickness.
    pub(crate) weight: f32,
    /// The last layout, and what it was made from.
    pub(crate) plan: Option<(Basis, Plan)>,
    /// The page setting at the last drawing, and the alerts that were there
    /// when someone chose a page: they may not call up another one any more.
    pub(crate) chosen: Option<i32>,
    pub(crate) dismissed: Vec<(&'static str, String)>,
}

#[derive(Clone, Copy)]
pub(crate) enum At {
    Left,
    Mid,
    Right,
}
use At::*;

impl Scene {
    /// Empties the scene and sets how design units map to the screen.
    pub(crate) fn reset(&mut self, scale: f32, dpr: f32, dx: f32, dy: f32) {
        self.vertices.clear();
        self.indices.clear();
        self.runs.clear();
        self.text.clear();
        self.scale = scale.max(0.01);
        self.px = 1.0 / (self.scale * dpr.max(0.5));
        (self.dx, self.dy) = (dx, dy);
        self.weight = 1.0;
    }

    /// Thickness of a straight line; below one pixel it could vanish.
    pub(crate) fn thick(&self, t: f32) -> f32 {
        (t * self.weight).max(self.px)
    }

    // ---- primitives -----------------------------------------------------

    fn vertex(&mut self, x: f32, y: f32, rgba: Rgba) {
        self.vertices.push(Vertex { x: self.dx + x * self.scale, y: self.dy + y * self.scale, rgba });
    }

    pub(crate) fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba) {
        let i = self.vertices.len() as u16;
        for (x, y) in [(x, y), (x + w, y), (x + w, y + h), (x, y + h)] {
            self.vertex(x, y, c);
        }
        self.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    }

    pub(crate) fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, t: f32, c: Rgba) {
        let t = self.thick(t);
        let o = t / 2.0;
        self.rect(x - o, y - o, w + t, t, c);
        self.rect(x - o, y + h - o, w + t, t, c);
        self.rect(x - o, y + o, t, h - t, c);
        self.rect(x + w - o, y + o, t, h - t, c);
    }

    pub(crate) fn hline(&mut self, x0: f32, x1: f32, y: f32, t: f32, c: Rgba) {
        let t = self.thick(t);
        self.rect(x0, y - t / 2.0, x1 - x0, t, c);
    }

    pub(crate) fn vline(&mut self, x: f32, y0: f32, y1: f32, t: f32, c: Rgba) {
        let t = self.thick(t);
        self.rect(x - t / 2.0, y0, t, y1 - y0, c);
    }

    /// A stroked path. Each item is a point and its unit normal.
    fn strip(&mut self, points: impl Iterator<Item = [f32; 4]>, t: f32, c: Rgba) {
        let t = t * self.weight;
        let (inner, outer) = ((t - self.px).max(0.0) / 2.0, (t + self.px) / 2.0);
        let first = self.vertices.len() as u16;
        let mut n = 0;
        for [x, y, nx, ny] in points {
            for (d, c) in [(-outer, [0; 4]), (-inner, c), (inner, c), (outer, [0; 4])] {
                self.vertex(x + nx * d, y + ny * d, c);
            }
            n += 1;
        }
        for k in 1..n {
            let (a, b) = (first + 4 * (k - 1), first + 4 * k);
            for j in 0..3 {
                self.indices.extend([a + j, a + j + 1, b + j + 1, a + j, b + j + 1, b + j]);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    /// Angles in degrees, counter-clockwise from the right; sweeps from `a` down to `b`.
    pub(crate) fn arc(&mut self, cx: f32, cy: f32, r: f32, a: f32, b: f32, t: f32, c: Rgba) {
        // Segment length that keeps the flattening error under 0.1 px.
        let step = (8.0 * 0.1 * self.px / r).sqrt().max(0.01);
        let n = (((a - b) * PI / 180.0 / step).ceil() as u32).clamp(2, 200);
        self.strip(
            (0..=n).map(|i| {
                let (sin, cos) = ((a + (b - a) * i as f32 / n as f32) * PI / 180.0).sin_cos();
                [cx + r * cos, cy - r * sin, cos, -sin]
            }),
            t,
            c,
        );
    }

    /// A straight line in any direction.
    pub(crate) fn slope(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, t: f32, c: Rgba) {
        let length = (x1 - x0).hypot(y1 - y0).max(0.01);
        let (nx, ny) = ((y0 - y1) / length, (x1 - x0) / length);
        self.strip([[x0, y0, nx, ny], [x1, y1, nx, ny]].into_iter(), t, c);
    }

    #[allow(clippy::too_many_arguments)]
    /// A line along a radius, for needles and ticks.
    pub(crate) fn ray(&mut self, cx: f32, cy: f32, r0: f32, r1: f32, deg: f32, t: f32, c: Rgba) {
        let (sin, cos) = (deg * PI / 180.0).sin_cos();
        self.strip([r0, r1].map(|r| [cx + r * cos, cy - r * sin, sin, cos]).into_iter(), t, c);
    }

    pub(crate) fn label(&mut self, at: At, x: f32, y: f32, size: f32, c: Rgba, s: &str) {
        let width = s.chars().count() as f32 * ADVANCE * size;
        let x = match at {
            Left => x,
            Mid => x - width / 2.0,
            Right => x - width,
        };
        self.runs.push(TextRun {
            x: self.dx + x * self.scale,
            y: self.dy + y * self.scale,
            size: size * self.scale,
            offset: self.text.len() as u32,
            len: s.len() as u32,
            rgba: c,
        });
        self.text.push_str(s);
    }

    pub(crate) fn underlined(&mut self, x: f32, y: f32, size: f32, c: Rgba, s: &str) {
        self.label(Left, x, y, size, c, s);
        self.rect(x, y + size * 0.16, s.chars().count() as f32 * ADVANCE * size, 1.5_f32.max(self.px), c);
    }

    pub(crate) fn triangle(&mut self, points: [(f32, f32); 3], c: Rgba) {
        let i = self.vertices.len() as u16;
        for (x, y) in points {
            self.vertex(x, y, c);
        }
        self.indices.extend([i, i + 1, i + 2]);
    }
}

pub(crate) fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_owned()
    } else {
        s.chars().take(max.saturating_sub(1)).chain(['…']).collect()
    }
}
