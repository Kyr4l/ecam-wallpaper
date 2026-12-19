//! The phone version: what an ordinary Android app can read, its alert rules,
//! its settings, and a layout that fills whatever height it is given.

use crate::alerts::{Action, Alert, Latch, Level, Page, VpnWatch, manual};
use crate::demo::Demo;
use crate::palette::{Palette, Rgba};
use crate::scene::At::*;
use crate::scene::*;

const DESIGN_W: f32 = 360.0;
const ROW: f32 = 19.0;
/// Heights of the parts at their tightest, in design units.
const DIAL_H: f32 = 116.0;
const BAR_H: f32 = 28.0;
const BARS_PAD: f32 = 12.0;
const TEXT_PAD: f32 = 13.0;
const FOOT_H: f32 = 26.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dial {
    Thermal,
    Clock,
    BatTemp,
    Battery,
    Memory,
    Storage,
    Signal,
}

/// The user's settings. Positions are up to the front end.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// Share of the width to use, up to 1.
    pub size: f32,
    /// Dials side by side, 2 to 4; 0 picks the largest that fit.
    pub columns: u8,
    pub dials: Vec<Dial>,
    /// Battery, power, memory and storage.
    pub bars: [bool; 4],
    pub messages: bool,
    pub footer: bool,
    pub theme: u8,
    pub brightness: f32,
    /// Factor on every line's thickness.
    pub weight: f32,
    pub bat_low: f32,
    pub bat_hot: f32,
    pub disk_high: f32,
    pub vpn_alert: bool,
    /// Keep cautions off the list while Do Not Disturb is on.
    pub quiet: bool,
    pub show_calls: bool,
    pub show_messages: bool,
    pub show_mail: bool,
    pub show_vpn: bool,
    pub show_alarm: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            size: 1.0,
            columns: 0,
            dials: vec![Dial::Thermal, Dial::Clock, Dial::BatTemp, Dial::Signal],
            bars: [true; 4],
            messages: true,
            footer: true,
            theme: 0,
            brightness: 1.0,
            weight: 1.0,
            bat_low: 15.0,
            bat_hot: 43.0,
            disk_high: 90.0,
            vpn_alert: true,
            quiet: true,
            show_calls: true,
            show_messages: true,
            show_mail: true,
            show_vpn: true,
            show_alarm: true,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Phone {
    /// Share of the heat budget in use; at 100 the system throttles hard.
    pub thermal: Option<u16>,
    /// Android's own thermal status, 0 (none) to 6 (shutdown).
    pub thermal_status: u8,
    /// Fastest core's clock and limit.
    pub mhz: Option<u32>,
    pub max_mhz: u32,
    pub bat_percent: u8,
    pub bat_decidegrees: i32,
    pub bat_milliwatts: u32,
    pub charging: bool,
    pub plugged: bool,
    /// False when the system reports the battery as worn, dead or overheated.
    pub bat_healthy: bool,
    pub mem_used_mib: u32,
    pub mem_total_mib: u32,
    pub mem_low: bool,
    pub disk_used_mib: u32,
    pub disk_total_mib: u32,
    pub wifi: bool,
    pub mobile: bool,
    pub bluetooth: bool,
    pub airplane: bool,
    pub saver: bool,
    pub rx_bps: u64,
    pub tx_bps: u64,
    pub uptime_min: u32,
    pub vpn: bool,
    pub do_not_disturb: bool,
    /// Missed calls, and chats and mails with an unread notification.
    pub calls: u16,
    pub messages: u16,
    pub mail: u16,
    /// Next alarm within a day, in minutes after midnight.
    pub alarm: Option<u16>,
    /// Mobile signal in dBm.
    pub signal: Option<i16>,
}

