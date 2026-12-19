//! Decides what to report. Every condition has separate set and clear points
//! and must hold for a few samples, so messages do not flicker.

use crate::config::Config;
use crate::snapshot::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Caution,
    Warning,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    System,
    Elec,
    Engine,
    Storage,
}

/// A blue line, which goes away once it is done, as on the A320. Display only for now; `kind` lets a front end act on it later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Action {
    pub kind: ActionKind,
    pub label: &'static str,
    pub value: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    Manual,
    PowerSaver,
    RestartUnit,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Alert {
    pub level: Level,
    pub system: &'static str,
    pub message: String,
    pub actions: Vec<Action>,
    pub page: Page,
}

const SAVER: Action = Action { kind: ActionKind::PowerSaver, label: "PROFILE", value: "PWR SAVER" };

pub(crate) const fn manual(label: &'static str, value: &'static str) -> Action {
    Action { kind: ActionKind::Manual, label, value }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Latch {
    on: bool,
    count: u8,
}

impl Latch {
    /// Turns on after `need` consecutive samples of `set`, off on `clear`.
    fn step(&mut self, set: bool, clear: bool, need: u8) -> bool {
        self.count = if set { self.count.saturating_add(1) } else { 0 };
        if self.count >= need {
            self.on = true;
        } else if clear {
            self.on = false;
        }
        self.on
    }

    /// The next step looks at the same reading again, so it must not count twice.
    fn again(&mut self) {
        self.count = self.count.saturating_sub(1);
    }

    /// For values where higher is worse.
    pub(crate) fn above(&mut self, v: f32, set: f32, clear: f32, need: u8) -> bool {
        self.step(v >= set, v < clear, need)
    }

    /// For values where lower is worse.
    pub(crate) fn below(&mut self, v: f32, set: f32, clear: f32, need: u8) -> bool {
        self.step(v <= set, v > clear, need)
    }
}

/// A dropped VPN is reported for this long, then taken as intended.
pub(crate) const VPN_LOST_MIN: u32 = 10;

#[derive(Default)]
pub(crate) struct VpnWatch {
    off: Latch,
    seen: bool,
    /// Uptime in minutes when the VPN went away.
    since: Option<u32>,
}

impl VpnWatch {
    pub(crate) fn lost(&mut self, up: bool, uptime_min: u32) -> bool {
        // Two samples, so that a switch between networks is not a loss.
        let off = self.off.step(!up, up, 2);
        if up {
            (self.seen, self.since) = (true, None);
        } else if off && std::mem::take(&mut self.seen) {
            self.since = Some(uptime_min);
        }
        self.since.is_some_and(|t| uptime_min.saturating_sub(t) < VPN_LOST_MIN)
    }
}

#[derive(Default)]
pub struct Monitor {
    cpu_hot: Latch,
    gpu_hot: Vec<Latch>,
    nvme_hot: Latch,
    bat_low: Latch,
    bat_critical: Latch,
    mem_high: Latch,
    mem_critical: Latch,
    mem_stall: Latch,
    fans: Vec<Latch>,
    disks: Vec<(String, Latch, Latch)>,
    offline: Latch,
    vpn: VpnWatch,
}

impl Alert {
    /// Whether this one goes under the title of the one before, as on the A320.
    pub(crate) fn continues(&self, before: Option<&Alert>) -> bool {
        before.is_some_and(|b| (b.system, b.level) == (self.system, self.level))
    }
}

impl Monitor {
    /// To be called before an update that brings no new reading, only other
    /// facts or settings: alerts wait for several readings, not for several calls.
    pub fn again(&mut self) {
        let one = [
            &mut self.cpu_hot, &mut self.nvme_hot, &mut self.bat_low, &mut self.bat_critical, &mut self.mem_high,
            &mut self.mem_critical, &mut self.mem_stall, &mut self.offline, &mut self.vpn.off,
        ];
        let disks = self.disks.iter_mut().flat_map(|(_, low, full)| [low, full]);
        one.into_iter().chain(&mut self.gpu_hot).chain(&mut self.fans).chain(disks).for_each(Latch::again);
    }

    /// Returns the active alerts, warnings first.
    pub fn update(&mut self, s: &Snapshot, cfg: &Config) -> Vec<Alert> {
        let mut out = Vec::new();
        let mut push = |level, system, message: String, actions: &[Action], page| {
            out.push(Alert { level, system, message, actions: actions.to_vec(), page });
        };
        use Level::*;

        // Nothing to do where it is on already, or where there are no profiles.
        let can_save = !matches!(s.profile, None | Some(Profile::Saver));

        let limit = if s.cpu_temp_limit > 0.0 { s.cpu_temp_limit } else { 100.0 };
        let cpu = s.cpu_temp.unwrap_or(0.0);
        if self.cpu_hot.above(cpu, limit - cfg.cpu_margin as f32, limit - cfg.cpu_margin as f32 - 5.0, 3) && cfg.alert_cpu {
            let todo = &[SAVER, manual("CPU LOAD", "REDUCE")];
            push(Warning, "CPU", "OVERHEAT".into(), &todo[usize::from(!can_save)..], Page::Engine);
        }

        self.gpu_hot.resize(s.gpus.len(), Latch::default());
        for (i, (latch, g)) in self.gpu_hot.iter_mut().zip(&s.gpus).enumerate() {
            let hot = latch.above(g.temp.unwrap_or(0.0), cfg.gpu_hot as f32, cfg.gpu_hot as f32 - 5.0, 3);
            if hot && cfg.alert_gpu {
                let which = if s.gpus.len() > 1 { s.gpu_name(i) + " " } else { String::new() };
                push(Warning, "GPU", which + "OVERHEAT", &[manual("GPU LOAD", "REDUCE")], Page::Engine);
            }
        }

        // A stopped fan is normal on a cool machine, and a fault on a hot one.
        self.fans.resize(s.fans.len(), Latch::default());
        for (i, (latch, &rpm)) in self.fans.iter_mut().zip(&s.fans).enumerate() {
            // See `Snapshot::gpu_fan`.
            let card = s.gpus.first().filter(|g| i == 1 && s.fans.len() == 2 && g.discrete && g.fan.is_none());
            let heat = card.and_then(|g| g.temp).unwrap_or(cpu);
            if latch.step(rpm == Some(0) && heat >= 85.0, rpm != Some(0) || heat < 70.0, 8) && cfg.alert_fans {
                push(Caution, "COOLING", format!("FAN {} FAULT", i + 1), &[manual("AIR INLET", "CHECK")], Page::Engine);
            }
        }

        if let Some(b) = s.battery.filter(|_| cfg.alert_battery) {
            // Plugging in clears both at once.
            let level = if s.on_battery() { f32::from(b.percent) } else { 100.0 };
            let critical = self.bat_critical.below(level, cfg.battery_critical as f32, cfg.battery_critical as f32 + 3.0, 1);
            let low = self.bat_low.below(level, cfg.battery_low as f32, cfg.battery_low as f32 + 3.0, 1);
            let todo = &[manual("EXT PWR", "CONNECT"), SAVER][..1 + usize::from(can_save)];
            if critical {
                push(Warning, "ELEC", "BAT EMERGENCY".into(), todo, Page::Elec);
            } else if low {
                push(Caution, "ELEC", "BAT LO LEVEL".into(), todo, Page::Elec);
            }
        }

        let mem = s.mem_percent();
        let limit = cfg.memory_high as f32;
        let critical = self.mem_critical.above(mem, 96.0, 93.0, 2) && cfg.alert_memory;
        let high = self.mem_high.above(mem, limit, limit - 4.0, 3) && cfg.alert_memory;
        if critical {
            push(Warning, "MEM", "EXHAUSTED".into(), &[manual("APPS", "CLOSE")], Page::System);
        } else if high {
            push(Caution, "MEM", "HI USAGE".into(), &[manual("APPS", "CLOSE")], Page::System);
        }
        let stall = s.pressure.map_or(0.0, |p| p[2]);
        if self.mem_stall.above(stall, cfg.stall_high as f32, cfg.stall_high as f32 / 2.0, 2) && !critical && cfg.alert_memory {
            push(Caution, "MEM", "HI PRESS".into(), &[], Page::System);
        }

        self.disks.retain(|(name, ..)| s.disks.iter().any(|d| d.name == *name));
        for d in &s.disks {
            if !self.disks.iter().any(|(n, ..)| *n == d.name) {
                self.disks.push((d.name.clone(), Latch::default(), Latch::default()));
            }
            let Some((_, low, full)) = self.disks.iter_mut().find(|(n, ..)| *n == d.name) else { continue };
            let full = full.above(d.percent, 98.0, 96.0, 1);
            let low = low.above(d.percent, cfg.storage_high as f32, cfg.storage_high as f32 - 2.0, 1);
            if !cfg.alert_storage {
                continue;
            }
            let todo = &[manual("FILES", "CLEAN UP")];
            if full {
                push(Warning, "STOR", format!("{} FULL", d.name), todo, Page::Storage);
            } else if low {
                push(Caution, "STOR", format!("{} LO SPACE", d.name), todo, Page::Storage);
            }
        }
        if self.nvme_hot.above(s.nvme_temp.unwrap_or(0.0), cfg.nvme_hot as f32, cfg.nvme_hot as f32 - 8.0, 2) && cfg.alert_storage {
            push(Caution, "STOR", "NVME HI TEMP".into(), &[], Page::Storage);
        }

        let offline = !s.nets.is_empty() && s.nets.iter().all(|n| !n.up);
        if self.offline.step(offline, !offline, 3) && cfg.alert_network {
            push(Caution, "NET", "NO NETWORK".into(), &[], Page::System);
        } else if self.vpn.lost(s.vpn, s.uptime_min) && cfg.alert_vpn {
            push(Caution, "NET", "VPN LOST".into(), &[manual("VPN", "RECONNECT")], Page::System);
        }

        for unit in s.failed_units.iter().filter(|u| cfg.alert_services && !cfg.ignores_unit(u)) {
            let restart = Action { kind: ActionKind::RestartUnit, label: "UNIT", value: "RESTART" };
            push(Caution, "SVC", format!("{} FAULT", unit.to_uppercase()), &[restart], Page::System);
        }

        // Stable: within a level, the order above is the priority.
        out.sort_by_key(|a| std::cmp::Reverse(a.level));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::{self, Demo};

    fn base() -> Snapshot {
        demo::snapshot(Demo::Normal)
    }

    fn has(alerts: &[Alert], text: &str) -> bool {
        alerts.iter().any(|a| format!("{} {}", a.system, a.message) == text)
    }

    #[test]
    fn healthy_system_reports_nothing() {
        let mut m = Monitor::default();
        for _ in 0..20 {
            assert_eq!(m.update(&base(), &Config::default()), vec![]);
        }
    }

    #[test]
    fn overheat_needs_three_samples_and_has_hysteresis() {
        let (mut m, mut s) = (Monitor::default(), base());
        s.cpu_temp = Some(97.0);
        assert!(!has(&m.update(&s, &Config::default()), "CPU OVERHEAT"));
        assert!(!has(&m.update(&s, &Config::default()), "CPU OVERHEAT"));
        assert!(has(&m.update(&s, &Config::default()), "CPU OVERHEAT"));
        s.cpu_temp = Some(92.0);
        assert!(has(&m.update(&s, &Config::default()), "CPU OVERHEAT"));
        s.cpu_temp = Some(89.0);
        assert!(!has(&m.update(&s, &Config::default()), "CPU OVERHEAT"));
    }

    #[test]
    fn looking_again_confirms_nothing() {
        let (mut m, mut s, c) = (Monitor::default(), base(), Config::default());
        s.cpu_temp = Some(97.0);
        m.update(&s, &c);
        for _ in 0..20 {
            m.again();
            assert!(m.update(&s, &c).is_empty());
        }
        m.update(&s, &c);
        assert!(has(&m.update(&s, &c), "CPU OVERHEAT"));
        m.again();
        assert!(has(&m.update(&s, &c), "CPU OVERHEAT"), "and takes nothing back");
    }

    #[test]
    fn a_brief_spike_is_ignored() {
        let (mut m, mut s) = (Monitor::default(), base());
        for i in 0..20 {
            s.cpu_temp = Some(if i % 3 == 2 { 60.0 } else { 99.0 });
            assert!(!has(&m.update(&s, &Config::default()), "CPU OVERHEAT"));
        }
    }

    #[test]
    fn stopped_fan_is_a_fault_only_when_hot() {
        let (mut m, mut s) = (Monitor::default(), base());
        s.fans = vec![Some(0), Some(0)];
        for _ in 0..20 {
            assert!(m.update(&s, &Config::default()).is_empty());
        }
        s.cpu_temp = Some(88.0);
        for _ in 0..7 {
            m.update(&s, &Config::default());
        }
        assert!(has(&m.update(&s, &Config::default()), "COOLING FAN 1 FAULT"));
        s.fans = vec![Some(2000), Some(2000)];
        assert!(m.update(&s, &Config::default()).is_empty());
    }

    #[test]
    fn a_fan_that_never_told_a_speed_is_no_fault() {
        let (mut m, mut s) = (Monitor::default(), base());
        s.fans = vec![None, None];
        s.cpu_temp = Some(90.0);
        for _ in 0..20 {
            assert!(!m.update(&s, &Config::default()).iter().any(|a| a.system == "COOLING"));
        }
    }

    #[test]
    fn battery_escalates_and_clears_when_plugged_in() {
        let (mut m, mut s) = (Monitor::default(), base());
        let set = |s: &mut Snapshot, percent, charge| {
            let b = s.battery.as_mut().unwrap();
            (b.percent, b.charge) = (percent, charge);
        };
        set(&mut s, 14, Charge::Discharging);
        assert!(has(&m.update(&s, &Config::default()), "ELEC BAT LO LEVEL"));
        set(&mut s, 4, Charge::Discharging);
        let a = m.update(&s, &Config::default());
        assert!(has(&a, "ELEC BAT EMERGENCY") && a.len() == 1);
        assert_eq!(a[0].level, Level::Warning);
        set(&mut s, 4, Charge::Charging);
        assert!(m.update(&s, &Config::default()).is_empty());
    }

    #[test]
    fn what_is_done_is_not_asked_for() {
        let (mut m, mut s) = (Monitor::default(), base());
        s.cpu_temp = Some(99.0);
        let b = s.battery.as_mut().unwrap();
        (b.percent, b.charge) = (14, Charge::Discharging);
        for _ in 0..3 {
            m.update(&s, &Config::default());
        }
        for (profile, asked) in [(Some(Profile::Balanced), 2), (Some(Profile::Saver), 0), (None, 0)] {
            s.profile = profile;
            let alerts = m.update(&s, &Config::default());
            assert!(alerts.len() == 2 && alerts.iter().all(|a| !a.actions.is_empty()));
            assert_eq!(alerts.iter().filter(|a| a.actions.contains(&SAVER)).count(), asked);
        }
    }

    #[test]
    fn warnings_come_before_cautions() {
        let (mut m, mut s) = (Monitor::default(), base());
        s.failed_units = vec!["cups.service".into()];
        s.disks[0].percent = 99.0;
        let a = m.update(&s, &Config::default());
        assert_eq!(a[0].level, Level::Warning);
        assert!(has(&a, "SVC CUPS.SERVICE FAULT"));
    }

    #[test]
    fn unplugged_disk_drops_its_alert() {
        let (mut m, mut s) = (Monitor::default(), base());
        s.disks[1].percent = 95.0;
        assert_eq!(m.update(&s, &Config::default()).len(), 1);
        s.disks.pop();
        assert!(m.update(&s, &Config::default()).is_empty());
        assert_eq!(m.disks.len(), 1);
    }

    #[test]
    fn limits_and_switches_follow_the_settings() {
        let mut s = base();
        s.battery.as_mut().unwrap().percent = 25;
        s.failed_units = vec!["cups.service".into()];
        let names = |c: Config| Monitor::default().update(&s, &c).into_iter().map(|a| a.system).collect::<Vec<_>>();
        assert_eq!(names(Config::default()), ["SVC"]);
        assert_eq!(names(Config { battery_low: 30, ..Config::default() }), ["ELEC", "SVC"]);
        assert_eq!(names(Config { battery_low: 30, alert_battery: false, ignored_units: "cups".into(), ..Config::default() }), [""; 0]);
    }

    #[test]
    fn a_lost_vpn_is_reported_for_a_while() {
        let (mut m, mut s) = (Monitor::default(), base());
        assert!(m.update(&s, &Config::default()).is_empty());
        s.vpn = false;
        assert!(m.update(&s, &Config::default()).is_empty());
        assert!(has(&m.update(&s, &Config::default()), "NET VPN LOST"));
        s.uptime_min += VPN_LOST_MIN;
        assert!(m.update(&s, &Config::default()).is_empty());
    }

    #[test]
    fn each_gpu_is_watched_by_itself() {
        let (mut m, mut s) = (Monitor::default(), base());
        s.gpus[1].temp = Some(95.0);
        (0..2).for_each(|_| assert!(m.update(&s, &Config::default()).is_empty()));
        assert!(has(&m.update(&s, &Config::default()), "GPU INTEL OVERHEAT"));
        s.gpus.remove(0);
        s.gpus[0].temp = Some(50.0);
        assert!(m.update(&s, &Config::default()).is_empty());
    }
}
