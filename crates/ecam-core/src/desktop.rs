//! The desktop layout. Nothing here has a fixed place: each display takes the
//! shape of its part of the screen, the system page flows its sections into as
//! many columns as fit, and the size of everything is the largest at which all
//! sections have room.

use crate::alerts::{Alert, Level, Page};
use crate::config::Config;
use crate::palette::{Palette, Rgba, shade};
use crate::scene::At::*;
use crate::scene::{ADVANCE, Scene, View, clip};
use crate::snapshot::*;
use std::f32::consts::PI;

/// How far the picture moves against burn-in, in pixels.
const SHIFT: f32 = 3.0;

// All further lengths are in design units, in which normal text is 20 high.
/// Free space inside a display.
const PAD: f32 = 24.0;
const LINE_STEP: f32 = 34.0;
/// Width of a letter of normal text.
const LETTER: f32 = 20.0 * ADVANCE;

/// The narrowest column of the system display, and the space between two.
const COLUMN: f32 = 340.0;
const BETWEEN: f32 = 30.0;
/// Least space between two sections of a column.
const GAP: f32 = 34.0;
/// Height of a section's heading.
const HEAD: f32 = 34.0;
/// What title and status line take from the system display's height.
const TITLE: f32 = 64.0;
const STATUS: f32 = 112.0;

/// The narrowest engine, and what else stands beside the engines.
const ENGINE: f32 = 160.0;
const NAMES: f32 = 72.0;
const NAMES_MID: f32 = 110.0;
const SIDE: f32 = 166.0;
/// Space between the engines and the resource bars.
const MARGIN: f32 = 44.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Area {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

/// Where the displays go, in pixels, and how many pixels a design unit has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Plan {
    unit: f32,
    left: Option<Area>,
    right: Option<Area>,
}

/// A part of the system display.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Section {
    Disks,
    Pressure,
    Network,
    Temperature,
    Cores,
    Cooling,
    Power,
}
use Section::*;

/// One column of gauges.
#[derive(Default)]
struct Engine {
    name: String,
    load: Option<f32>,
    temp: Option<f32>,
    /// Where the red part of the temperature scale starts.
    red: f32,
    fan: String,
    fan_fault: bool,
    clock: String,
    slow: bool,
}

/// What the gauge slots show. Two fans share a column.
#[derive(Default)]
struct Gauges {
    engines: Vec<Engine>,
    fans: Vec<usize>,
}

impl Gauges {
    fn of(s: &Snapshot, alerts: &[Alert], cfg: &Config) -> Self {
        let slots = [cfg.engine1, cfg.engine2, cfg.engine3, cfg.engine4, cfg.engine5];
        Self {
            engines: slots.iter().filter_map(|&w| engine(w, s, alerts, cfg)).collect(),
            fans: slots.iter().filter(|w| (5..=8).contains(*w)).map(|w| *w as usize - 5).filter(|i| *i < s.fans.len()).collect(),
        }
    }

    fn columns(&self) -> usize {
        self.engines.len() + self.fans.len().div_ceil(2)
    }
}

/// A resource bar: name, unit, value, percentage, colour, and for zram the
/// memory it takes up and its ratio.
struct Bar {
    name: String,
    unit: &'static str,
    value: String,
    percent: f32,
    color: Rgba,
    zram: Option<(String, f32)>,
}

// ---- planning: arithmetic only, so that many plans can be tried -------------

fn own(page: Page) -> &'static [Section] {
    match page {
        Page::System => &[Disks, Pressure, Network, Temperature],
        Page::Elec => &[Power],
        Page::Engine => &[Cores, Cooling],
        Page::Storage => &[Disks],
    }
}

/// The sections of a page, or of the overview.
fn sections(page: Option<Page>, s: &Snapshot) -> Vec<Section> {
    let mut all = page.map_or(&[Disks, Pressure, Network, Temperature, Cores, Cooling, Power][..], own).to_vec();
    all.retain(|p| match p {
        Disks => !s.disks.is_empty(),
        Pressure => s.pressure.is_some(),
        Network => !s.nets.is_empty(),
        Temperature => !temperatures(s).is_empty(),
        Cores => !s.cores.is_empty(),
        Cooling => !s.fans.is_empty() || s.cpu_mhz.is_some(),
        Power => s.battery.is_some() || page == Some(Page::Elec),
    });
    all
}

fn temperatures(s: &Snapshot) -> Vec<(String, Option<f32>)> {
    let hottest = s.cores.iter().filter_map(|c| c.temp).reduce(f32::max);
    let cards = s.gpus.iter().enumerate().filter(|(_, g)| g.discrete || g.temp.is_some());
    let mut list = vec![];
    list.extend(s.cpu_temp.map(|t| ("CPU PKG".into(), Some(t))));
    list.extend(hottest.map(|t| ("CORES MAX".into(), Some(t))));
    // A sleeping card keeps its line, or the page would change all the time.
    list.extend(cards.map(|(i, g)| (s.gpu_title(i), g.temp)));
    list.extend(s.nvme_temp.map(|t| ("NVME".into(), Some(t))));
    list.extend(s.pch_temp.map(|t| ("CHIPSET".into(), Some(t))));
    list.truncate(8);
    list
}

const MOST_DISKS: usize = 6;
/// Cores in a row, and the least height of one.
const MOST_CORES: usize = 12;
const CORE_HEIGHT: f32 = 190.0;
const MOST_FANS: usize = 4;
/// Between the fans and the rows below them.
const FAN_GAP: f32 = 12.0;

/// Disks beside each other, and rows of them.
fn tanks(s: &Snapshot, w: f32) -> (usize, usize) {
    let n = s.disks.len().clamp(1, MOST_DISKS);
    let across = (((w + 20.0) / 220.0) as usize).clamp(1, n);
    (across, n.div_ceil(across))
}

/// Fans beside each other, and rows of them.
fn fan_dials(s: &Snapshot, w: f32) -> (usize, usize) {
    let n = s.fans.len().min(MOST_FANS);
    let across = if w / n.max(1) as f32 >= 110.0 { n.max(1) } else { 2 };
    (across, n.div_ceil(across))
}

impl Section {
    /// The least height at this width, and how much more it can use.
    /// Counts that change often are rounded up, or the whole picture would
    /// change its size with them.
    fn height(self, w: f32, s: &Snapshot) -> (f32, f32) {
        let (body, spare) = match self {
            Disks => {
                let rows = tanks(s, w).1 as f32;
                (116.0 * rows, 70.0 * rows)
            }
            Pressure => ((w / 6.0 - 10.0).min(62.0) + 70.0, 40.0),
            Network => {
                let rows = s.nets.len().clamp(3, 4) as f32 + 1.0;
                (LINE_STEP * rows, 18.0 * rows)
            }
            Temperature => {
                let rows = temperatures(s).len() as f32;
                (LINE_STEP * rows, 18.0 * rows)
            }
            Cores => (CORE_HEIGHT, 220.0),
            Cooling => {
                let (across, rows) = fan_dials(s, w);
                let dial = (w / across as f32 / 2.0 - 18.0).min(52.0) + 70.0;
                (dial * rows as f32 + FAN_GAP + 2.0 * LINE_STEP, 60.0)
            }
            Power if s.battery.is_some() => (378.0, 140.0),
            Power => (270.0, 140.0),
        };
        (HEAD + body, spare)
    }
}

/// Sections with their places.
type Placed = Vec<(Section, Area)>;

/// Puts as many sections as fit into at most so many columns; earlier ones go
/// first. Of several ways the one that leaves the least space unused wins.
fn place(list: &[Section], columns: usize, w: f32, h: f32, s: &Snapshot) -> Placed {
    let most = (((w + BETWEEN) / (COLUMN + BETWEEN)) as usize).clamp(1, list.len().clamp(1, columns));
    let used = |p: &Placed| p.iter().map(|(_, a)| a.w * a.h).sum::<f32>();
    let mut best = vec![];
    for columns in 1..=most {
        let width = (w - BETWEEN * (columns - 1) as f32) / columns as f32;
        let mut tall_first = list.to_vec();
        tall_first.sort_by(|a, b| b.height(width, s).0.total_cmp(&a.height(width, s).0));
        for order in [list, &tall_first] {
            let found = in_columns(order, list, columns, width, h, s);
            if found.len() > best.len() || found.len() == best.len() && used(&found) > used(&best) * 1.03 {
                best = found;
            }
        }
    }
    best
}

#[derive(Clone, Default)]
struct Column {
    height: f32,
    /// Place in the list, section, least height, and what more it can use.
    parts: Vec<(usize, Section, f32, f32)>,
}

/// Fills the columns in the given order, then sorts them by `list`.
fn in_columns(order: &[Section], list: &[Section], columns: usize, w: f32, h: f32, s: &Snapshot) -> Placed {
    let mut filled = vec![Column::default(); columns];
    for &p in order {
        let (need, spare) = p.height(w, s);
        let column = filled.iter_mut().min_by(|a, b| a.height.total_cmp(&b.height)).expect("at least one column");
        let start = if column.parts.is_empty() { 0.0 } else { column.height + GAP };
        if start + need <= h {
            column.height = start + need;
            column.parts.push((list.iter().position(|q| *q == p).unwrap_or(0), p, need, spare));
        }
    }
    for c in &mut filled {
        c.parts.sort_by_key(|p| p.0);
    }
    filled.sort_by_key(|c| c.parts.first().map_or(usize::MAX, |p| p.0));
    let mut out = vec![];
    for (i, Column { height, parts }) in filled.into_iter().enumerate() {
        // What is left over first enlarges the sections, then the gaps.
        let (left, spare) = (h - height, parts.iter().map(|p| p.3).sum::<f32>());
        let share = if spare > 0.0 { (left / spare).min(1.0) } else { 0.0 };
        let gap = GAP + (left - spare * share) / parts.len().saturating_sub(1).max(1) as f32;
        let mut y = 0.0;
        for (_, p, need, spare) in parts {
            let h = need + spare * share;
            out.push((p, Area { x: i as f32 * (w + BETWEEN), y, w, h }));
            y += h + gap;
        }
    }
    out
}

/// Two columns of two sections look torn when the lower ones start at different
/// heights, so the later one moves up if it can.
fn in_rows(placed: &mut Placed) {
    let mut lower: Vec<usize> = (0..placed.len()).filter(|&i| placed[i].1.y > 0.0).collect();
    if placed.len() != 4 || lower.len() != 2 || placed[lower[0]].1.x == placed[lower[1]].1.x {
        return;
    }
    lower.sort_by(|&a, &b| placed[a].1.y.total_cmp(&placed[b].1.y));
    let (target, late) = (placed[lower[0]].1.y, placed[lower[1]].1);
    let above = placed.iter().find(|(_, a)| a.x == late.x && a.y == 0.0).map_or(0.0, |(_, a)| a.h);
    if above + GAP <= target {
        placed[lower[1]].1 = Area { y: target, h: late.h + late.y - target, ..late };
    }
}

/// Width that the engine display needs.
fn engines_width(engines: usize) -> f32 {
    let row = if engines > 2 { NAMES + engines as f32 * ENGINE } else { NAMES_MID + 2.0 * ENGINE };
    row + MARGIN + SIDE + 2.0 * PAD
}

/// Nothing shows where a display ends, so its inner margin would only look like
/// free space that nobody asked for.
fn frameless(cfg: &Config) -> bool {
    let p = Palette::desktop(cfg);
    !cfg.panel_border && (cfg.panel_opacity <= 0 || cfg.background_image.is_empty() && p.panel == p.bg)
}

/// The inner margins of a display that lie beyond its area, in design units.
#[derive(Clone, Copy, Default)]
struct Trim {
    top: f32,
    bottom: f32,
    left: f32,
    right: f32,
}

impl Trim {
    fn size(self, a: Area, unit: f32) -> (f32, f32) {
        (a.w / unit + self.left + self.right, a.h / unit + self.top + self.bottom)
    }

    /// The largest unit at which an area has this many design units.
    fn limit(self, a: Area, w: f32, h: f32) -> f32 {
        (a.w / (w - self.left - self.right)).min(a.h / (h - self.top - self.bottom))
    }

    fn extend(self, a: Area, unit: f32) -> Area {
        let (w, h) = self.size(a, unit);
        Area { x: a.x - self.left * unit, y: a.y - self.top * unit, w: w * unit, h: h * unit }
    }
}

/// Everything that a plan depends on, so that it is only made when needed.
#[derive(Debug, PartialEq)]
pub(crate) struct Basis {
    screen: (f32, f32),
    settings: [i32; 11],
    flags: [bool; 4],
    counts: [usize; 5],
    sections: Vec<Section>,
}