impl Phone {
    /// Rounds to what is drawn; see `Snapshot::quantize`.
    pub fn quantize(&mut self) {
        if let Some(m) = &mut self.mhz {
            *m = (*m + 50) / 100 * 100;
        }
        self.bat_decidegrees = (self.bat_decidegrees + 5) / 10 * 10;
        self.bat_milliwatts = (self.bat_milliwatts + 50) / 100 * 100;
        self.mem_used_mib = (self.mem_used_mib + 51) / 102 * 102;
        self.disk_used_mib = (self.disk_used_mib + 512) / 1024 * 1024;
        for r in [&mut self.rx_bps, &mut self.tx_bps] {
            let step = if *r < 1_000_000 { 1_000 } else { 100_000 };
            *r = (*r + step / 2) / step * step;
        }
    }

    fn mem_percent(&self) -> f32 {
        self.mem_used_mib as f32 * 100.0 / self.mem_total_mib.max(1) as f32
    }

    fn disk_percent(&self) -> f32 {
        self.disk_used_mib as f32 * 100.0 / self.disk_total_mib.max(1) as f32
    }

    pub fn demo(kind: Demo) -> Self {
        let normal = Self {
            thermal: Some(61),
            mhz: Some(1400),
            max_mhz: 2500,
            bat_percent: 73,
            bat_decidegrees: 270,
            bat_milliwatts: 1100,
            bat_healthy: true,
            mem_used_mib: 4700,
            mem_total_mib: 11400,
            disk_used_mib: 92 * 1024,
            disk_total_mib: 226 * 1024,
            wifi: true,
            bluetooth: true,
            rx_bps: 12_000,
            tx_bps: 3_000,
            uptime_min: 1840,
            vpn: true,
            messages: 2,
            mail: 5,
            alarm: Some(7 * 60),
            signal: Some(-84),
            ..Self::default()
        };
        match kind {
            Demo::Normal => normal,
            Demo::Caution => Self { bat_percent: 14, disk_used_mib: 208 * 1024, wifi: false, mobile: true, calls: 1, ..normal },
            Demo::Warning => Self {
                thermal: Some(104),
                thermal_status: 3,
                mhz: Some(900),
                bat_decidegrees: 470,
                bat_milliwatts: 18_200,
                charging: true,
                plugged: true,
                mem_used_mib: 10_700,
                mem_low: true,
                ..normal
            },
        }
    }
}

const SAVER: Action = manual("BAT SAVER", "ON");

#[derive(Default)]
pub struct PhoneMonitor {
    bat_hot: Latch,
    bat_very_hot: Latch,
    bat_low: Latch,
    bat_critical: Latch,
    disk_low: Latch,
    disk_full: Latch,
    vpn: VpnWatch,
}

impl PhoneMonitor {
    /// Returns the active alerts, warnings first.
    pub fn update(&mut self, p: &Phone, cfg: &Config) -> Vec<Alert> {
        use Level::*;
        let mut out = Vec::new();
        let mut push = |level, system, message: &str, actions: &[Action]| {
            out.push(Alert { level, system, message: message.into(), actions: actions.to_vec(), page: Page::System });
        };
        // Android already debounces its status; 3 is "severe".
        match p.thermal_status {
            0 => {}
            1 | 2 => push(Caution, "PHONE", "HI TEMP", &[]),
            _ => push(Warning, "PHONE", "OVERHEAT", &[manual("APPS", "CLOSE"), manual("DIRECT SUN", "AVOID")]),
        }

        let t = p.bat_decidegrees as f32 / 10.0;
        let very_hot = self.bat_very_hot.above(t, 50.0, 47.0, 2);
        let hot = self.bat_hot.above(t, cfg.bat_hot, cfg.bat_hot - 2.0, 2);
        let todo = if p.charging { &[manual("CHARGER", "UNPLUG")][..] } else { &[] };
        if very_hot {
            push(Warning, "BAT", "OVERHEAT", todo);
        } else if hot {
            push(Caution, "BAT", "HI TEMP", todo);
        }
        let level = if p.plugged { 100.0 } else { f32::from(p.bat_percent) };
        let critical = self.bat_critical.below(level, 5.0, 8.0, 1);
        let low = self.bat_low.below(level, cfg.bat_low, cfg.bat_low + 3.0, 1);
        let todo = if p.saver { &[manual("CHARGER", "CONNECT")][..] } else { &[manual("CHARGER", "CONNECT"), SAVER] };
        if critical {
            push(Warning, "ELEC", "BAT EMERGENCY", todo);
        } else if low {
            push(Caution, "ELEC", "BAT LO LEVEL", todo);
        }
        if !p.bat_healthy {
            push(Caution, "BAT", "HEALTH FAULT", &[]);
        }
        // The system's own threshold: it is about to close background apps.
        if p.mem_low {
            push(Caution, "MEM", "LO MEMORY", &[manual("APPS", "CLOSE")]);
        }
        let disk = p.disk_percent();
        let full = self.disk_full.above(disk, 98.0, 96.0, 1);
        let low = self.disk_low.above(disk, cfg.disk_high, cfg.disk_high - 2.0, 1);
        if full {
            push(Warning, "STOR", "FULL", &[manual("FILES", "CLEAN UP")]);
        } else if low {
            push(Caution, "STOR", "LO SPACE", &[manual("FILES", "CLEAN UP")]);
        }
        if self.vpn.lost(p.vpn, p.uptime_min) && cfg.vpn_alert {
            push(Caution, "NET", "VPN LOST", &[manual("VPN", "RECONNECT")]);
        }
        out.sort_by_key(|a| std::cmp::Reverse(a.level));
        out
    }
}

