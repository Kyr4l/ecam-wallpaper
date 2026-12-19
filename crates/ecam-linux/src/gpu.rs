//! Graphics cards: any number, from any of the three makers, each read through
//! its own driver. Intel and AMD tell everything in sysfs; NVIDIA only through
//! its library, which costs memory and is therefore optional.

use crate::nvml::Nvml;
use crate::source::{Source, entries, file_name, text};
use ecam_core::Gpu;
use std::path::Path;

/// How long to leave an idle card alone, in seconds. Reading one can restart
/// the timer that puts it to sleep, which is 5 s for AMD.
const REST: f32 = 15.0;

/// A file, and what to divide its number by.
type Scaled = (Source, f64);

pub struct GpuDev {
    vendor: &'static str,
    /// Vendor and device number, as in pci.ids.
    id: [String; 2],
    discrete: bool,
    status: Option<Source>,
    /// The kernel may power the card down when nobody uses it.
    can_sleep: bool,
    rest: f32,
    /// Seconds since the card was last read.
    since: f32,
    last: Gpu,

    /// Busy share in percent (AMD).
    busy: Option<Source>,
    /// Milliseconds spent asleep (Intel), and the previous value.
    idle: Option<Source>,
    idle_ms: Option<f64>,
    temp: Option<Source>,
    clock: Option<Scaled>,
    fan: Option<Source>,

    /// Set for NVIDIA when the driver keeps the card powered anyway, so that
    /// reading it cannot stop it from sleeping.
    bus_id: Option<String>,
    nvml: Option<Nvml>,
}

/// Discrete cards first, otherwise in the order of their slots.
pub fn find_gpus() -> Vec<GpuDev> {
    let mut found: Vec<_> = entries("/sys/bus/pci/devices").iter().filter_map(|d| GpuDev::open(d)).collect();
    found.sort_by_key(|g| !g.discrete);
    found
}

/// What the GPUs are called, in the same order. Searches a large file, so this
/// is only for the settings page.
pub fn gpu_names() -> Vec<String> {
    let ids = ["/usr/share/hwdata/pci.ids", "/usr/share/misc/pci.ids", "/usr/share/pci.ids"];
    let ids = ids.iter().find_map(text).unwrap_or_default();
    find_gpus().iter().map(|g| model(&ids, g.vendor, &g.id)).collect()
}

fn model(ids: &str, vendor: &str, [maker, device]: &[String; 2]) -> String {
    let vendor = match vendor {
        "INTEL" => "Intel",
        v => v,
    };
    let entry = |l: &str| l.strip_prefix('\t').and_then(|l| l.strip_prefix(device.as_str())).map(|l| l.trim().to_owned());
    let name = ids
        .lines()
        .skip_while(|l| !l.starts_with(maker.as_str()) || maker.is_empty())
        .skip(1)
        .take_while(|l| l.starts_with('\t') || l.starts_with('#'))
        .find_map(entry);
    // The name people know is in brackets, after the chip's: "TU117M [GeForce ...]".
    let known = name.as_deref().map(|n| n.rsplit_once('[').map_or(n, |(_, n)| n.trim_end_matches(']')));
    known.map_or(format!("{vendor} GPU"), |n| format!("{vendor} {n}"))
}

impl GpuDev {
    fn open(dir: &Path) -> Option<Self> {
        if !text(dir.join("class"))?.starts_with("0x03") {
            return None;
        }
        let slot = file_name(dir);
        let source = |file: &str| Source::open(dir.join(file));
        let sub = |name: &str, start: &str| entries(&dir.join(name).to_string_lossy()).into_iter().find(|p| file_name(p).starts_with(start));
        let hwmon = sub("hwmon", "hwmon");
        let sensor = |file: &str| Source::open(hwmon.as_ref()?.join(file));
        let card = sub("drm", "card");
        let drm = |file: &str| Source::open(card.as_ref()?.join(file));

        let (vendor, discrete) = match text(dir.join("vendor"))?.as_str() {
            // Built-in Intel graphics always sit in this slot.
            "0x8086" => ("INTEL", !slot.ends_with(":00:02.0")),
            // Only the ones inside a CPU report the voltage of its north bridge.
            "0x1002" => ("AMD", sensor("in1_input").is_none()),
            "0x10de" => ("NVIDIA", true),
            _ => return None,
        };
        let always_on = stays_powered(&text(format!("/proc/driver/nvidia/gpus/{slot}/power")).unwrap_or_default());
        let mhz = |s: Option<Source>, unit: f64| s.map(|s| (s, unit));
        Some(Self {
            vendor,
            id: ["vendor", "device"].map(|f| text(dir.join(f)).unwrap_or_default().trim_start_matches("0x").to_owned()),
            discrete,
            status: source("power/runtime_status"),
            can_sleep: discrete && text(dir.join("power/control")).as_deref() == Some("auto"),
            rest: 0.0,
            since: 0.0,
            last: Gpu::default(),
            busy: source("gpu_busy_percent"),
            // The i915 driver, then its successor xe.
            idle: drm("gt/gt0/rc6_residency_ms").or_else(|| source("tile0/gt0/gtidle/idle_residency_ms")),
            idle_ms: None,
            temp: sensor("temp1_input").or_else(|| sensor("temp2_input")),
            clock: mhz(drm("gt_act_freq_mhz"), 1.0)
                .or_else(|| mhz(source("tile0/gt0/freq0/act_freq"), 1.0))
                .or_else(|| mhz(sensor("freq1_input"), 1e6)),
            fan: sensor("fan1_input"),
            bus_id: always_on.then(|| slot.to_owned()),
            nvml: None,
        })
    }