impl Basis {
    fn of(s: &Snapshot, c: &Config, v: View, engines: usize) -> Self {
        let [top, bottom, left, right] = [c.margin_top, c.margin_bottom, c.margin_left, c.margin_right];
        Self {
            screen: (v.width, v.height),
            settings: [
                c.displays, c.arrangement, c.size, c.component_size, c.position_x, c.position_y, c.gap, top, bottom, left, right,
            ],
            flags: [c.swap, c.show_status, c.shift_pixels, frameless(c)],
            counts: [engines, s.disks.len(), s.nets.len(), temperatures(s).len(), s.fans.len()],
            sections: sections(None, s),
        }
    }
}

fn plan(s: &Snapshot, cfg: &Config, v: View, engines: usize) -> Plan {
    // Moving the picture must not push it off the screen.
    let px = |v: i32| (v.max(0) as f32).max(if cfg.shift_pixels { SHIFT } else { 0.0 });
    let [top, bottom, left, right] = [cfg.margin_top, cfg.margin_bottom, cfg.margin_left, cfg.margin_right].map(px);
    let free = Area { x: left, y: top, w: (v.width - left - right).max(1.0), h: (v.height - top - bottom).max(1.0) };
    let part = |p: i32| p.clamp(0, 100) as f32 / 100.0;
    let (w, h) = (free.w * part(cfg.size.max(10)), free.h * part(cfg.size.max(10)));
    let all = Area { x: free.x + (free.w - w) * part(cfg.position_x), y: free.y + (free.h - h) * part(cfg.position_y), w, h };

    // From the edge of each display to the first thing drawn there.
    let (engine, system) = if frameless(cfg) {
        // Half of a box's outline lies outside of the box.
        let sides = Trim { left: PAD - 1.5, right: PAD - 1.5, ..Trim::default() };
        let below = if cfg.show_status { 18.0 } else { PAD };
        (Trim { top: 14.0, bottom: PAD, ..sides }, Trim { top: 18.0, bottom: below, ..sides })
    } else {
        Default::default()
    };

    let mut ways = vec![];
    match cfg.displays {
        1 => ways.push((Some((all, engine)), None)),
        2 => ways.push((None, Some((all, system)))),
        _ => {
            for share in [0.5, 0.45, 0.4, 0.35, 0.55] {
                for stacked in [false, true] {
                    if cfg.arrangement == if stacked { 1 } else { 2 } {
                        continue;
                    }
                    let length = if stacked { all.h } else { all.w };
                    let gap = (cfg.gap.max(0) as f32).min(length / 2.0);
                    // `share` is the engine display's, whichever comes first.
                    let first = (length - gap) * if cfg.swap { 1.0 - share } else { share };
                    let (a, b) = if stacked {
                        (Area { h: first, ..all }, Area { y: all.y + first + gap, h: all.h - first - gap, ..all })
                    } else {
                        (Area { w: first, ..all }, Area { x: all.x + first + gap, w: all.w - first - gap, ..all })
                    };
                    // Where they meet, both keep their inner margin.
                    let before = |t: Trim| if stacked { Trim { bottom: 0.0, ..t } } else { Trim { right: 0.0, ..t } };
                    let after = |t: Trim| if stacked { Trim { top: 0.0, ..t } } else { Trim { left: 0.0, ..t } };
                    ways.push(if cfg.swap {
                        (Some((b, after(engine))), Some((a, before(system))))
                    } else {
                        (Some((a, before(engine))), Some((b, after(system))))
                    });
                }
            }
        }
    }

    // Always measured with all sections, so that turning pages or leaving
    // sections out does not change the size of the rest.
    let list = sections(None, s);
    let status = if cfg.show_status { (760.0, STATUS) } else { (COLUMN + 2.0 * PAD, PAD) };
    let limit = |left: Option<(Area, Trim)>, right: Option<(Area, Trim)>| {
        // Below this not even the most important things have room.
        let one = |d: Option<(Area, Trim)>, w: f32, h: f32| d.map_or(f32::MAX, |(a, t)| t.limit(a, w, h));
        one(left, engines_width(engines), 650.0).min(one(right, status.0, TITLE + status.1 + 420.0))
    };
    let (mut unit, mut best) = (0.0, (None, None));
    for (left, right) in ways {
        let fits = |u: f32| {
            left.is_none_or(|(a, t)| t.size(a, u).1 >= 760.0)
                && right.is_none_or(|(a, t)| {
                    let (w, h) = t.size(a, u);
                    place(&list, usize::MAX, w - 2.0 * PAD, h - TITLE - status.1, s).len() == list.len()
                })
        };
        let mut u = limit(left, right).min(all.w.min(all.h) / 1000.0);
        for _ in 0..40 {
            if fits(u) {
                break;
            }
            u *= 0.97;
        }
        // The share is only worth changing for a real gain.
        if u > unit * 1.02 {
            (unit, best) = (u, (left, right));
        }
    }
    // The chosen size may leave sections out, but never overlap anything.
    let size = cfg.component_size.clamp(50, 200) as f32 / 100.0;
    let unit = (unit * size).min(limit(best.0, best.1)).max(0.01);
    let area = |d: Option<(Area, Trim)>| d.map(|(a, t)| t.extend(a, unit));
    Plan { unit, left: area(best.0), right: area(best.1) }
}

// ---- drawing ----------------------------------------------------------------

impl Scene {
    /// Without a snapshot only the empty screens are drawn: claiming that all is
    /// normal before anything was read would be a lie.
    pub fn build(&mut self, s: Option<&Snapshot>, alerts: &[Alert], cfg: &Config, v: View) {
        let gauges = s.map(|s| Gauges::of(s, alerts, cfg)).unwrap_or_default();
        let nothing = Snapshot::default();
        let known = s.unwrap_or(&nothing);
        let basis = Basis::of(known, cfg, v, gauges.columns());
        let plan = match self.plan.take() {
            Some((b, p)) if b == basis => p,
            _ => plan(known, cfg, v, gauges.columns()),
        };
        self.plan = Some((basis, plan));
        self.reset(plan.unit, v.dpr, 0.0, 0.0);
        self.weight = cfg.line_width.clamp(20, 300) as f32 / 100.0;
        let night = s.is_some_and(|s| cfg.is_night(s.clock.0));
        let light = cfg.brightness.clamp(0, 100) * if night { cfg.night_brightness.clamp(0, 100) } else { 100 };
        self.pal = Palette::desktop(cfg).dimmed(light as f32 / 10_000.0);
        if cfg.background_image.is_empty() {
            self.rect(0.0, 0.0, v.width / self.scale, v.height / self.scale, self.pal.bg);
        }
        // A small circle; the plan leaves room for it.
        let (sin, cos) = (v.shift as f32 * PI / 4.0).sin_cos();
        let shift = if cfg.shift_pixels { (SHIFT * cos, SHIFT * sin) } else { (0.0, 0.0) };
        for (area, left) in [(plan.left, true), (plan.right, false)] {
            let Some(a) = area else { continue };
            (self.dx, self.dy) = (a.x + shift.0, a.y + shift.1);
            let (w, h) = (a.w / self.scale, a.h / self.scale);
            if !frameless(cfg) {
                self.panel(w, h, cfg);
            }
            match s {
                Some(s) if left => self.engine_display(w, h, s, alerts, cfg, &gauges),
                Some(s) => self.system_display(w, h, s, alerts, cfg, v.page),
                None => {}
            }
        }
    }

    /// Someone chose a page, perhaps the one that is set already.
    pub fn choose_page(&mut self) {
        self.chosen = Some(-1);
    }

    /// The page that an alert calls up. Choosing a page by hand dismisses the
    /// alerts of that moment; only a new one calls again.
    fn called(&mut self, alerts: &[Alert], cfg: &Config) -> Option<Page> {
        let key = |a: &Alert| (a.system, a.message.clone());
        if self.chosen.replace(cfg.page).is_some_and(|before| before != cfg.page) {
            self.dismissed = alerts.iter().map(key).collect();
        }
        // An alert that went away is new when it returns.
        self.dismissed.retain(|d| alerts.iter().any(|a| key(a) == *d));
        if !cfg.alert_pages {
            return None;
        }
        // Alerts are sorted, so the first one decides. No page tells anything
        // about services.
        alerts.iter().find(|a| a.system != "SVC" && !self.dismissed.contains(&key(a))).map(|a| a.page)
    }

    /// The glass of one display.
    fn panel(&mut self, w: f32, h: f32, cfg: &Config) {
        let opacity = cfg.panel_opacity.clamp(0, 100) as f32 / 100.0;
        // Premultiplied, so the colour fades together with the alpha.
        let c = self.pal.panel.map(|c| (f32::from(c) * opacity).round() as u8);
        self.rect(0.0, 0.0, w, h, c);
        if cfg.panel_border {
            // The line lies inside, whatever its thickness.
            let half = self.thick(2.0) / 2.0;
            self.frame(half, half, w - 2.0 * half, h - 2.0 * half, 2.0, self.pal.dim);
        }
    }

    // ---- engines, resources, messages --------------------------------------

    fn engine_display(&mut self, w: f32, h: f32, s: &Snapshot, alerts: &[Alert], cfg: &Config, gauges: &Gauges) {
        let (pal, engines, columns) = (self.pal, &gauges.engines, gauges.columns());
        let side = (w * 0.24).clamp(SIDE, 260.0);
        let side_x = w - PAD - side;
        let room = side_x - MARGIN - PAD;
        // Names of the rows: between two engines, otherwise on the left.
        let between = columns == 2 && engines.len() == 2;
        let cell = (room - if between { NAMES_MID } else { NAMES }) / columns.max(1) as f32;
        let names = if between { PAD + cell + NAMES_MID / 2.0 } else { PAD + 30.0 };
        let mid = |i: usize| {
            let start = if between { i as f32 * NAMES_MID } else { NAMES };
            PAD + start + cell * (i as f32 + 0.5)
        };

        // The dials take what width and height allow; the rows follow them.
        let r = (cell / 2.0 - 8.0).min((0.56 * h - 204.0) / 2.8).clamp(50.0, 120.0);
        let k = (r / 78.0).clamp(0.8, 1.25);
        let load = 46.0 + r;
        let temp = load + 0.72 * r + 30.0 + 0.85 * r;
        let fan = temp + 0.22 * r + if cfg.show_fans { 46.0 } else { 0.0 };
        let clock = fan + if cfg.show_clocks { 52.0 } else { 0.0 };
        for (i, e) in engines.iter().enumerate() {
            let cx = mid(i);
            self.label(Mid, cx, 28.0, 18.0, pal.white, &format!("{} {}", i + 1, e.name));
            self.load_dial(cx, load, r, k, e);
            self.temperature_dial(cx, temp, 0.85 * r, k, e);
            let known = |text: &str| if text == "--" { pal.white } else { pal.green };
            if cfg.show_fans {
                self.label(Mid, cx, fan, 24.0, if e.fan_fault { pal.amber } else { known(&e.fan) }, &e.fan);
            }
            if cfg.show_clocks {
                let c = if e.slow { pal.amber } else if e.load.is_some() { known(&e.clock) } else { pal.white };
                self.label(Mid, cx, clock, 24.0, c, &e.clock);
            }
        }
        for (i, &fan) in gauges.fans.iter().enumerate() {
            let cx = mid(engines.len() + i / 2);
            if i % 2 == 1 {
                let f = fan_state(fan, s, alerts, &pal);
                let place = |rpm: u32| rpm as f32 / f.scale as f32;
                let ticks: Vec<f32> = (0..=f.scale).step_by(f.tick).map(place).collect();
                let text = f.rpm.map_or("--".into(), |r| r.to_string());
                self.half_dial(cx, temp, 0.85 * r, k, f.rpm.map(place), &ticks, None, f.color, &text);
                self.label(Mid, cx, temp + 0.22 * r + 24.0, 18.0, if f.fault { pal.amber } else { pal.white }, &(f.name + " RPM"));
                continue;
            }
            // Beside the loads it looks like them, but says what it is.
            let f = fan_state(fan, s, alerts, &pal);
            let title = if s.fans_set { f.name } else { f.name + " RPM" };
            self.label(Mid, cx, 28.0, 18.0, if f.fault { pal.amber } else { pal.white }, &title);
            let place = |rpm: u32| rpm as f32 / f.scale as f32;
            let ticks: Vec<f32> = (0..=f.scale).step_by(f.tick).map(place).collect();
            let text = f.rpm.map_or("--".into(), |r| r.to_string());
            self.main_dial(cx, load, r, k, f.rpm.map(place), &ticks, None, f.color, &text);
        }
        for (on, y, name, unit) in [
            (true, load - 10.0, "LOAD", "%"),
            (true, temp - 22.0, "TEMP", "°C"),
            (cfg.show_fans, fan - 10.0, "FAN", if s.fans_set { "SET" } else { "RPM" }),
            (cfg.show_clocks, clock - 10.0, "CLK", "GHZ"),
        ] {
            if on && !engines.is_empty() {
                self.label(Mid, names, y, 18.0, pal.white, name);
                self.label(Mid, names, y + 20.0, 15.0, pal.cyan, unit);
            }
        }
        // As on the real display, thin lines lead from the names to the plain numbers.
        for y in [cfg.show_fans.then_some(fan), cfg.show_clocks.then_some(clock)].into_iter().flatten() {
            if between {
                for side in [-1.0, 1.0] {
                    self.slope(names + side * 28.0, y - 15.0, names + side * 62.0, y - 8.0, 2.0, pal.dim);
                }
            } else {
                for i in 0..engines.len() {
                    let end = mid(i) - 44.0;
                    let start = if i == 0 { names + 28.0 } else { mid(i - 1) + 44.0 };
                    if end - start > 8.0 {
                        self.hline(start, end, y - 8.0, 2.0, pal.dim);
                    }
                }
            }
        }

        let bars = bars(s, alerts, cfg, &pal);
        let first = if cfg.show_profile { 92.0 } else { 12.0 };
        let lowest = if gauges.fans.len() > 1 { (clock + 34.0).max(temp + 76.0) } else { clock + 34.0 };
        let line = lowest.max(first + 98.0 * bars.len() as f32 + 12.0);
        if cfg.show_profile {
            let profile = match s.profile {
                Some(Profile::Saver) => "SAVER",
                Some(Profile::Balanced) => "BALANCED",
                Some(Profile::Performance) => "PERF",
                None => "--",
            };
            self.label(Left, side_x, 44.0, 26.0, pal.cyan, profile);
            let draw = s.battery.filter(|_| s.on_battery()).map_or("--".into(), |b| format!("{:.1}", b.watts));
            self.label(Left, side_x, 72.0, 18.0, pal.green, &draw);
            self.label(Right, w - PAD, 72.0, 16.0, pal.cyan, "W DRAW");
        }
        let pitch = (line - 12.0 - first) / bars.len().max(1) as f32;
        for (i, b) in bars.iter().enumerate() {
            self.bar(side_x, first + pitch * i as f32, side, b);
        }

        let memo_x = side_x - 60.0;
        self.hline(PAD, memo_x - 30.0, line, 3.0, pal.line);
        self.hline(memo_x - 10.0, w - PAD, line, 3.0, pal.line);
        self.vline(memo_x - 20.0, line + 12.0, h - PAD, 3.0, pal.line);
        let y = line + 38.0;
        let rows = ((h - PAD - y) / LINE_STEP) as usize + 1;
        let letters = ((memo_x - 30.0 - PAD) / LETTER) as usize;
        self.messages(y, rows, letters, alerts, cfg, s.notices.do_not_disturb);
        self.memos(memo_x, y, rows, s, cfg);
    }