/// Where to draw, in pixels: the full width between `top` and `bottom`.
#[derive(Clone, Copy, Debug)]
pub struct PhoneView {
    pub width: f32,
    pub top: f32,
    pub bottom: f32,
}

/// How the parts share the height.
struct Plan {
    columns: usize,
    /// Factor on all vertical steps.
    stretch: f32,
    rows: usize,
    /// Height the plan really needs; more than was given if it cannot fit.
    height: f32,
}

/// Size of a dial relative to three in a row.
fn dial_scale(columns: usize) -> f32 {
    [1.45, 1.0, 0.74][columns.clamp(2, 4) - 2]
}

impl Config {
    fn plan(&self, height: f32) -> Plan {
        let n = self.dials.len();
        let dials = |c: usize| n.div_ceil(c) as f32 * DIAL_H * dial_scale(c);
        let bars = self.bars.iter().filter(|b| **b).count().div_ceil(2) as f32 * BAR_H;
        let rest = if bars > 0.0 { bars + BARS_PAD } else { 0.0 }
            + if self.messages { TEXT_PAD } else { 0.0 }
            + if self.footer { FOOT_H } else { 0.0 };
        let text = |rows: usize| if self.messages { rows as f32 * ROW } else { 0.0 };
        let columns = match self.columns {
            0 => {
                // A single dial left over on the last row looks like a mistake.
                let mut tidy = [2, 3, 4].into_iter().filter(|&c| c == 2 || n % c != 1);
                let fits = |c: &usize| dials(*c) + rest + text(7) <= height;
                tidy.clone().find(fits).unwrap_or_else(|| tidy.by_ref().last().unwrap_or(3))
            }
            c => usize::from(c).clamp(2, 4),
        };
        let fixed = dials(columns) + rest;
        let most = if self.messages { 1.3 } else { 1.8 };
        let stretch = (height / (fixed + text(9)).max(1.0)).clamp(1.0, most);
        let rows = if self.messages { (((height - fixed * stretch) / (ROW * stretch)) as usize).max(3) } else { 0 };
        Plan { columns, stretch, rows, height: fixed * stretch + text(rows) * stretch }
    }
}

impl Scene {
    pub fn build_phone(&mut self, p: &Phone, alerts: &[Alert], cfg: &Config, v: PhoneView) {
        let height = (v.bottom - v.top).max(1.0);
        let mut scale = (v.width / DESIGN_W * cfg.size.clamp(0.3, 1.0)).max(0.01);
        let mut plan = cfg.plan(height / scale);
        if plan.height > height / scale {
            scale = height / plan.height;
        }
        // Rows that do not divide the height evenly leave a little to spread.
        let spare = height / scale - plan.height;
        if cfg.messages {
            plan.height += spare.max(0.0);
        }
        self.reset(scale, 1.0, (v.width - DESIGN_W * scale) / 2.0, v.top);
        let pal = Palette::theme(cfg.theme).dimmed(cfg.brightness);
        Painter { s: self, p, alerts, cfg, pal, w: cfg.weight.clamp(0.5, 2.0) }.all(&plan);
    }
}