    /// `library` allows NVIDIA's library; `dt` is the time since the last call.
    pub fn read(&mut self, library: bool, dt: f32) -> Gpu {
        let mut now = Gpu { vendor: self.vendor, discrete: self.discrete, ..Gpu::default() };
        let mut buf = [0; 32];
        // Without power management a card is always on.
        now.on = self.status.as_ref().and_then(|s| s.read(&mut buf)).is_none_or(|s| matches!(s.trim(), "active" | "unsupported"));
        if !now.on {
            // Let go of the driver, or the card could not power down.
            (self.nvml, self.idle_ms, self.rest, self.since) = (None, None, 0.0, 0.0);
            return now;
        }
        if library && self.nvml.is_none() && self.bus_id.is_some() {
            // The library was only now allowed.
            self.rest = 0.0;
        }
        self.rest -= dt;
        self.since += dt;
        if self.rest > 0.0 {
            return self.last;
        }

        let since = std::mem::take(&mut self.since);
        let idle = self.idle.as_ref().and_then(Source::number);
        now.load = self.busy.as_ref().and_then(Source::number).map(|v| v as f32).or_else(|| awake(self.idle_ms?, idle?, since));
        self.idle_ms = idle;
        now.temp = self.temp.as_ref().and_then(Source::celsius);
        now.mhz = self.clock.as_ref().and_then(|(s, unit)| Some((s.number()? / unit) as u32));
        now.fan = self.fan.as_ref().and_then(Source::number).map(|v| v as u32);

        if !library {
            self.nvml = None;
        } else if let (None, Some(id)) = (&self.nvml, &self.bus_id) {
            self.nvml = Nvml::open(id);
            if self.nvml.is_none() {
                // Do not retry a missing or broken driver on every sample.
                self.bus_id = None;
            }
        }
        if let Some(n) = &self.nvml {
            (now.load, now.temp, now.mhz) = (n.load(), n.temp(), n.mhz());
        }
        // The first reading of an idle counter gives no load yet.
        let unused = now.load.map_or(idle.is_none(), |l| l < 1.0);
        if self.can_sleep && self.nvml.is_none() && unused {
            self.rest = REST;
        }
        self.last = now;
        now
    }
}

/// Whether NVIDIA's driver never powers the card down, from its `power` file.
/// Laptops may say "Enabled"; desktop cards say "Not supported".
fn stays_powered(power: &str) -> bool {
    let status = power.lines().find_map(|l| l.strip_prefix("Runtime D3 status:"));
    status.is_some_and(|s| s.contains("Disabled") || s.contains("Not supported"))
}