    fn load_dial(&mut self, cx: f32, cy: f32, r: f32, k: f32, e: &Engine) {
        let pal = self.pal;
        let c = match e.load {
            None => pal.white,
            Some(l) if l >= 95.0 => pal.amber,
            Some(_) => pal.green,
        };
        let text = e.load.map_or("--".into(), |l| format!("{l:.0}"));
        self.main_dial(cx, cy, r, k, e.load.map(|l| l / 100.0), &[0.0, 0.25, 0.5, 0.75, 1.0], Some(0.95), c, &text);
        // Tens of percent, as on the N1 scale.
        for (v, text) in [(0.5, "5"), (1.0, "10")] {
            let (sin, cos) = ((225.0 - 225.0 * v) * PI / 180.0).sin_cos();
            self.label(Mid, cx + 0.67 * r * cos, cy - 0.67 * r * sin + 5.0, 15.0, pal.white, text);
        }
    }

    /// The N1 gauge of an Airbus: the scale ends at the right, above the box
    /// with the number. Places on the scale go from 0 to 1.
    #[allow(clippy::too_many_arguments)]
    fn main_dial(&mut self, cx: f32, cy: f32, r: f32, k: f32, v: Option<f32>, ticks: &[f32], red: Option<f32>, c: Rgba, text: &str) {
        let pal = self.pal;
        let at = |v: f32| 225.0 - 225.0 * v.clamp(0.0, 1.0);
        self.arc(cx, cy, r, at(0.0), at(red.unwrap_or(1.0)), 3.0, pal.line);
        for &t in ticks {
            let c = if red.is_some_and(|red| t > red) { pal.red } else { pal.line };
            self.ray(cx, cy, r * 0.88, r, at(t), 3.0, c);
        }
        if let Some(red) = red {
            self.arc(cx, cy, r, at(red), at(1.0), 4.0, pal.red);
        }
        // At its lowest the needle just passes the corner of the box.
        self.number_box(cx - 0.15 * r, cy + 0.25 * r, 1.15 * r, 0.43 * r, k, c, text);
        if let Some(v) = v {
            self.ray(cx, cy, 0.0, r + 6.0, at(v), 5.0, c);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn number_box(&mut self, x: f32, y: f32, w: f32, h: f32, k: f32, c: Rgba, text: &str) {
        self.frame(x, y, w, h, 2.0, self.pal.dim);
        let size = ((w - 12.0) / (text.len().max(1) as f32 * ADVANCE)).min(25.0 * k).min(h * 0.9);
        self.label(Mid, x + w / 2.0, y + h / 2.0 + 0.36 * size, size, c, text);
    }

    fn temperature_dial(&mut self, cx: f32, cy: f32, r: f32, k: f32, e: &Engine) {
        const SPAN: f32 = 110.0;
        let amber = e.red - 10.0;
        let c = match e.temp {
            None => self.pal.white,
            Some(t) if t >= e.red => self.pal.red,
            Some(t) if t >= amber => self.pal.amber,
            Some(_) => self.pal.green,
        };
        let text = e.temp.map_or("--".into(), |t| format!("{t:.0}"));
        self.half_dial(cx, cy, r, k, e.temp.map(|t| t / SPAN), &[0.0, 0.5, 1.0], Some((amber / SPAN, e.red / SPAN)), c, &text);
    }

    /// The EGT gauge of an Airbus: half a circle with the number across its
    /// base, red where the limit is and an amber mark before it.
    #[allow(clippy::too_many_arguments)]
    fn half_dial(
        &mut self, cx: f32, cy: f32, r: f32, k: f32, v: Option<f32>, ticks: &[f32], limits: Option<(f32, f32)>, c: Rgba, text: &str,
    ) {
        let pal = self.pal;
        let at = |v: f32| 180.0 - 180.0 * v.clamp(0.0, 1.0);
        let red = limits.map_or(1.0, |l| l.1.clamp(0.0, 1.0));
        self.arc(cx, cy, r, 180.0, at(red), 3.0, pal.line);
        for &t in ticks {
            self.ray(cx, cy, r * 0.88, r, at(t), 3.0, if t > red { pal.red } else { pal.line });
        }
        if let Some((amber, _)) = limits {
            if red < 1.0 {
                self.arc(cx, cy, r, at(red), 0.0, 4.0, pal.red);
            }
            if amber < 1.0 {
                self.ray(cx, cy, r - 3.0, r + 6.0, at(amber), 8.0, pal.amber);
            }
        }
        self.number_box(cx - 0.56 * r, cy - 0.21 * r, 1.12 * r, 0.46 * r, k, c, text);
        if let Some(v) = v {
            self.ray(cx, cy, r * 0.62, r + 7.0, at(v), 5.0, c);
        }
    }

    fn bar(&mut self, x: f32, y: f32, w: f32, b: &Bar) {
        let pal = self.pal;
        let name = clip(&b.name, 10);
        let room = w - b.unit.len() as f32 * 16.0 * ADVANCE - 8.0;
        let size = (room / (name.chars().count().max(1) as f32 * ADVANCE)).min(20.0);
        self.label(Left, x, y + 20.0, size, pal.white, &name);
        self.label(Right, x + w, y + 20.0, 16.0, pal.cyan, b.unit);
        self.label(Left, x, y + 48.0, 25.0, b.color, &b.value);
        self.label(Right, x + w, y + 48.0, 18.0, b.color, &format!("{:.0}%", b.percent));
        self.rect(x, y + 58.0, w, 8.0, pal.track);
        self.rect(x, y + 58.0, w * b.percent.clamp(0.0, 100.0) / 100.0, 8.0, b.color);
        // What compressed swap costs, and what it gains.
        if let Some((ram, ratio)) = &b.zram {
            self.label(Left, x, y + 84.0, 14.0, pal.white, "RAM");
            self.label(Left, x + 36.0, y + 84.0, 14.0, pal.green, ram);
            self.label(Right, x + w, y + 84.0, 14.0, pal.green, &format!("{ratio:.1}:1"));
        }
    }

    fn messages(&mut self, y0: f32, rows: usize, letters: usize, alerts: &[Alert], cfg: &Config, do_not_disturb: bool) {
        let y = |row: usize| y0 + LINE_STEP * row as f32;
        if alerts.is_empty() {
            self.label(Left, PAD, y(0), 20.0, self.pal.green, "ALL UNITS NORMAL");
            return;
        }
        let quiet = cfg.quiet && do_not_disturb;
        let shown: Vec<&Alert> = alerts.iter().filter(|a| !quiet || a.level == Level::Warning).collect();
        // Held cautions are still counted: silence must not read as "normal".
        let held = alerts.len() - shown.len();
        let rows = rows - usize::from(held > 0);
        let actions = |a: &Alert| if cfg.show_actions { a.actions.len() } else { 0 };
        let total: usize = shown.iter().map(|a| 1 + actions(a)).sum();
        let mut row = 0;
        for (i, a) in shown.iter().enumerate() {
            // Never split an alert from its actions; keep a row for the count.
            let left = rows - row - usize::from(total > rows);
            if actions(a) >= left {
                self.label(Left, PAD, y(row), 20.0, self.pal.white, &format!("{} MORE", shown.len() - i));
                row += 1;
                break;
            }
            let c = self.pal.status(Some(a.level));
            if !a.continues(i.checked_sub(1).map(|before| shown[before])) {
                self.underlined(PAD, y(row), 20.0, c, a.system);
            }
            let used = a.system.len() + 1;
            self.label(Left, PAD + used as f32 * LETTER, y(row), 20.0, c, &clip(&a.message, letters - used));
            row += 1;
            for act in a.actions.iter().take(actions(a)) {
                // Longer leaders would be hard to follow.
                let dots = (letters - 3).min(40).saturating_sub(act.label.len() + act.value.len()).max(2);
                let line = format!("-{}{:.<dots$}{}", act.label, "", act.value);
                self.label(Left, PAD + 14.0, y(row), 20.0, self.pal.cyan, &line);
                row += 1;
            }
        }
        if held > 0 {
            let s = if held == 1 { "" } else { "S" };
            self.label(Left, PAD, y(row), 20.0, self.pal.white, &format!("{held} CAUTION{s} HELD"));
        }
    }

    fn memos(&mut self, x: f32, y: f32, rows: usize, s: &Snapshot, cfg: &Config) {
        let Palette { green, cyan, amber, white, .. } = self.pal;
        let memo = |on: bool, name: &str, c: Rgba| on.then(|| (name.to_owned(), c));
        let count = |on: bool, name: &str, n: u16| (on && n > 0).then(|| (format!("{name} {}", n.min(999)), cyan));
        let (n, up) = (s.notices, |wireless: bool| s.nets.iter().any(|n| n.up && n.wireless == wireless));
        let charging = s.battery.is_some_and(|b| b.charge == Charge::Charging);
        // Only news where the card may also be off.
        let switchable = s.gpus.iter().any(|g| !g.discrete);
        let list: Vec<_> = [
            count(cfg.memo_messages, "MSG", n.messages),
            count(cfg.memo_mail, "MAIL", n.mail),
            count(cfg.memo_other, "NOTICE", n.other),
            memo(s.throttling, "THROTTLING", amber),
            memo(cfg.memo_network && !s.nets.is_empty() && !up(true) && !up(false), "NO NETWORK", amber),
            memo(cfg.memo_quiet && n.do_not_disturb, "DND", green),
            // Charging says that there is external power, too.
            memo(cfg.memo_power && s.ac_online == Some(true) && !charging, "EXT PWR", green),
            memo(cfg.memo_power && s.ac_online != Some(true) && s.on_battery(), "ON BATTERY", green),
            memo(cfg.memo_power && charging, "CHARGING", green),
            memo(cfg.memo_gpu && switchable && s.gpus.iter().any(|g| g.discrete && g.on), "DGPU ON", green),
            memo(cfg.memo_vpn && s.vpn, "VPN", green),
            memo(cfg.memo_network && up(true), "WIFI", green),
            memo(cfg.memo_network && up(false), "ETHERNET", green),
            memo(cfg.memo_bluetooth && s.bluetooth, "BLUETOOTH", green),
        ]
        .into_iter()
        .flatten()
        .collect();
        let room = rows - usize::from(list.len() > rows);
        let more = (list.len() > room).then(|| (format!("+{}", list.len() - room), white));
        for (i, (text, c)) in list.iter().take(room).chain(&more).enumerate() {
            self.label(Left, x, y + LINE_STEP * i as f32, 20.0, *c, text);
        }
    }

    // ---- system pages, status line -----------------------------------------

    fn system_display(&mut self, w: f32, h: f32, s: &Snapshot, alerts: &[Alert], cfg: &Config, turn: u32) {
        /// The overview, then the pages in the order of the setting.
        const PAGES: [Option<Page>; 5] = [None, Some(Page::System), Some(Page::Elec), Some(Page::Engine), Some(Page::Storage)];
        let body = Area { x: PAD, y: TITLE, w: w - 2.0 * PAD, h: h - TITLE - if cfg.show_status { STATUS } else { PAD } };
        let turn = if cfg.cycle_pages > 0 { turn as usize } else { 0 };
        let mut page = PAGES[(cfg.page.clamp(0, 4) as usize + turn) % PAGES.len()];
        let everything = sections(None, s);
        let mut placed = if page.is_none() { place(&everything, usize::MAX, body.w, body.h, s) } else { vec![] };
        // An overview that shows everything already shows what an alert is about.
        let called = self.called(alerts, cfg);
        if placed.len() < everything.len() && called.is_some() {
            page = called;
        }
        let (title, columns) = match page {
            None => ("SYSTEM", usize::MAX),
            Some(Page::System) => ("SYSTEM", usize::MAX),
            Some(Page::Elec) => ("ELEC", 1),
            Some(Page::Engine) => ("CPU", 1),
            Some(Page::Storage) => ("STORAGE", 1),
        };
        self.underlined(PAD, 38.0, 26.0, self.pal.white, title);

        // A single page has fewer things to show, so they may be larger.
        let mut zoom = 1.0;
        if page.is_some() {
            let list = sections(page, s);
            for z in [1.25, 1.15, 1.0] {
                zoom = z;
                placed = place(&list, columns, body.w / z, body.h / z, s);
                if placed.len() == list.len() {
                    break;
                }
            }
            in_rows(&mut placed);
            // One section has the display to itself.
            if let [(_, only)] = &mut placed[..] {
                only.h = body.h / zoom;
            }
        }
        let alone = placed.len() == 1;
        let before = (self.scale, self.px, self.dx, self.dy);
        self.dx += body.x * self.scale;
        self.dy += body.y * self.scale;
        (self.scale, self.px) = (self.scale * zoom, self.px / zoom);
        let mut lines: Vec<f32> = vec![];
        for (part, a) in placed {
            if a.x > 0.0 && !lines.contains(&a.x) {
                lines.push(a.x);
                self.vline(a.x - BETWEEN / 2.0, 0.0, body.h / zoom, 2.0, self.pal.dim);
            }
            self.section(part, a, alone, s, alerts, cfg);
        }
        (self.scale, self.px, self.dx, self.dy) = before;

        if cfg.show_status {
            let line = self.pal.line;
            self.hline(PAD, w - PAD, h - 92.0, 3.0, line);
            // The dividers stand where those of three columns above would, so they line up.
            let third = (body.w - 2.0 * BETWEEN) / 3.0;
            let divider = |i: usize| PAD + i as f32 * (third + BETWEEN) - BETWEEN / 2.0;
            for (i, what) in [cfg.status1, cfg.status2, cfg.status3].into_iter().enumerate() {
                if i > 0 {
                    self.vline(divider(i), h - 80.0, h - 18.0, 3.0, line);
                }
                let x0 = if i > 0 { divider(i) + 14.0 } else { PAD };
                let x1 = if i < 2 { divider(i + 1) - 14.0 } else { w - PAD };
                self.status_slot(what, x0, x1, h - 40.0, s, cfg);
            }
        }
    }

    fn status_slot(&mut self, what: i32, x0: f32, x1: f32, y: f32, s: &Snapshot, cfg: &Config) {
        const DAYS: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
        const MONTHS: [&str; 12] = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"];
        let (white, green) = (self.pal.white, self.pal.green);
        let mid = (x0 + x1) / 2.0;
        match what {
            1..=3 | 8 => {
                let (name, t) = match what {
                    1 => ("NVME", s.nvme_temp),
                    2 => ("CPU", s.cpu_temp),
                    3 => ("PCH", s.pch_temp),
                    _ => ("GPU", s.gpus.iter().find_map(|g| g.temp)),
                };
                self.label(Left, x0, y, 20.0, white, name);
                self.reading(x1, y, 25.0, t, "°C");
            }
            4 => {
                let (h, m) = s.clock;
                let seconds = s.seconds.filter(|_| cfg.clock_seconds);
                if cfg.clock_12h {
                    let seconds = seconds.map_or(String::new(), |s| format!(":{s:02}"));
                    let text = format!("{}:{m:02}{seconds} {}", (h + 11) % 12 + 1, if h < 12 { "AM" } else { "PM" });
                    self.label(Mid, mid, y, if seconds.is_empty() { 27.0 } else { 23.0 }, green, &text);
                } else {
                    let mid = mid - if seconds.is_some() { 17.0 } else { 0.0 };
                    self.label(Right, mid - 16.0, y, 27.0, green, &format!("{h:02}"));
                    self.label(Mid, mid, y, 18.0, self.pal.cyan, "H");
                    self.label(Left, mid + 16.0, y, 23.0, green, &format!("{m:02}"));
                    if let Some(s) = seconds {
                        self.label(Left, mid + 54.0, y, 18.0, green, &format!("{s:02}"));
                    }
                }
            }
            5 => {
                let (w, d, m) = s.date;
                let text = format!("{} {d:02} {}", DAYS[usize::from(w) % 7], MONTHS[usize::from(m) % 12]);
                self.label(Mid, mid, y, 25.0, green, &text);
            }
            6 => {
                let (d, h, m) = (s.uptime_min / 1440, s.uptime_min / 60 % 24, s.uptime_min % 60);
                let up = if d > 0 { format!("{d}D {h:02}H{m:02}") } else { format!("{h:02}H{m:02}") };
                self.label(Left, x0, y, 20.0, white, "UP");
                self.label(Right, x1, y, 25.0, green, &up);
            }
            7 => {
                self.label(Left, x0, y, 20.0, white, "BAT");
                self.reading(x1, y, 25.0, s.battery.map(|b| b.percent.into()), "%");
            }
            _ => {}
        }
    }

    /// A number and its unit, ending at `x`.
    fn reading(&mut self, x: f32, y: f32, size: f32, v: Option<f32>, unit: &str) {
        let c = if v.is_some() { self.pal.green } else { self.pal.white };
        self.label(Right, x - 30.0, y, size, c, &v.map_or("--".into(), |v| format!("{v:.0}")));
        self.label(Left, x - 22.0, y, 16.0, self.pal.cyan, unit);
    }

    /// A name at the left and its value at the right end.
    fn row(&mut self, a: Area, y: f32, name: &str, value: &str, c: Rgba) {
        self.label(Left, a.x, y, 20.0, self.pal.white, name);
        self.label(Right, a.x + a.w, y, 22.0, c, value);
    }

    /// Alone on a page, a section needs no heading: the title says it.
    fn section(&mut self, part: Section, a: Area, alone: bool, s: &Snapshot, alerts: &[Alert], cfg: &Config) {
        let pal = self.pal;
        let name = match part {
            Disks => "DISKS",
            Pressure => "PRESSURE, 60 S STALL",
            Network => "NETWORK",
            Temperature => "TEMPERATURE",
            Cores if a.w > 460.0 => "CORES, LOAD % AND TEMPERATURE °C",
            Cores => "CORES, % AND °C",
            Cooling if s.fans.is_empty() => "COOLING",
            Cooling => "COOLING, RPM",
            Power => "POWER",
        };
        if !(alone && matches!(part, Disks | Power)) {
            self.label(Left, a.x, a.y + 14.0, 17.0, pal.grey, name);
        }
        let body = Area { y: a.y + HEAD, h: a.h - HEAD, ..a };
        match part {
            Disks => self.disks(body, alone, s, alerts, cfg),
            Pressure => self.pressure(body, s, cfg),
            Network => self.network(body, s, cfg),
            Temperature => {
                let list = temperatures(s);
                let step = body.h / list.len() as f32;
                for (i, (name, t)) in list.iter().enumerate() {
                    let y = body.y + step * (i as f32 + 0.5) + 7.0;
                    self.label(Left, a.x, y, 20.0, pal.white, name);
                    self.reading(a.x + a.w, y, 22.0, *t, "°C");
                }
            }
            Cores => self.cores(body, s, cfg),
            Cooling => self.cooling(body, s, alerts),
            Power => self.power(body, s, alerts),
        }
    }

    fn disks(&mut self, a: Area, alone: bool, s: &Snapshot, alerts: &[Alert], cfg: &Config) {
        let pal = self.pal;
        let (mut across, mut rows) = tanks(s, a.w);
        let size = |across: usize, rows: usize, most: f32| {
            ((a.w - 20.0 * (across - 1) as f32) / across as f32, (a.h / rows as f32).min(most))
        };
        let most = if alone { 400.0 } else { 300.0 };
        if alone {
            // With the display to themselves they fill it as well as they can.
            let n = s.disks.len().clamp(1, MOST_DISKS);
            let filled = |across: usize| size(across, n.div_ceil(across), most).1 * n.div_ceil(across) as f32;
            across = (1..=across).rev().max_by(|&x, &y| filled(x).total_cmp(&filled(y))).unwrap_or(across);
            rows = n.div_ceil(across);
        }
        let (w, step) = size(across, rows, most);
        // Below each tank its name, its size, and a little space.
        let tank = step - 64.0;
        for (i, d) in s.disks.iter().take(MOST_DISKS).enumerate() {
            let (x, y) = (a.x + (w + 20.0) * (i % across) as f32, a.y + step * (i / across) as f32);
            let c = pal.status(disk_level(d, alerts));
            let level = (tank - 3.0) * d.percent.clamp(0.0, 100.0) / 100.0;
            self.rect(x, y + tank - level, w, level, shade(c, 0.34));
            self.hline(x, x + w, y + tank - level, 3.0, c);
            self.frame(x, y, w, tank, 3.0, pal.line);
            let (used, (total, unit)) = (format!("{:.0}", disk_size(d.used_gib, cfg).0), disk_size(d.total_gib, cfg));
            self.label(Left, x, y + tank + 24.0, 20.0, pal.white, &clip(&d.name, ((w - 60.0) / LETTER) as usize));
            self.label(Right, x + w, y + tank + 24.0, 20.0, c, &format!("{:.0}%", d.percent));
            self.label(Left, x, y + tank + 48.0, 20.0, c, &used);
            let of = x + used.len() as f32 * LETTER + 10.0;
            self.label(Left, of, y + tank + 48.0, 17.0, pal.cyan, &format!("OF {total:.0} {unit}"));
        }
        if s.disks.len() > MOST_DISKS {
            self.label(Right, a.x + a.w, a.y - HEAD + 14.0, 17.0, pal.white, &format!("{} MORE", s.disks.len() - MOST_DISKS));
        }
    }

    fn pressure(&mut self, a: Area, s: &Snapshot, cfg: &Config) {
        let pal = self.pal;
        let cell = a.w / 3.0;
        let r = (cell / 2.0 - 10.0).min(a.h - 70.0).min(96.0);
        let cy = a.y + (a.h - r - 70.0) / 2.0 + r + 8.0;
        for (i, name) in ["CPU", "IO", "MEM"].into_iter().enumerate() {
            let cx = a.x + cell * (i as f32 + 0.5);
            self.arc(cx, cy, r, 180.0, 0.0, 3.0, pal.line);
            // Little memory pressure is already bad, and has its own alert.
            let high = if i == 2 { (cfg.stall_high as f32).clamp(1.0, 99.0) } else { 60.0 };
            self.arc(cx, cy, r, 180.0 - 1.8 * high, 0.0, 6.0, pal.amber);
            let v = s.pressure.map(|p| p[i]);
            let c = match v {
                None => pal.white,
                Some(v) if v >= high => pal.amber,
                Some(_) => pal.green,
            };
            if let Some(v) = v {
                self.ray(cx, cy, r * 0.5, r + 7.0, 180.0 - 1.8 * v.clamp(0.0, 100.0), 5.0, c);
            }
            let text = v.map_or("--".into(), |v| if v < 10.0 { format!("{v:.1}") } else { format!("{v:.0}") });
            self.label(Mid, cx, cy + 32.0, 23.0, c, &text);
            self.label(Mid, cx, cy + 56.0, 18.0, pal.white, name);
        }
    }

    fn network(&mut self, a: Area, s: &Snapshot, cfg: &Config) {
        let pal = self.pal;
        let n = s.nets.len().min(4);
        let step = (a.h / (n + 1) as f32).min(LINE_STEP * 1.6);
        let y = |i: usize| a.y + step * (i as f32 + 0.5) + 7.0;
        for (i, net) in s.nets.iter().take(n).enumerate() {
            self.label(Left, a.x, y(i), 20.0, pal.white, &clip(&net.name, 16));
            let (text, c) = if net.up { ("UP", pal.green) } else { ("OFF", pal.white) };
            self.label(Right, a.x + a.w, y(i), 20.0, c, text);
        }
        for (x, name, rate) in [(a.x, "RX", s.rx_bps), (a.x + a.w - 162.0, "TX", s.tx_bps)] {
            let (text, unit) = speed(rate, cfg);
            self.label(Left, x, y(n), 18.0, pal.white, name);
            self.label(Right, x + 112.0, y(n), 20.0, pal.green, &text);
            self.label(Left, x + 120.0, y(n), 16.0, pal.cyan, &format!("{unit}/S"));
        }
    }

    /// The two threads of a core side by side, and below them the temperature
    /// that they share, like the pairs of wheels on an Airbus.
    fn cores(&mut self, a: Area, s: &Snapshot, cfg: &Config) {
        let pal = self.pal;
        let red = cpu_limit(s) - cfg.cpu_margin as f32;
        let n = s.cores.len().max(1);
        // A second row once numbers would no longer fit into one.
        let rows = if a.w / (n as f32) < 62.0 && n > 6 && a.h >= 2.0 * CORE_HEIGHT { 2 } else { 1 };
        let across = n.div_ceil(rows).min(MOST_CORES);
        let shown = n.min(across * rows);
        let (pitch, h) = (a.w / across as f32, a.h / rows as f32);
        for (i, core) in s.cores.iter().take(shown).enumerate() {
            let cell = Area { x: a.x + pitch * (i % across) as f32, y: a.y + h * (i / across) as f32, w: pitch, h };
            self.core(cell, core, red);
        }
        let limit = format!("LIMIT {red:.0}");
        let y = a.y - HEAD + 14.0;
        if s.cores.iter().any(|c| c.temp.is_some()) {
            self.label(Right, a.x + a.w, y, 17.0, pal.red, &limit);
        }
        if n > shown {
            let x = a.x + a.w - (limit.len() + 1) as f32 * 17.0 * ADVANCE;
            self.label(Right, x, y, 17.0, pal.white, &format!("+{}", n - shown));
        }
    }

    fn core(&mut self, a: Area, core: &Core, red: f32) {
        let pal = self.pal;
        let cx = a.x + a.w / 2.0;
        let threads: Vec<Thread> = core.threads.into_iter().flatten().collect();
        let half = a.w * 0.5;
        // Room for a gauge, or else only for the number.
        let gauge = a.w >= 110.0 && a.h >= 300.0;
        let r = (a.w * 0.36).min(60.0);
        let below = match core.temp {
            None => 0.0,
            Some(_) if gauge => 24.0 + 1.26 * r,
            Some(_) => 42.0,
        };
        let numbers = half >= 26.0;
        let (top, bottom) = (a.y + if numbers { 20.0 } else { 0.0 }, a.y + a.h - 24.0 - below - if numbers { 24.0 } else { 4.0 });
        let w = (half * 0.5).min(44.0);
        let apart = if threads.len() > 1 { (half * 0.42).min(48.0).max(w / 2.0 + 1.0) } else { 0.0 };
        // Three digits have to fit the space of one thread.
        let size = ((2.0 * apart.max(13.0) - 4.0) / (3.0 * ADVANCE)).min(20.0);
        let joint = bottom + if numbers { 32.0 } else { 8.0 };
        for (i, t) in threads.iter().enumerate() {
            let x = cx + if i == 0 { -apart } else { apart };
            let level = (bottom - top) * t.load.clamp(0.0, 100.0) / 100.0;
            self.rect(x - w / 2.0, bottom - level, w, level, pal.green);
            self.frame(x - w / 2.0, top, w, bottom - top, 2.0, pal.dim);
            if numbers {
                self.label(Mid, x, a.y + 12.0, size.min(15.0), pal.white, &t.id.to_string());
                self.label(Mid, x, bottom + 22.0, size, pal.green, &format!("{:.0}", t.load));
            }
            if core.temp.is_some() {
                self.vline(x, joint - 5.0, joint, 2.0, pal.line);
            }
        }
        if let Some(t) = core.temp {
            self.hline(cx - apart - 1.0, cx + apart + 1.0, joint, 2.0, pal.line);
            if gauge {
                let e = Engine { temp: Some(t), red, ..Engine::default() };
                self.temperature_dial(cx, joint + 12.0 + r, r, 1.0, &e);
            } else {
                let c = if t >= red { pal.red } else if t >= red - 10.0 { pal.amber } else { pal.green };
                let w = (a.w - 4.0).min(62.0);
                self.vline(cx, joint, joint + 6.0, 2.0, pal.line);
                self.number_box(cx - w / 2.0, joint + 6.0, w, 26.0, 0.8, c, &format!("{t:.0}"));
            }
        }
        let name = if a.w >= 80.0 { format!("CORE {}", core.id) } else { core.id.to_string() };
        self.label(Mid, cx, a.y + a.h - 4.0, 17.0_f32.min((a.w - 4.0) / (3.0 * ADVANCE)), pal.white, &name);
    }

    fn cooling(&mut self, a: Area, s: &Snapshot, alerts: &[Alert]) {
        let pal = self.pal;
        let (across, rows) = fan_dials(s, a.w);
        let line = LINE_STEP + (a.h * 0.12 - 24.0).clamp(0.0, 16.0);
        let (cell, step) = (a.w / across as f32, (a.h - FAN_GAP - 2.0 * line) / rows.max(1) as f32);
        for i in 0..s.fans.len().min(MOST_FANS) {
            let r = (cell / 2.0 - 18.0).min(step - 70.0).min(96.0);
            let cx = a.x + cell * ((i % across) as f32 + 0.5);
            let cy = a.y + step * (i / across) as f32 + (step - r - 70.0) / 2.0 + r + 8.0;
            self.fan_dial(cx, cy, r, i, s, alerts);
        }
        let y = a.y + a.h - 2.0 * line;
        let c = if s.throttling { pal.amber } else { pal.green };
        let ghz = |mhz: Option<u32>| mhz.map_or("--".into(), |m| format!("{:.1}", m as f32 / 1000.0));
        self.row(a, y + line * 0.5 + 8.0, "CLOCK", &format!("{} / {} GHZ", ghz(s.cpu_mhz), ghz(s.cpu_max_mhz)), c);
        self.row(a, y + line * 1.5 + 8.0, "THROTTLING", if s.throttling { "ACTIVE" } else { "NONE" }, c);
    }

    /// Its number and name reach 57 below the middle.
    fn fan_dial(&mut self, cx: f32, cy: f32, r: f32, i: usize, s: &Snapshot, alerts: &[Alert]) {
        let pal = self.pal;
        let FanState { name, rpm, scale, tick, fault, color: c } = fan_state(i, s, alerts, &pal);
        let at = |rpm: u32| 180.0 - 180.0 * rpm as f32 / scale as f32;
        self.arc(cx, cy, r, 180.0, 0.0, 3.0, pal.line);
        for t in (0..=scale).step_by(tick) {
            self.ray(cx, cy, r * 0.86, r, at(t), 2.0, pal.line);
        }
        if let Some(rpm) = rpm {
            self.ray(cx, cy, r * 0.4, r + 7.0, at(rpm), 5.0, c);
        }
        // The ends of the scale: most fans do not tell their highest speed.
        self.label(Mid, cx - r, cy + 15.0, 13.0, pal.grey, "0");
        self.label(Mid, cx + r, cy + 15.0, 13.0, pal.grey, &scale.to_string());
        self.label(Mid, cx, cy + 34.0, 23.0, c, &rpm.map_or("--".into(), |r| r.to_string()));
        self.label(Mid, cx, cy + 57.0, 18.0, if fault { pal.amber } else { pal.white }, &name);
    }

    fn power(&mut self, a: Area, s: &Snapshot, alerts: &[Alert]) {
        let pal = self.pal;
        let c = match alerts.iter().find(|a| a.system == "ELEC").map(|a| a.level) {
            Some(Level::Warning) => pal.red,
            Some(Level::Caution) => pal.amber,
            None => pal.green,
        };
        let rows = if s.battery.is_some() { 3.0 } else { 0.0 };
        let wide = a.w > 560.0;
        // Sources 122, feeds at least 30 and 22, bus 34, loads 58.
        let extra = (a.h - 266.0 - rows * 36.0).max(0.0);
        let (source, feed) = (122.0 + extra * 0.2, 30.0 + extra * 0.2);
        let bus = a.y + source + feed;
        let loads_y = bus + 34.0 + 22.0 + extra * 0.15;
        let load_h = 58.0 + extra * 0.1;
        let w = if wide { a.w * 0.39 } else { (a.w - 20.0) / 2.0 };
        // Puts text of a box into its middle.
        let (in_source, in_load) = (extra * 0.1, extra * 0.05);
        let (x1, x2) = (a.x + w / 2.0, a.x + a.w - w / 2.0);
        if let Some(b) = s.battery {
            let normal = c == pal.green;
            self.frame(a.x, a.y, w, source, 3.0, if normal { pal.line } else { c });
            self.label(Mid, x1, a.y + in_source + 26.0, 20.0, if normal { pal.white } else { c }, "BAT 1");
            let amps = if b.volts > 0.0 { b.watts / b.volts } else { 0.0 };
            for (y, v, unit, c) in [
                (55.0, format!("{}", b.percent), "%", c),
                (82.0, format!("{:.1}", b.volts), "V", pal.green),
                (109.0, format!("{amps:.1}"), "A", pal.green),
            ] {
                self.label(Right, x1 + 14.0, a.y + in_source + y, 22.0, c, &v);
                self.label(Left, x1 + 26.0, a.y + in_source + y, 16.0, pal.cyan, unit);
            }
            if b.charge != Charge::Idle {
                self.flow(x1, a.y + source, bus, b.charge == Charge::Charging);
            }
        }
        let ext = s.ac_online == Some(true);
        self.frame(a.x + a.w - w, a.y, w, source, 3.0, pal.line);
        self.label(Mid, x2, a.y + in_source + 26.0, 20.0, pal.white, "EXT PWR");
        // A computer without a battery that runs has external power.
        let on = ext || s.battery.is_none();
        self.label(Mid, x2, a.y + in_source + 76.0, 25.0, if on { pal.green } else { pal.white }, if on { "ON" } else { "OFF" });
        if on {
            self.flow(x2, a.y + source, bus, false);
        } else {
            self.vline(x2, a.y + source, a.y + source + 14.0, 3.0, pal.line);
            self.hline(x2 - 12.0, x2 + 12.0, a.y + source + 14.0, 3.0, pal.line);
        }

        self.rect(a.x, bus, a.w, 34.0, shade(pal.track, 0.72));
        self.label(Mid, a.x + a.w / 2.0, bus + 25.0, 20.0, pal.green, "MAIN BUS");
        let system = s.battery.filter(|_| s.on_battery()).map_or("ON".into(), |b| format!("{:.1} W", b.watts));
        let mut loads = vec![("SYSTEM".to_owned(), system)];
        loads.extend(s.gpus.iter().enumerate().take(2).map(|(i, g)| (s.gpu_name(i), if g.on { "ON" } else { "STBY" }.to_owned())));
        loads.push(("DISPLAY".into(), s.backlight.map_or("ON".into(), |b| format!("{b} %"))));
        let between = if wide { 24.0 } else { 10.0 };
        let w = (a.w - between * (loads.len() - 1) as f32) / loads.len() as f32;
        let fit = |text: &str, most: f32| ((w - 10.0) / (text.len().max(1) as f32 * ADVANCE)).min(most);
        // One size for all names looks calmer than the largest for each.
        let name_size = loads.iter().map(|l| fit(&l.0, 18.0)).fold(18.0, f32::min);
        for (i, (name, value)) in loads.iter().enumerate() {
            let x = a.x + (w + between) * i as f32;
            let mid = x + w / 2.0;
            self.vline(mid, bus + 34.0, loads_y, 4.0, pal.green);
            self.frame(x, loads_y, w, load_h, 3.0, pal.line);
            self.label(Mid, mid, loads_y + in_load + 23.0, name_size, pal.white, name);
            self.label(Mid, mid, loads_y + in_load + 48.0, fit(value, 20.0), pal.green, value);
        }

        if let Some(b) = s.battery {
            let time = (b.charge == Charge::Discharging && b.watts > 0.5).then(|| (b.energy_wh / b.watts * 60.0) as u32);
            let step = 36.0 + extra * 0.35 / 3.0;
            let y = |i: f32| loads_y + load_h + step * (i + 0.5) + 13.0;
            self.row(a, y(0.0), "TIME REMAINING", &time.map_or("--".into(), |m| format!("{} H {:02}", m / 60, m % 60)), c);
            self.row(a, y(1.0), "FULL CHARGE", &format!("{:.1} WH", b.full_wh), pal.green);
            let health = if b.design_wh > 0.0 { format!("{:.0} %", b.full_wh / b.design_wh * 100.0) } else { "--".into() };
            self.row(a, y(2.0), "CAPACITY VS NEW", &health, pal.green);
        }
    }

    /// A vertical feed line with an arrowhead.
    fn flow(&mut self, x: f32, y0: f32, y1: f32, up: bool) {
        self.vline(x, y0, y1, 4.0, self.pal.green);
        let (tip, base) = if up { (y0, y0 + 18.0) } else { (y1, y1 - 18.0) };
        self.triangle([(x - 10.0, base), (x + 10.0, base), (x, tip)], self.pal.green);
    }
}

struct FanState {
    name: String,
    rpm: Option<u32>,
    scale: u32,
    /// Revolutions between two ticks.
    tick: usize,
    fault: bool,
    color: Rgba,
}

fn fan_state(i: usize, s: &Snapshot, alerts: &[Alert], pal: &Palette) -> FanState {
    let name = if s.fans_set { "FANS SET".into() } else { format!("FAN {}", i + 1) };
    let fault = alerts.iter().any(|a| a.system == "COOLING" && a.message.starts_with(&name));
    let rpm = s.fans.get(i).copied().flatten();
    let scale = s.fan_scales.get(i).copied().unwrap_or(6000).max(rpm.unwrap_or(0)).max(1);
    let color = if fault { pal.amber } else if rpm.is_some() { pal.green } else { pal.white };
    FanState { name, rpm, scale, tick: if scale > 12_000 { 5000 } else { 1000 }, fault, color }
}

fn cpu_limit(s: &Snapshot) -> f32 {
    if s.cpu_temp_limit > 0.0 { s.cpu_temp_limit } else { 100.0 }
}

fn engine(what: i32, s: &Snapshot, alerts: &[Alert], cfg: &Config) -> Option<Engine> {
    let clk = |m: Option<u32>| m.map_or("--".into(), |m| format!("{:.1}", m as f32 / 1000.0));
    let rpm = |f: Option<u32>| f.map_or("--".into(), |f| f.to_string());
    let fault = |i: usize| alerts.iter().any(|a| a.system == "COOLING" && a.message.starts_with(&format!("FAN {}", i + 1)));
    match what {
        1 => Some(Engine {
            name: "CPU".into(),
            load: Some(s.cpu_load),
            temp: s.cpu_temp,
            red: cpu_limit(s) - cfg.cpu_margin as f32,
            fan: rpm(s.fans.first().copied().flatten()),
            fan_fault: fault(0),
            clock: clk(s.cpu_mhz),
            slow: s.throttling,
        }),
        2..=4 => {
            let i = what as usize - 2;
            let blank = Engine { name: "GPU".into(), red: cfg.gpu_hot as f32, fan: "--".into(), clock: "NONE".into(), ..Engine::default() };
            let Some(g) = s.gpus.get(i) else { return (i == 0).then_some(blank) };
            Some(Engine {
                name: s.gpu_title(i),
                load: g.load,
                temp: g.temp,
                fan: rpm(s.gpu_fan(i)),
                fan_fault: g.fan.is_none() && s.gpu_fan(i).is_some() && fault(1),
                clock: if !g.on {
                    "STBY".into()
                } else if g.load.is_none() && g.temp.is_none() && g.mhz.is_none() {
                    "ON".into()
                } else {
                    clk(g.mhz)
                },
                ..blank
            })
        }
        _ => None,
    }
}

fn bars(s: &Snapshot, alerts: &[Alert], cfg: &Config, pal: &Palette) -> Vec<Bar> {
    // The memory behind zram only names its unit where that is another one.
    let cost = |unit: &str| {
        let z = s.zram.filter(|z| z.ratio > 0.0)?;
        let (text, own) = amount(z.ram_kib, 2, cfg);
        Some((if own == unit { text } else { format!("{text} {own}") }, z.ratio))
    };
    let of = |system: &str| pal.status(alerts.iter().filter(|a| a.system == system).map(|a| a.level).max());
    let bar = |name: &str, unit, value, percent, color| Some(Bar { name: name.into(), unit, value, percent, color, zram: None });
    let one = |what: i32| match what {
        1 => {
            let (used, unit) = amount(s.mem_used_kib, 1, cfg);
            bar("MEM", unit, used, s.mem_percent(), of("MEM"))
        }
        2 => {
            let name = if s.swap_is_zram() { "ZRAM" } else { "SWAP" };
            let (used, unit) = amount(s.swap_used_kib, 1, cfg);
            Some(Bar { zram: cost(unit), ..bar(name, unit, used, s.swap_percent(), pal.green)? })
        }
        3 => s.battery.and_then(|b| bar("BAT", "WH", format!("{:.1}", b.energy_wh), b.percent.into(), of("ELEC"))),
        4 | 5 => s.disks.get(what as usize - 4).and_then(|d| {
            let (used, unit) = disk_size(d.used_gib, cfg);
            bar(&d.name, unit, format!("{used:.0}"), d.percent, pal.status(disk_level(d, alerts)))
        }),
        6 => bar("CPU", "LOAD", String::new(), s.cpu_load, of("CPU")),
        7 | 8 => {
            let i = what as usize - 7;
            let g = s.gpus.get(i)?;
            bar(&s.gpu_title(i), if g.on { "LOAD" } else { "STBY" }, String::new(), g.load.unwrap_or(0.0), of("GPU"))
        }
        9 => s.zram.and_then(|z| {
            let percent = z.used_kib as f32 * 100.0 / z.total_kib.max(1) as f32;
            let (used, unit) = amount(z.used_kib, 1, cfg);
            Some(Bar { zram: cost(unit), ..bar("ZRAM", unit, used, percent, pal.green)? })
        }),
        _ => None,
    };
    [cfg.resource1, cfg.resource2, cfg.resource3].into_iter().filter_map(one).collect()
}

/// The worst alert about this disk.
fn disk_level(d: &Disk, alerts: &[Alert]) -> Option<Level> {
    let about = |a: &&Alert| a.system == "STOR" && a.message.strip_prefix(d.name.as_str()).is_some_and(|r| r.starts_with(' '));
    alerts.iter().filter(about).map(|a| a.level).max()
}

/// An amount of memory and its unit. Little would read as 0.0 in the large
/// unit, as if there were nothing, so it is told in the next smaller one.
fn amount(kib: u64, digits: usize, cfg: &Config) -> (String, &'static str) {
    let (step, [_, mega, giga]) = cfg.sizes();
    let small = kib as f32 * 1024.0 / (step * step);
    if kib > 0 && small.round() < 1000.0 { (format!("{small:.0}"), mega) } else { (format!("{:.digits$}", small / step), giga) }
}

fn disk_size(gib: f32, cfg: &Config) -> (f32, &'static str) {
    let (step, [.., giga]) = cfg.sizes();
    (gib * (1024.0 / step).powi(3), giga)
}

/// Bytes per second as a number and its unit, without the "/S".
fn speed(rate: u64, cfg: &Config) -> (String, &'static str) {
    let (step, [kilo, mega, _]) = cfg.sizes();
    let small = rate as f32 / step;
    if small.round() < 1000.0 { (format!("{small:.0}"), kilo) } else { (format!("{:.1}", small / step), mega) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::TextRun;
    use crate::alerts::Monitor;
    use crate::demo::{self, Demo};

    const VIEW: View = View { width: 1600.0, height: 900.0, dpr: 1.2, page: 0, shift: 0 };

    fn scene(s: &Snapshot, view: View) -> Scene {
        configured(s, view, &Config::default())
    }

    fn configured(s: &Snapshot, view: View, cfg: &Config) -> Scene {
        let mut m = Monitor::default();
        let mut alerts = vec![];
        for _ in 0..10 {
            alerts = m.update(s, cfg);
        }
        let mut out = Scene::default();
        out.build(Some(s), &alerts, cfg, view);
        out
    }

    /// Text of each run with its horizontal extent.
    fn runs(s: &Scene) -> Vec<(&str, f32, f32, &TextRun)> {
        s.runs
            .iter()
            .map(|r| {
                let t = &s.text[r.offset as usize..(r.offset + r.len) as usize];
                (t, r.x, r.x + t.chars().count() as f32 * ADVANCE * r.size, r)
            })
            .collect()
    }

    fn extreme() -> Snapshot {
        let mut s = demo::snapshot(Demo::Warning);
        s.failed_units = (0..9).map(|i| format!("a-very-long-unit-name-number-{i}.service")).collect();
        s.disks[1] = Disk { name: "AN-EXTREMELY-LONG-NAME".into(), used_gib: 15990.0, total_gib: 16000.0, percent: 99.9 };
        let thread = |id| Some(Thread { id, load: 100.0 });
        s.cores = (0..24).map(|id| Core { id, temp: Some(100.0), threads: [thread(id), thread(id + 24)] }).collect();
        s.uptime_min = 400 * 1440;
        (s.rx_bps, s.tx_bps) = (1_250_000_000, 999_000);
        (0..7).for_each(|_| s.disks.push(s.disks[1].clone()));
        s.notices = Notices { messages: 65535, mail: 65535, other: 65535, do_not_disturb: true };
        s.bluetooth = true;
        s.fans = vec![Some(12_300), Some(12_300)];
        let gpu = Gpu { vendor: "NVIDIA", discrete: true, on: true, load: Some(100.0), temp: Some(110.0), mhz: Some(3100), fan: Some(12_300) };
        s.gpus = vec![gpu, gpu, Gpu { vendor: "AMD", ..gpu }];
        (s.swap_used_kib, s.swap_total_kib) = (150 << 20, 160 << 20);
        s.zram = Some(Zram { used_kib: 120 << 20, total_kib: 128 << 20, ram_kib: 110 << 20, ratio: 123.4 });
        s.clock = (23, 59);
        s
    }

    /// A spread of settings: every page, slot, theme and arrangement occurs.
    fn configs() -> Vec<Config> {
        (0..48)
            .map(|i| Config {
                displays: i % 3,
                arrangement: i / 3 % 3,
                swap: i % 2 == 1,
                size: [100, 70, 10][i as usize / 5 % 3],
                component_size: [100, 50, 200, 130][i as usize % 4],
                show_status: i % 7 != 3,
                show_profile: i % 5 != 2,
                position_x: i * 37 % 101,
                position_y: i * 53 % 101,
                gap: [24, 0, 200][i as usize / 2 % 3],
                margin_top: i % 5 * 20,
                margin_left: i % 4 * 30,
                margin_right: i / 2 % 3 * 14,
                margin_bottom: i / 3 % 3 * 22,
                engine1: i % 5,
                engine2: i / 2 % 5,
                engine3: (i + 3) % 5,
                engine4: i % 9,
                engine5: i * 5 % 9,
                background: i % 3,
                show_fans: i % 4 != 1,
                show_clocks: i % 5 != 1,
                resource1: i % 10,
                resource2: (i + 3) % 10,
                resource3: (i + 6) % 10,
                show_actions: i % 7 != 1,
                memo_other: true,
                page: i % 5,
                cycle_pages: i % 4,
                alert_pages: i % 5 == 0,
                status1: i % 9,
                status2: (i + 4) % 9,
                status3: (i + 6) % 9,
                clock_12h: i % 2 == 0,
                clock_seconds: i % 3 != 0,
                units: i % 4,
                theme: i % 5,
                line_width: [100, 250, 50][i as usize / 4 % 3],
                panel_border: i % 2 == 0,
                shift_pixels: i % 2 == 0,
                quiet: i % 3 == 0,
                ..Config::default()
            })
            .collect()
    }

    /// Fast cores with two threads and slow ones with one, as newer Intel chips
    /// have; without temperatures as on AMD.
    fn mixed_cores(temps: bool) -> Snapshot {
        let thread = |id| Some(Thread { id, load: 50.0 });
        let core = |i: u16| Core { id: 4 * i, temp: temps.then_some(70.0), threads: [thread(i), if i < 4 { thread(i + 8) } else { None }] };
        Snapshot { cores: (0..8).map(core).collect(), ..demo::snapshot(Demo::Normal) }
    }

    #[test]
    fn a_core_shows_both_threads_above_one_temperature() {
        let out = configured(&demo::snapshot(Demo::Normal), VIEW, &Config { page: 3, displays: 2, ..Config::default() });
        let runs = runs(&out);
        let core = runs.iter().find(|r| r.0 == "CORE 1").unwrap();
        let cx = (core.1 + core.2) / 2.0;
        // Threads 1 and 5 with 4 % and 21 %, and 37 degrees between and below them.
        let near = |text: &str| runs.iter().find(|r| r.0 == text && ((r.1 + r.2) / 2.0 - cx).abs() < 60.0).unwrap();
        let mid = |r: &(&str, f32, f32, &TextRun)| (r.1 + r.2) / 2.0;
        let (a, b, t) = (near("4"), near("21"), near("37"));
        assert!(mid(a) < cx && mid(b) > cx && (mid(t) - cx).abs() < 1.0);
        assert!(a.3.y == b.3.y && t.3.y > a.3.y && core.3.y > t.3.y);
        assert!(mid(near("1")) < cx && mid(near("5")) > cx);
    }

    fn four_fans() -> Snapshot {
        let s = demo::snapshot(Demo::Warning);
        Snapshot { fans: vec![Some(900), Some(0), Some(14_000), None], fan_scales: vec![3000, 3000, 15_000], ..s }
    }

    fn check(s: &Snapshot, view: View, cfg: &Config) {
        let out = configured(s, view, cfg);
        assert!(out.vertices.len() < usize::from(u16::MAX));
        assert!(out.indices.iter().all(|&i| usize::from(i) < out.vertices.len()));
        assert_eq!(out.indices.len() % 3, 0);
        let ok = |x: f32, y: f32| (-1.0..=view.width + 1.0).contains(&x) && (-1.0..=view.height + 1.0).contains(&y);
        assert!(out.vertices.iter().all(|v| ok(v.x, v.y)), "{cfg:?} {view:?}");
        let runs = runs(&out);
        for (i, a) in runs.iter().enumerate() {
            assert!(ok(a.1, a.3.y) && ok(a.2, a.3.y), "{} is off screen: {cfg:?}", a.0);
            for b in &runs[i + 1..] {
                let rows = a.3.y - 0.7 * a.3.size < b.3.y && b.3.y - 0.7 * b.3.size < a.3.y;
                assert!(!(rows && a.1 < b.2 - 0.5 && b.1 < a.2 - 0.5), "{:?} overlaps {:?}: {cfg:?}", a.0, b.0);
            }
        }
    }

    #[test]
    fn everything_is_on_screen_and_text_never_overlaps() {
        let views = [VIEW, View { width: 2560.0, height: 1080.0, dpr: 1.0, page: 2, ..VIEW }, View { width: 1080.0, height: 1920.0, dpr: 2.0, shift: 3, ..VIEW }];
        for s in [demo::snapshot(Demo::Normal), demo::snapshot(Demo::Caution), demo::snapshot(Demo::Warning), extreme(), four_fans(), mixed_cores(true), mixed_cores(false), Snapshot::default()] {
            for view in views {
                check(&s, view, &Config::default());
                for cfg in configs() {
                    check(&s, view, &cfg);
                }
            }
        }
    }

    /// The smallest distances of anything drawn to the screen's edges: top,
    /// bottom, left, right.
    fn distances(cfg: &Config, v: View) -> ([f32; 4], f32) {
        let out = configured(&demo::snapshot(Demo::Warning), v, cfg);
        let drawn = out.vertices.iter().filter(|v| v.rgba[..3] != [0, 0, 0]).map(|v| (v.x, v.x, v.y, v.y));
        let text = runs(&out).into_iter().map(|r| (r.1, r.2, r.3.y - 0.72 * r.3.size, r.3.y)).collect::<Vec<_>>();
        let all = drawn.chain(text).fold([f32::MAX; 4], |d, (x0, x1, y0, y1)| {
            [d[0].min(y0), d[1].min(v.height - y1), d[2].min(x0), d[3].min(v.width - x1)]
        });
        (all, out.scale)
    }

    #[test]
    fn margins_are_exact() {
        for (width, height) in SCREENS {
            for i in 0..27 {
                let (displays, arrangement, swap) = (i % 3, i / 3 % 3, i / 9 % 2 == 1);
                for m in [[0, 0, 0, 0], [50, 10, 0, 90]] {
                    let cfg = Config {
                        displays, arrangement, swap, show_status: i % 2 == 0,
                        margin_top: m[0], margin_bottom: m[1], margin_left: m[2], margin_right: m[3],
                        ..Config::default()
                    };
                    let (d, unit) = distances(&cfg, View { width, height, ..VIEW });
                    for (edge, (d, m)) in d.iter().zip(m).enumerate() {
                        // Without a status line a row of text is the lowest
                        // thing, and text does not fill its row.
                        let slack = if edge == 1 && !cfg.show_status { 7.0 } else { 3.0 };
                        let off = d - m as f32;
                        assert!(off > -1.0 && off < slack * unit + 1.0, "{d} instead of {m}: {width}x{height} {cfg:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn displays_stack_on_a_tall_screen() {
        let spread = |view| {
            let out = scene(&demo::snapshot(Demo::Normal), view);
            let at = |text: &str| runs(&out).into_iter().find(|r| r.0 == text).map(|r| (r.1, r.3.y)).unwrap();
            let (a, b) = (at("1 CPU"), at("SYSTEM"));
            (b.0 - a.0).abs() > (b.1 - a.1).abs()
        };
        assert!(spread(VIEW));
        assert!(!spread(View { width: 900.0, height: 1600.0, ..VIEW }));
    }

    const SCREENS: [(f32, f32); 8] = [
        (1600.0, 900.0),
        (1920.0, 1080.0),
        (1280.0, 800.0),
        (2560.0, 1440.0),
        (3440.0, 1440.0),
        (5120.0, 1440.0),
        (3840.0, 2160.0),
        (1080.0, 1920.0),
    ];

    /// The system display's sections on a screen, the space they have, and the
    /// size of a design unit.
    fn arranged(s: &Snapshot, cfg: &Config, (width, height): (f32, f32)) -> (Vec<(Section, Area)>, f32, f32, f32) {
        let p = plan(s, cfg, View { width, height, ..VIEW }, Gauges::of(s, &[], cfg).columns());
        let a = p.right.unwrap();
        let (w, h) = (a.w / p.unit - 2.0 * PAD, a.h / p.unit - TITLE - STATUS);
        (place(&sections(None, s), usize::MAX, w, h, s), w, h, p.unit)
    }

    #[test]
    fn status_dividers_line_up_with_three_columns() {
        let mut checked = 0;
        for (width, height) in SCREENS {
            let out = scene(&demo::snapshot(Demo::Normal), View { width, height, ..VIEW });
            // Centres of the upright lines of a colour, with their heights.
            let upright = |c: Rgba| -> Vec<(f32, f32)> {
                out.vertices
                    .windows(4)
                    .filter(|v| v.iter().all(|p| p.rgba == c))
                    .filter(|v| v[0].y == v[1].y && v[1].x == v[2].x && v[2].y == v[3].y && v[3].x == v[0].x)
                    .filter(|v| v[1].x - v[0].x < 8.0 && v[3].y - v[0].y > 40.0 * out.scale)
                    .map(|v| ((v[0].x + v[1].x) / 2.0, v[3].y - v[0].y))
                    .collect()
            };
            // Bars of cores share the colour, but the lines between columns are the tallest.
            let dim = upright(out.pal.dim);
            let tallest = dim.iter().map(|l| l.1).fold(0.0, f32::max);
            let mut columns: Vec<f32> = dim.into_iter().filter(|l| l.1 > tallest - 1.0).map(|l| l.0).collect();
            columns.dedup_by(|a, b| (*a - *b).abs() < 1.0);
            if columns.len() != 2 {
                continue;
            }
            let status: Vec<f32> = upright(out.pal.line)
                .into_iter()
                .filter(|l| (l.1 - 62.0 * out.scale).abs() < 1.0)
                .map(|l| l.0)
                .collect();
            assert_eq!(status.len(), 2, "{width}x{height}");
            for (s, c) in status.iter().zip(&columns) {
                assert!((s - c).abs() < 1.0, "{width}x{height}: status line at {s}, column line at {c}");
            }
            checked += 1;
        }
        assert!(checked > 0, "no screen has three columns");
    }

    #[test]
    fn every_screen_is_filled_with_every_section() {
        let s = demo::snapshot(Demo::Normal);
        for screen in SCREENS {
            let (placed, w, h, unit) = arranged(&s, &Config::default(), screen);
            assert_eq!(placed.len(), 7, "{screen:?}");
            let covered: f32 = placed.iter().map(|(_, a)| a.w * a.h).sum::<f32>() / (w * h);
            println!("{screen:?}: {covered:.2} in use, text {:.1} px, {w:.0}x{h:.0}", unit * 20.0);
            assert!(covered > 0.75, "{screen:?}: only {covered} in use");
        }
    }

    #[test]
    fn sections_never_overlap_or_leave_the_display() {
        for s in [demo::snapshot(Demo::Normal), extreme(), four_fans()] {
            for screen in SCREENS {
                for component_size in [50, 100, 150, 200] {
                    let (placed, w, h, _) = arranged(&s, &Config { component_size, ..Config::default() }, screen);
                    assert!(!placed.is_empty());
                    for (i, (p, a)) in placed.iter().enumerate() {
                        assert!(a.x >= 0.0 && a.y >= 0.0 && a.x + a.w <= w + 0.1 && a.y + a.h <= h + 0.1, "{p:?} {a:?} in {w}x{h}");
                        for (q, b) in &placed[i + 1..] {
                            let apart = a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                            assert!(apart, "{p:?} {a:?} meets {q:?} {b:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn component_size_rearranges_the_page() {
        let s = demo::snapshot(Demo::Normal);
        let at = |component_size| arranged(&s, &Config { component_size, ..Config::default() }, (1920.0, 1080.0));
        let (small, normal, large) = (at(60), at(100), at(125));
        assert!(small.3 < normal.3 && normal.3 < large.3);
        assert_eq!(small.0.len(), 7);
        assert!(large.0.len() < 7, "what no longer fits gives way");
        assert!(large.0.iter().any(|p| p.0 == Disks), "the page's own sections come first");
    }

    #[test]
    fn things_that_come_and_go_do_not_change_the_size() {
        let mut s = demo::snapshot(Demo::Normal);
        let unit = |s: &Snapshot| arranged(s, &Config::default(), (1600.0, 900.0)).3;
        let before = unit(&s);
        s.gpus[0] = Gpu { on: true, load: Some(50.0), temp: Some(60.0), ..s.gpus[0] };
        s.nets.push(s.nets[0].clone());
        s.nets.truncate(3);
        assert_eq!(unit(&s), before);
    }

    #[test]
    fn pages_cycle_until_an_alert_calls_one_up() {
        let cfg = Config { page: 1, cycle_pages: 10, ..Config::default() };
        let text = |s: &Snapshot, page| configured(s, View { page, ..VIEW }, &cfg).text;
        let s = demo::snapshot(Demo::Normal);
        let only = |page, has: &str, not: &str| text(&s, page).contains(has) && !text(&s, page).contains(not);
        assert!(only(0, "NETWORK", "MAIN BUS") && only(1, "MAIN BUS", "NETWORK") && only(2, "CORES, LOAD", "NETWORK"));
        assert!(only(3, "STORAGE", "NETWORK"));
        assert!(text(&s, 4).contains("MAIN BUS") && text(&s, 4).contains("NETWORK"), "the overview has its turn too");
        assert!(text(&demo::snapshot(Demo::Warning), 1).contains("CORES, LOAD"));
    }

    #[test]
    fn a_chosen_page_stays_until_a_new_alert() {
        let mut out = Scene::default();
        let alert = |system, page| Alert { level: Level::Caution, system, message: "FAULT".into(), actions: vec![], page };
        let mut title = |choose: bool, page: i32, alerts: &[Alert]| {
            if choose {
                out.choose_page();
            }
            out.build(Some(&demo::snapshot(Demo::Normal)), alerts, &Config { page, ..Config::default() }, VIEW);
            ["ELEC", "CPU", "STORAGE", "SYSTEM"].into_iter().find(|t| runs(&out).iter().any(|r| r.0 == *t && r.3.size > 20.0)).unwrap()
        };
        let service = alert("SVC", Page::System);
        let (hot, full) = (alert("CPU", Page::Engine), alert("STOR", Page::Storage));
        assert_eq!(title(false, 2, std::slice::from_ref(&service)), "ELEC", "services call up nothing");
        assert_eq!(title(false, 2, &[hot.clone(), service.clone()]), "CPU");
        // Choosing the page that is set already has to work as well.
        assert_eq!(title(true, 2, std::slice::from_ref(&hot)), "ELEC");
        assert_eq!(title(false, 2, std::slice::from_ref(&hot)), "ELEC");
        assert_eq!(title(false, 4, std::slice::from_ref(&hot)), "STORAGE");
        assert_eq!(title(false, 2, std::slice::from_ref(&hot)), "ELEC");
        assert_eq!(title(false, 2, &[hot.clone(), full.clone()]), "STORAGE", "a new alert calls");
        assert_eq!(title(true, 2, &[hot.clone(), full]), "ELEC");
        assert_eq!(title(false, 2, &[]), "ELEC");
        assert_eq!(title(false, 2, &[hot]), "CPU", "it came back");
    }

    #[test]
    fn a_plan_is_made_again_only_when_it_has_to() {
        let (mut s, mut cfg, mut out) = (demo::snapshot(Demo::Normal), Config::default(), Scene::default());
        let mut unit = |s: &Snapshot, cfg: &Config, v: View| {
            out.build(Some(s), &[], cfg, v);
            let mut fresh = Scene::default();
            fresh.build(Some(s), &[], cfg, v);
            assert!(out.vertices == fresh.vertices && out.runs == fresh.runs, "an old plan was used");
        };
        unit(&s, &cfg, VIEW);
        s.cpu_load = 77.0;
        unit(&s, &cfg, VIEW);
        (0..4).for_each(|_| s.disks.push(s.disks[0].clone()));
        unit(&s, &cfg, VIEW);
        cfg.component_size = 70;
        unit(&s, &cfg, VIEW);
        cfg.gap = 90;
        unit(&s, &cfg, View { width: 2000.0, ..VIEW });
    }

    #[test]
    fn held_cautions_are_counted_and_warnings_still_show() {
        let text = |k| {
            let mut s = demo::snapshot(k);
            s.notices.do_not_disturb = true;
            scene(&s, VIEW).text
        };
        let t = text(Demo::Caution);
        assert!(t.contains("HELD") && !t.contains("LO LEVEL") && !t.contains("NORMAL"));
        assert!(text(Demo::Warning).contains("OVERHEAT"));
    }

    #[test]
    fn two_gpus_make_three_engines() {
        let mut s = demo::snapshot(Demo::Normal);
        let text = |s: &Snapshot| scene(s, VIEW).text;
        let t = text(&s);
        assert!(t.contains("1 CPU") && t.contains("2 NVIDIA GPU") && t.contains("3 INTEL GPU"));
        s.gpus[1].vendor = "NVIDIA";
        assert!(text(&s).contains("2 DGPU") && text(&s).contains("3 IGPU"));
        s.gpus.pop();
        assert!(text(&s).contains("2 GPU") && !text(&s).contains("3 "));
    }

    #[test]
    fn dials_are_centred() {
        let half = Engine { load: Some(50.0), temp: Some(55.0), red: 90.0, ..Engine::default() };
        let sides = |draw: &dyn Fn(&mut Scene)| {
            let mut out = Scene::default();
            out.reset(1.0, 1.0, 0.0, 0.0);
            out.pal = Palette::desktop(&Config::default());
            draw(&mut out);
            let text = runs(&out).into_iter().flat_map(|r| [r.1, r.2]).collect::<Vec<_>>();
            out.vertices.iter().map(|v| v.x).chain(text).fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)))
        };
        for r in [60.0, 78.0, 120.0] {
            let k = (r / 78.0_f32).clamp(0.8, 1.25);
            for (a, b) in [sides(&|o| o.load_dial(300.0, 200.0, r, k, &half)), sides(&|o| o.temperature_dial(300.0, 200.0, r, k, &half))] {
                // The red end of the scale is 1.5 thicker on its side.
                assert!((a + b - 600.0).abs() < 1.6, "from {a} to {b} with radius {r}");
            }
        }
    }

    #[test]
    fn charging_replaces_external_power() {
        let mut s = demo::snapshot(Demo::Normal);
        // Without the system pages, whose schematic has the same words.
        let cfg = Config { displays: 1, ..Config::default() };
        let mut memos = |charge| {
            s.ac_online = Some(true);
            s.battery.as_mut().unwrap().charge = charge;
            let text = configured(&s, VIEW, &cfg).text;
            (text.contains("EXT PWR"), text.contains("CHARGING"))
        };
        assert_eq!(memos(Charge::Charging), (false, true));
        assert_eq!(memos(Charge::Idle), (true, false));
    }

    #[test]
    fn two_fans_share_a_column() {
        let mut s = demo::snapshot(Demo::Warning);
        let cfg = Config { engine4: 5, engine5: 6, ..Config::default() };
        assert_eq!(Gauges::of(&s, &[], &cfg).columns(), 4);
        let count = |s: &Snapshot, t: &str| configured(s, VIEW, &cfg).text.matches(t).count();
        // Once as a gauge and once under cooling; the fault adds its message.
        assert_eq!((count(&s, "FAN 1"), count(&s, "FAN 2")), (2, 3));
        (s.fans, s.fan_scales, s.fans_set) = (vec![Some(3200)], vec![4200], true);
        assert_eq!(Gauges::of(&s, &[], &cfg).columns(), 4);
        assert!(count(&s, "FANS SET") == 2 && count(&s, "4200") == 1);
    }

    #[test]
    fn all_sizes_follow_the_unit() {
        let mut s = demo::snapshot(Demo::Warning);
        (s.rx_bps, s.tx_bps) = (12_300, 2_100_000);
        let shown = |units| {
            let out = configured(&s, VIEW, &Config { units, resource3: 9, ..Config::default() });
            runs(&out).iter().map(|r| r.0.to_owned()).collect::<Vec<_>>()
        };
        // 13.5 GiB of memory, 2.1 GiB in zram that take 0.60 GiB, a disk of
        // 359 GiB, and both speeds.
        let cases: [(i32, &[&str], &str); 3] = [
            (1, &["GI", "13.5", "2.1", "614 MI", "OF 359 GI", "12", "KI/S", "2.0", "MI/S"], "B"),
            (2, &["GB", "13.5", "2.1", "614 MB", "OF 359 GB", "12", "KB/S", "2.0", "MB/S"], "I"),
            (3, &["GB", "14.5", "2.3", "644 MB", "OF 385 GB", "12", "KB/S", "2.1", "MB/S"], "I"),
        ];
        for (units, wanted, other) in cases {
            let shown = shown(units);
            for w in wanted {
                assert!(shown.iter().any(|t| t == w), "{w} with units {units}");
            }
            for prefix in ["K", "M", "G"] {
                let wrong = format!("{prefix}{other}");
                assert!(!shown.iter().any(|t| t.split([' ', '/']).any(|word| word == wrong)), "{wrong} with units {units}");
            }
        }
    }

    #[test]
    fn little_memory_is_not_shown_as_none() {
        let text = |kib, units| {
            let (text, unit) = amount(kib, 1, &Config { units, ..Config::default() });
            format!("{text} {unit}")
        };
        assert_eq!([1, 2, 3].map(|u| text(0, u)), ["0.0 GI", "0.0 GB", "0.0 GB"]);
        assert_eq!([1, 2, 3].map(|u| text(7 << 10, u)), ["7 MI", "7 MB", "7 MB"]);
        // Never more than three digits.
        assert_eq!((text(1000 << 10, 2), text(999 << 10, 2)), ("1.0 GB".into(), "999 MB".into()));
        assert_eq!((text(953 << 10, 3), text(954 << 10, 3)), ("999 MB".into(), "1.0 GB".into()));

        // As read from a machine that had just begun to swap.
        let mut s = demo::snapshot(Demo::Normal);
        s.zram = Some(Zram { used_kib: 6800, total_kib: 15_553_180, ram_kib: 2168, ratio: 3.136 });
        s.swap_used_kib = 8128;
        s.quantize();
        let out = configured(&s, VIEW, &Config { resource2: 9, units: 2, ..Config::default() });
        let shown = runs(&out);
        assert!(["7", "MB", "2", "3.1:1"].iter().all(|t| shown.iter().any(|r| r.0 == *t)));
    }

    #[test]
    fn zram_shows_what_it_costs() {
        let mut s = demo::snapshot(Demo::Warning);
        let t = scene(&s, VIEW).text;
        assert!(t.contains("ZRAM") && t.contains("3.5:1") && !t.contains("SWAP"));
        s.zram = None;
        let t = scene(&s, VIEW).text;
        assert!(t.contains("SWAP") && !t.contains(":1"));
    }

    #[test]
    fn the_background_is_black_unless_asked_otherwise() {
        let s = demo::snapshot(Demo::Normal);
        let corners = |c: &Config| {
            let v = configured(&s, VIEW, c).vertices;
            (v[0].rgba, v[4].rgba)
        };
        const BLACK: Rgba = [0, 0, 0, 255];
        for theme in 0..5 {
            assert_eq!(corners(&Config { theme, ..Config::default() }).0, BLACK);
            assert_eq!(corners(&Config { theme, panel_border: true, ..Config::default() }), (BLACK, BLACK));
        }
        assert_ne!(corners(&Config { background: 1, ..Config::default() }).0, BLACK);
    }

    #[test]
    fn a_picture_replaces_the_background() {
        let s = demo::snapshot(Demo::Normal);
        let cfg = Config { background_image: "file:///a.png".into(), panel_opacity: 50, ..Config::default() };
        let first = |c: &Config| configured(&s, VIEW, c).vertices[0].rgba;
        assert_eq!(first(&Config::default())[3], 255);
        assert_eq!(first(&cfg)[3], 128);
    }

    #[test]
    fn no_data_is_never_reported_as_normal() {
        let mut out = Scene::default();
        out.build(None, &[], &Config::default(), VIEW);
        assert!(out.text.is_empty() && !out.vertices.is_empty());
    }

    #[test]
    fn a_system_is_named_once_per_level() {
        let alert = |level, message: &str| Alert { level, system: "SVC", message: message.into(), actions: vec![], page: Page::System };
        let (red, amber) = (Level::Warning, Level::Caution);
        let mut out = Scene::default();
        let alerts = [alert(red, "FIRST"), alert(amber, "SECOND"), alert(amber, "THIRD")];
        out.build(Some(&demo::snapshot(Demo::Normal)), &alerts, &Config::default(), VIEW);
        assert_eq!(runs(&out).iter().filter(|r| r.0 == "SVC").count(), 2);
        // Still below each other.
        let x = |text| runs(&out).iter().find(|r| r.0 == text).map(|r| r.3.x).unwrap();
        assert_eq!(x("SECOND"), x("THIRD"));
    }

    #[test]
    fn too_many_alerts_are_counted_not_dropped() {
        let out = scene(&extreme(), VIEW);
        assert!(out.text.contains(" MORE"));
    }
}