struct Painter<'a> {
    s: &'a mut Scene,
    p: &'a Phone,
    alerts: &'a [Alert],
    cfg: &'a Config,
    pal: Palette,
    /// Line thickness factor.
    w: f32,
}

impl Painter<'_> {
    fn all(&mut self, plan: &Plan) {
        let f = plan.stretch;
        let mut y = 0.0;
        for (i, dials) in self.cfg.dials.chunks(plan.columns).enumerate() {
            let k = dial_scale(plan.columns);
            let step = 354.0 / plan.columns as f32;
            let left = 180.0 - step * (dials.len() - 1) as f32 / 2.0;
            let top = DIAL_H * k * f * i as f32 + DIAL_H * k * (f - 1.0) / 2.0;
            for (j, dial) in dials.iter().enumerate() {
                self.dial(left + step * j as f32, top, k, *dial);
            }
            y = DIAL_H * k * f * (i + 1) as f32;
        }

        let bars: Vec<usize> = (0..4).filter(|&i| self.cfg.bars[i]).collect();
        if !bars.is_empty() {
            self.rule(y, false);
            let step = BAR_H * f;
            for (i, bar) in bars.iter().enumerate() {
                let x = if i % 2 == 0 { 14.0 } else { 190.0 };
                self.bar(x, y + 18.0 + (step - BAR_H) / 2.0 + step * (i / 2) as f32, *bar);
            }
            y += BARS_PAD * f + step * bars.len().div_ceil(2) as f32;
        }

        let foot = if self.cfg.footer { FOOT_H * f } else { 0.0 };
        if self.cfg.messages {
            self.rule(y, true);
            let bottom = plan.height - foot;
            self.s.vline(248.0, y + 6.0, bottom - 8.0, 1.5 * self.w, self.pal.line);
            let first = y + 19.0 + ROW * (f - 1.0) / 2.0;
            self.messages(first, ROW * f, plan.rows);
            self.memos(first, ROW * f, plan.rows);
            y = bottom;
        }
        if self.cfg.footer {
            self.footer(y, y + 19.0 + FOOT_H * (f - 1.0) / 2.0);
        }
    }

    /// A line above a part, unless the part is the first one.
    fn rule(&mut self, y: f32, split: bool) {
        if y > 0.0 {
            let (t, c) = (1.5 * self.w, self.pal.line);
            let spans: &[[f32; 2]] = if split { &[[14.0, 242.0], [254.0, 346.0]] } else { &[[14.0, 346.0]] };
            for [a, b] in spans {
                self.s.hline(*a, *b, y, t, c);
            }
        }
    }

    fn status(&self, system: &str) -> Rgba {
        self.pal.status(self.alerts.iter().filter(|a| a.system == system).map(|a| a.level).max())
    }

    fn heat(&self) -> Rgba {
        let hot = |a: &&Alert| a.system == "BAT" && matches!(a.message.as_str(), "OVERHEAT" | "HI TEMP");
        self.pal.status(self.alerts.iter().filter(hot).map(|a| a.level).max())
    }

    /// `k` scales the whole instrument around `cx` and `top`.
    fn dial(&mut self, cx: f32, top: f32, k: f32, dial: Dial) {
        let p = self.p;
        let percent = |v: f32| (v / 100.0, format!("{v:.0}"));
        let t = p.bat_decidegrees as f32 / 10.0;
        // Needle position from 0 to 1 with the number to print, start of the red arc.
        let (name, unit, value, red, c) = match dial {
            Dial::Thermal => ("THERMAL", "% LIMIT", p.thermal.map(|t| (f32::from(t) / 120.0, t.to_string())), 100.0 / 120.0, self.status("PHONE")),
            Dial::Clock => {
                let v = p.mhz.map(|m| (m as f32 / p.max_mhz.max(1) as f32, format!("{:.1}", m as f32 / 1000.0)));
                ("CPU CLK", "GHZ", v, 1.0, self.pal.green)
            }
            Dial::BatTemp => ("BAT TEMP", "°C", Some((t / 60.0, format!("{t:.0}"))), 50.0 / 60.0, self.heat()),
            Dial::Battery => ("BATTERY", "%", Some(percent(p.bat_percent.into())), 1.0, self.status("ELEC")),
            Dial::Memory => ("MEMORY", "%", Some(percent(p.mem_percent())), 1.0, self.status("MEM")),
            Dial::Storage => ("STORAGE", "%", Some(percent(p.disk_percent())), 1.0, self.status("STOR")),
            Dial::Signal => ("SIGNAL", "DBM", p.signal.map(|s| ((f32::from(s) + 140.0) / 96.0, s.to_string())), 1.0, self.pal.green),
        };

        let (cy, r, w) = (top + 64.0 * k, 42.0 * k, self.w * k.sqrt());
        let angle = |v: f32| 225.0 - 225.0 * v.clamp(0.0, 1.0);
        let pal = &self.pal;
        self.s.label(Mid, cx, top + 13.0 * k, 12.0 * k, pal.white, name);
        self.s.arc(cx, cy, r, 225.0, 0.0, 1.5 * w, pal.line);
        if red < 1.0 {
            self.s.arc(cx, cy, r, angle(red), 0.0, 3.5 * w, pal.red);
        }
        for v in [0.0, 0.5, 1.0] {
            self.s.ray(cx, cy, r - 6.0 * k, r, angle(v), 1.5 * w, pal.line);
        }
        self.s.frame(cx + 2.0 * k, top + 71.0 * k, 46.0 * k, 20.0 * k, w, pal.dim);
        let (text, c) = match &value {
            Some((v, text)) => {
                self.s.ray(cx, cy, 10.0 * k, r + 3.0 * k, angle(*v), 2.5 * w, c);
                (text.as_str(), c)
            }
            None => ("--", pal.white),
        };
        self.s.label(Right, cx + 45.0 * k, top + 86.5 * k, 15.0 * k, c, text);
        self.s.label(Mid, cx, top + 107.0 * k, 10.0 * k, pal.cyan, unit);
    }

    fn bar(&mut self, x: f32, y: f32, which: usize) {
        let p = self.p;
        let gib = |mib: u32| mib as f32 / 1024.0;
        let (name, value, unit, percent, c) = match which {
            0 => ("BAT", p.bat_percent.to_string(), "%".into(), f32::from(p.bat_percent), self.status("ELEC")),
            1 => {
                let (name, full) = if p.charging { ("CHARGE", 45_000.0) } else { ("DRAW", 8_000.0) };
                let mw = p.bat_milliwatts as f32;
                (name, format!("{:.1}", mw / 1000.0), "W".into(), mw * 100.0 / full, self.pal.green)
            }
            2 => ("MEM", format!("{:.1}", gib(p.mem_used_mib)), format!("/{:.0} GI", gib(p.mem_total_mib)), p.mem_percent(), self.status("MEM")),
            _ => ("STOR", format!("{:.0}", gib(p.disk_used_mib)), format!("/{:.0} GI", gib(p.disk_total_mib)), p.disk_percent(), self.status("STOR")),
        };
        self.s.label(Left, x, y, 12.0, self.pal.white, name);
        self.s.label(Right, x + 104.0, y, 14.0, c, &value);
        self.s.label(Left, x + 109.0, y, 10.0, self.pal.cyan, &unit);
        self.s.rect(x, y + 5.0, 156.0, 3.0, self.pal.track);
        self.s.rect(x, y + 5.0, 1.56 * percent.clamp(0.0, 100.0), 3.0, c);
    }

    fn footer(&mut self, top: f32, y: f32) {
        self.rule(top, false);
        let rate = |r: u64| if r < 1_000_000 { (format!("{}", r / 1000), "KB/S") } else { (format!("{:.1}", r as f32 / 1e6), "MB/S") };
        for (x, name, r) in [(14.0, "RX", self.p.rx_bps), (132.0, "TX", self.p.tx_bps)] {
            let (value, unit) = rate(r);
            self.s.label(Left, x, y, 12.0, self.pal.white, name);
            self.s.label(Right, x + 66.0, y, 13.0, self.pal.green, &value);
            self.s.label(Left, x + 70.0, y, 10.0, self.pal.cyan, unit);
        }
        let min = self.p.uptime_min;
        let (d, h, m) = (min / 1440, min / 60 % 24, min % 60);
        let up = if d > 0 { format!("{d}D {h:02}H") } else { format!("{h:02}H{m:02}") };
        self.s.label(Left, 254.0, y, 12.0, self.pal.white, "UP");
        self.s.label(Right, 346.0, y, 13.0, self.pal.green, &up);
    }

    fn messages(&mut self, first: f32, step: f32, rows: usize) {
        let y = |row: usize| first + step * row as f32;
        let quiet = self.cfg.quiet && self.p.do_not_disturb;
        let shown: Vec<&Alert> = self.alerts.iter().filter(|a| !quiet || a.level == Level::Warning).collect();
        let held = self.alerts.len() - shown.len();
        let pal = &self.pal;
        if self.alerts.is_empty() {
            self.s.label(Left, 14.0, y(0), 12.0, pal.green, "ALL UNITS NORMAL");
            return;
        }
        // Held cautions are still counted: silence must not read as "normal".
        let rows = rows - usize::from(held > 0);
        let total: usize = shown.iter().map(|a| 1 + a.actions.len()).sum();
        let mut row = 0;
        for (i, a) in shown.iter().enumerate() {
            // An alert that does not fit whole keeps its title, if that fits.
            let room = rows - usize::from(total > rows);
            if row >= room {
                self.s.label(Left, 14.0, y(row), 12.0, pal.white, &format!("{} MORE", shown.len() - i));
                row += 1;
                break;
            }
            let c = if a.level == Level::Warning { pal.red } else { pal.amber };
            if !a.continues(i.checked_sub(1).map(|before| shown[before])) {
                self.s.underlined(14.0, y(row), 12.0, c, a.system);
            }
            let used = a.system.len() + 1;
            self.s.label(Left, 14.0 + used as f32 * ADVANCE * 12.0, y(row), 12.0, c, &clip(&a.message, 28 - used));
            row += 1;
            for act in a.actions.iter().take(room - row) {
                let dots = 25usize.saturating_sub(act.label.len() + act.value.len()).max(2);
                self.s.label(Left, 20.0, y(row), 12.0, pal.cyan, &format!("-{}{:.<dots$}{}", act.label, "", act.value));
                row += 1;
            }
        }
        if held > 0 {
            let s = if held == 1 { "" } else { "S" };
            self.s.label(Left, 14.0, y(row), 12.0, pal.white, &format!("{held} CAUTION{s} HELD"));
        }
    }

    fn memos(&mut self, first: f32, step: f32, rows: usize) {
        let (p, cfg) = (self.p, self.cfg);
        let Palette { green, cyan, amber, white, .. } = self.pal;
        let count = |on: bool, name: &str, n: u16| (on && n > 0).then(|| (format!("{name} {}", n.min(999)), cyan));
        let memo = |on: bool, name: &str, c: Rgba| on.then(|| (name.to_string(), c));
        let online = p.wifi || p.mobile;
        let memos: Vec<_> = [
            count(cfg.show_calls, "CALL", p.calls),
            count(cfg.show_messages, "MSG", p.messages),
            count(cfg.show_mail, "MAIL", p.mail),
            memo(!online && !p.airplane, "NO NETWORK", amber),
            memo(p.airplane, "AIRPLANE", green),
            memo(p.do_not_disturb, "DND", green),
            memo(p.saver, "BAT SAVER", green),
            memo(p.charging, "CHARGING", green),
            memo(p.plugged && !p.charging, "EXT PWR", green),
            memo(cfg.show_vpn && p.vpn, "VPN", green),
            memo(p.wifi, "WIFI", green),
            memo(p.mobile, "MOBILE", green),
            memo(p.bluetooth, "BLUETOOTH", green),
            p.alarm.filter(|_| cfg.show_alarm).map(|m| (format!("ALARM {:02}H{:02}", m / 60, m % 60), green)),
        ]
        .into_iter()
        .flatten()
        .collect();
        let room = rows - usize::from(memos.len() > rows);
        for (i, (text, c)) in memos.iter().take(room).enumerate() {
            self.s.label(Left, 256.0, first + step * i as f32, 12.0, *c, text);
        }
        if memos.len() > room {
            self.s.label(Left, 256.0, first + step * room as f32, 12.0, white, &format!("+{}", memos.len() - room));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alerts::VPN_LOST_MIN;

    const VIEW: PhoneView = PhoneView { width: 1080.0, top: 121.0, bottom: 2222.0 };

    fn scene(p: &Phone, cfg: &Config, v: PhoneView) -> (Scene, Vec<Alert>) {
        let mut m = PhoneMonitor::default();
        m.update(p, cfg);
        let alerts = m.update(p, cfg);
        let mut out = Scene::default();
        out.build_phone(p, &alerts, cfg, v);
        (out, alerts)
    }

    fn extreme() -> Phone {
        Phone {
            thermal: Some(230),
            bat_percent: 3,
            bat_healthy: false,
            bat_decidegrees: 999,
            mem_low: true,
            mem_used_mib: 24_500,
            mem_total_mib: 24_576,
            disk_used_mib: 1023 * 1024,
            disk_total_mib: 1024 * 1024,
            charging: true,
            bat_milliwatts: 240_000,
            saver: true,
            mobile: true,
            rx_bps: 999_900_000,
            tx_bps: 999_000,
            uptime_min: 999 * 1440,
            calls: 65535,
            messages: 65535,
            mail: 65535,
            do_not_disturb: true,
            signal: Some(-140),
            ..Phone::demo(Demo::Warning)
        }
    }

    fn configs() -> Vec<Config> {
        use Dial::*;
        let all = [Thermal, Clock, BatTemp, Battery, Memory, Storage, Signal];
        let mut out = vec![];
        for n in 0..=6 {
            for columns in [0, 2, 3, 4] {
                for parts in 0..8 {
                    let on = |bit: u8| parts & bit != 0;
                    let (size, quiet) = (if n % 2 == 0 { 1.0 } else { 0.6 }, n % 3 == 0);
                    let bars = [on(1), on(1) && n > 2, on(1), on(1)];
                    out.push(Config { dials: all[..n].to_vec(), columns, bars, messages: on(2), footer: on(4), size, quiet, weight: 1.6, ..Config::default() });
                }
            }
        }
        out
    }

    #[test]
    fn layout_stays_in_its_area_and_text_never_overlaps() {
        let views = [
            VIEW,
            PhoneView { bottom: 1340.0, ..VIEW },
            PhoneView { bottom: 640.0, ..VIEW },
            PhoneView { width: 2354.0, top: 60.0, bottom: 1000.0 },
        ];
        for p in [Phone::demo(Demo::Normal), Phone::demo(Demo::Caution), Phone::demo(Demo::Warning), extreme(), Phone::default()] {
            for cfg in configs() {
                for v in views {
                    check(&p, &cfg, v);
                }
            }
        }
    }

    fn check(p: &Phone, cfg: &Config, v: PhoneView) {
        let (s, _) = scene(p, cfg, v);
        assert!(s.indices.iter().all(|&i| usize::from(i) < s.vertices.len()));
        let ok = |x: f32, y: f32| (0.0..=v.width).contains(&x) && (v.top - 1.0..=v.bottom + 1.0).contains(&y);
        assert!(s.vertices.iter().all(|q| ok(q.x, q.y)), "{cfg:?} {v:?}");
        let boxes: Vec<_> = s
            .runs
            .iter()
            .map(|r| {
                let t = &s.text[r.offset as usize..(r.offset + r.len) as usize];
                (t, r.x, r.x + t.chars().count() as f32 * ADVANCE * r.size, r.y - 0.7 * r.size, r.y)
            })
            .collect();
        for (i, a) in boxes.iter().enumerate() {
            assert!(ok(a.1, a.3) && ok(a.2, a.4), "{} leaves the area: {cfg:?} {v:?}", a.0);
            for b in &boxes[i + 1..] {
                let hit = a.1 < b.2 - 0.5 && b.1 < a.2 - 0.5 && a.3 < b.4 && b.3 < a.4;
                assert!(!hit, "{:?} overlaps {:?}: {cfg:?} {v:?}", a.0, b.0);
            }
        }
    }

    #[test]
    fn the_display_fills_the_height_it_is_given() {
        for bottom in [1400.0, 1800.0, 2222.0] {
            let v = PhoneView { bottom, ..VIEW };
            let (s, _) = scene(&Phone::demo(Demo::Normal), &Config::default(), v);
            let lowest = s.runs.iter().map(|r| r.y).fold(0.0, f32::max);
            assert!(bottom - lowest < 60.0, "{lowest} of {bottom}");
        }
    }

    #[test]
    fn dials_grow_when_there_is_room() {
        let c = Config::default();
        assert_eq!(c.plan(700.0).columns, 2);
        assert_eq!(c.plan(400.0).columns, 4);
        assert_eq!(Config { columns: 3, ..c }.plan(700.0).columns, 3);
    }

    #[test]
    fn demos_raise_what_they_promise() {
        let level = |k| scene(&Phone::demo(k), &Config::default(), VIEW).1.first().map(|a| a.level);
        assert_eq!(level(Demo::Normal), None);
        assert_eq!(level(Demo::Caution), Some(Level::Caution));
        assert_eq!(level(Demo::Warning), Some(Level::Warning));
    }

    #[test]
    fn plugging_in_clears_the_low_battery() {
        let (mut m, c) = (PhoneMonitor::default(), Config::default());
        let mut p = Phone { bat_percent: 4, ..Phone::demo(Demo::Normal) };
        assert_eq!(m.update(&p, &c)[0].message, "BAT EMERGENCY");
        p.plugged = true;
        assert!(m.update(&p, &c).is_empty());
    }

    #[test]
    fn limits_follow_the_settings() {
        let p = Phone { bat_percent: 25, ..Phone::demo(Demo::Normal) };
        assert!(PhoneMonitor::default().update(&p, &Config::default()).is_empty());
        let c = Config { bat_low: 30.0, ..Config::default() };
        assert_eq!(PhoneMonitor::default().update(&p, &c)[0].message, "BAT LO LEVEL");
    }

    #[test]
    fn a_lost_vpn_is_reported_for_a_while() {
        let (mut m, c) = (PhoneMonitor::default(), Config::default());
        let mut p = Phone { vpn: false, uptime_min: 100, ..Phone::demo(Demo::Normal) };
        for _ in 0..5 {
            assert!(m.update(&p, &c).is_empty(), "never had one");
        }
        p.vpn = true;
        assert!(m.update(&p, &c).is_empty());
        p.vpn = false;
        assert!(m.update(&p, &c).is_empty(), "may be a network change");
        assert_eq!(m.update(&p, &c)[0].message, "VPN LOST");
        p.uptime_min += VPN_LOST_MIN - 1;
        assert_eq!(m.update(&p, &c).len(), 1);
        p.uptime_min += 1;
        assert!(m.update(&p, &c).is_empty());
    }

    #[test]
    fn held_cautions_are_counted_and_warnings_still_show() {
        let text = |p: &Phone| scene(p, &Config::default(), VIEW).0.text;
        let quiet = |k| Phone { do_not_disturb: true, ..Phone::demo(k) };
        let t = text(&quiet(Demo::Caution));
        assert!(t.contains("2 CAUTIONS HELD") && !t.contains("BAT LO LEVEL") && !t.contains("NORMAL"));
        assert!(text(&quiet(Demo::Warning)).contains("OVERHEAT"));
        assert!(text(&Phone::demo(Demo::Caution)).contains("BAT LO LEVEL"));
    }
}