/// Share of the time, in percent, that the GPU was not asleep. Intel's exact
/// load counters need root; this is what everyone may read.
fn awake(before_ms: f64, now_ms: f64, dt: f32) -> Option<f32> {
    let slept = now_ms - before_ms;
    (dt > 0.1 && slept >= 0.0).then(|| (100.0 - slept as f32 / dt / 10.0).clamp(0.0, 100.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    /// Builds a fake PCI device from paths and contents.
    fn device(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ecam-gpu-{}", std::process::id())).join(name);
        for (path, value) in files {
            let file = dir.join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, value).unwrap();
        }
        dir
    }

    #[test]
    fn reads_an_amd_card_and_lets_it_sleep() {
        let dir = device(
            "0000:03:00.0",
            &[
                ("class", "0x030000"),
                ("vendor", "0x1002"),
                ("power/control", "auto"),
                ("power/runtime_status", "active\n"),
                ("gpu_busy_percent", "37\n"),
                ("hwmon/hwmon3/temp1_input", "61000"),
                ("hwmon/hwmon3/freq1_input", "2250000000"),
                ("hwmon/hwmon3/fan1_input", "1450"),
            ],
        );
        let mut g = GpuDev::open(&dir).unwrap();
        let want = Gpu { vendor: "AMD", discrete: true, on: true, load: Some(37.0), temp: Some(61.0), mhz: Some(2250), fan: Some(1450) };
        assert_eq!(g.read(false, 2.0), want);
        // Once idle it is left alone for a while, whatever the file says.
        fs::write(dir.join("gpu_busy_percent"), "0").unwrap();
        assert_eq!(g.read(false, 2.0).load, Some(0.0));
        fs::write(dir.join("gpu_busy_percent"), "50").unwrap();
        assert_eq!(g.read(false, 2.0).load, Some(0.0));
        assert_eq!(g.read(false, REST).load, Some(50.0));
        fs::write(dir.join("power/runtime_status"), "suspended").unwrap();
        assert_eq!(g.read(false, 2.0), Gpu { vendor: "AMD", discrete: true, ..Gpu::default() });
    }

    #[test]
    fn tells_built_in_graphics_from_cards() {
        let amd = device("0000:07:00.0", &[("class", "0x030000"), ("vendor", "0x1002"), ("hwmon/hwmon1/in1_input", "900")]);
        let intel = device("0000:00:02.0", &[("class", "0x030000"), ("vendor", "0x8086"), ("tile0/gt0/freq0/act_freq", "1200")]);
        let arc = device("0000:04:00.0", &[("class", "0x038000"), ("vendor", "0x8086")]);
        let sound = device("0000:04:00.1", &[("class", "0x040300"), ("vendor", "0x8086")]);
        let kind = |d: &Path| GpuDev::open(d).map(|g| g.discrete);
        assert_eq!([&amd, &intel, &arc, &sound].map(|d| kind(d)), [Some(false), Some(false), Some(true), None]);
        assert_eq!(GpuDev::open(&intel).unwrap().read(false, 2.0).mhz, Some(1200));
    }

    #[test]
    fn an_intel_card_is_seen_waking_up_after_a_rest() {
        let files = [("class", "0x030000"), ("vendor", "0x8086"), ("power/control", "auto"), ("tile0/gt0/gtidle/idle_residency_ms", "1000")];
        let dir = device("0000:05:00.0", &files);
        let slept = |ms: &str| fs::write(dir.join(files[3].0), ms).unwrap();
        let mut g = GpuDev::open(&dir).unwrap();
        assert_eq!(g.read(false, 2.0).load, None);
        slept("3000");
        assert_eq!(g.read(false, 2.0).load, Some(0.0));
        // Half of the next 16 s; it must not be measured against the last 2 s.
        slept("11000");
        assert_eq!(g.read(false, 14.0).load, Some(0.0), "still resting");
        assert_eq!(g.read(false, 2.0).load, Some(50.0));
    }

    #[test]
    fn names_a_gpu_as_people_know_it() {
        let ids = "# list\n1002  AMD\n\t1f95  Wrong\n10de  NVIDIA Corporation\n\t1f94  Other\n\t1f95  TU117M [GeForce GTX 1650 Ti Mobile]\n\t\t1028 097d  Laptop\n8086  Intel Corporation\n\t1234  Plain name\n";
        let name = |v, a: &str, b: &str| model(ids, v, &[a.into(), b.into()]);
        assert_eq!(name("NVIDIA", "10de", "1f95"), "NVIDIA GeForce GTX 1650 Ti Mobile");
        assert_eq!(name("INTEL", "8086", "1234"), "Intel Plain name");
        assert_eq!(name("INTEL", "8086", "ffff"), "Intel GPU");
        assert_eq!(name("AMD", "", ""), "AMD GPU");
    }

    #[test]
    fn knows_when_nvidia_cards_may_sleep() {
        let says = |s: &str| stays_powered(&format!("Runtime D3 status:          {s}\nVideo Memory:               Active\n"));
        assert!(says("Disabled by default") && says("Not supported"));
        assert!(!says("Enabled (fine-grained)") && !says("?") && !stays_powered(""));
    }

    #[test]
    fn intel_load_is_time_awake() {
        assert_eq!(awake(1000.0, 2500.0, 2.0), Some(25.0));
        assert_eq!(awake(1000.0, 3010.0, 2.0), Some(0.0));
        assert_eq!(awake(1000.0, 10.0, 2.0), None, "the counter started again");
    }
}
