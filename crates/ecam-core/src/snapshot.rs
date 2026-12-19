//! One reading of the system. `None` always means "not available here".

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub cpu_load: f32,
    pub cpu_temp: Option<f32>,
    /// Temperature at which the CPU throttles, as reported by the hardware.
    pub cpu_temp_limit: f32,
    pub cpu_mhz: Option<u32>,
    pub cpu_max_mhz: Option<u32>,
    pub cores: Vec<Core>,
    pub throttling: bool,
    /// Discrete cards first.
    pub gpus: Vec<Gpu>,
    /// `None` for a fan that has never told a speed: some drivers always say 0.
    pub fans: Vec<Option<u32>>,
    /// The speed is what a fan controller asks for, and the same for all fans.
    pub fans_set: bool,
    /// Where the scale of each fan ends.
    pub fan_scales: Vec<u32>,
    pub mem_used_kib: u64,
    pub mem_total_kib: u64,
    pub swap_used_kib: u64,
    pub swap_total_kib: u64,
    pub zram: Option<Zram>,
    pub battery: Option<Battery>,
    pub ac_online: Option<bool>,
    pub backlight: Option<u8>,
    pub disks: Vec<Disk>,
    /// Share of the last 60 s in which work stalled: CPU, IO, memory.
    pub pressure: Option<[f32; 3]>,
    pub nets: Vec<Net>,
    pub rx_bps: u64,
    pub tx_bps: u64,
    pub nvme_temp: Option<f32>,
    pub pch_temp: Option<f32>,
    pub bluetooth: bool,
    pub profile: Option<Profile>,
    pub failed_units: Vec<String>,
    pub uptime_min: u32,
    pub clock: (u8, u8),
    /// Only for a screen that shows them: it is drawn anew every second.
    pub seconds: Option<u8>,
    /// Day of the week from Sunday, day of the month, month from 0.
    pub date: (u8, u8, u8),
    /// A tunnel interface is up.
    pub vpn: bool,
    pub notices: Notices,
}

/// A physical core with the one or two threads that share it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Core {
    /// As the system counts them, which may leave numbers out.
    pub id: u16,
    /// AMD does not tell the temperature of each core.
    pub temp: Option<f32>,
    pub threads: [Option<Thread>; 2],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Thread {
    pub id: u16,
    pub load: f32,
}

/// Unread notifications by kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Notices {
    pub messages: u16,
    pub mail: u16,
    pub other: u16,
    pub do_not_disturb: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gpu {
    /// "INTEL", "AMD" or "NVIDIA".
    pub vendor: &'static str,
    /// A card of its own, as opposed to a part of the CPU.
    pub discrete: bool,
    /// False while powered down. A sleeping card must never be woken just to
    /// be read.
    pub on: bool,
    pub load: Option<f32>,
    pub temp: Option<f32>,
    pub mhz: Option<u32>,
    /// The card's own fan.
    pub fan: Option<u32>,
}

/// Swap that is really compressed memory.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Zram {
    pub used_kib: u64,
    pub total_kib: u64,
    /// Memory it takes up.
    pub ram_kib: u64,
    /// Stored data per memory used; 0 while empty.
    pub ratio: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Charge {
    Discharging,
    Charging,
    Idle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Battery {
    pub percent: u8,
    pub energy_wh: f32,
    pub full_wh: f32,
    pub design_wh: f32,
    pub volts: f32,
    pub watts: f32,
    pub charge: Charge,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Disk {
    pub name: String,
    pub used_gib: f32,
    pub total_gib: f32,
    pub percent: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Net {
    pub name: String,
    pub up: bool,
    pub wireless: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Saver,
    Balanced,
    Performance,
}

impl Profile {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "power-saver" => Some(Self::Saver),
            "balanced" => Some(Self::Balanced),
            "performance" => Some(Self::Performance),
            _ => None,
        }
    }
}

fn round(v: &mut f32, step: f32) {
    *v = (*v / step).round() * step;
}

/// In KiB.
const GIB: u64 = 1024 * 1024;

/// Rounds to `step` KiB, but below one GiB to the MiB that are shown there.
fn round_size(kib: &mut u64, step: u64) {
    let step = if *kib < GIB { 1024 } else { step };
    *kib = (*kib + step / 2) / step * step;
}

impl Snapshot {
    /// Rounds every value to the precision that is drawn, so that two
    /// snapshots compare equal exactly when they would look the same.
    pub fn quantize(&mut self) {
        round(&mut self.cpu_load, 1.0);
        for t in [&mut self.cpu_temp, &mut self.nvme_temp, &mut self.pch_temp].into_iter().flatten() {
            round(t, 1.0);
        }
        for c in &mut self.cores {
            let loads = c.threads.iter_mut().flatten().map(|t| &mut t.load);
            for v in loads.chain(&mut c.temp) {
                round(v, 1.0);
            }
        }
        for mhz in [&mut self.cpu_mhz, &mut self.cpu_max_mhz].into_iter().flatten() {
            *mhz = (*mhz + 50) / 100 * 100;
        }
        for g in &mut self.gpus {
            for v in [&mut g.load, &mut g.temp].into_iter().flatten() {
                round(v, 1.0);
            }
            if let Some(m) = &mut g.mhz {
                *m = (*m + 50) / 100 * 100;
            }
            if let Some(f) = &mut g.fan {
                *f = (*f + 50) / 100 * 100;
            }
        }
        for f in self.fans.iter_mut().flatten() {
            *f = (*f + 50) / 100 * 100;
        }
        for kib in [&mut self.mem_used_kib, &mut self.swap_used_kib] {
            round_size(kib, GIB / 10);
        }
        if let Some(z) = &mut self.zram {
            round_size(&mut z.used_kib, GIB / 10);
            // Shown with one more digit.
            round_size(&mut z.ram_kib, GIB / 100);
            round(&mut z.ratio, 0.1);
        }
        if let Some(b) = &mut self.battery {
            for v in [&mut b.energy_wh, &mut b.full_wh, &mut b.volts, &mut b.watts] {
                round(v, 0.1);
            }
        }
        for d in &mut self.disks {
            round(&mut d.used_gib, 1.0);
            round(&mut d.total_gib, 1.0);
            round(&mut d.percent, 1.0);
        }
        for p in self.pressure.iter_mut().flatten() {
            round(p, if *p < 10.0 { 0.1 } else { 1.0 });
        }
        for r in [&mut self.rx_bps, &mut self.tx_bps] {
            // A tenth of what is shown, which may be steps of 1000 or of 1024.
            let step = if *r < 1_000_000 { 100 } else { 10_000 };
            *r = (*r + step / 2) / step * step;
        }
    }

    pub fn mem_percent(&self) -> f32 {
        percent(self.mem_used_kib, self.mem_total_kib)
    }

    pub fn swap_percent(&self) -> f32 {
        percent(self.swap_used_kib, self.swap_total_kib)
    }

    /// Whether all swap is compressed memory.
    pub fn swap_is_zram(&self) -> bool {
        self.zram.is_some_and(|z| z.total_kib + 1024 >= self.swap_total_kib)
    }

    /// What to call a GPU: just "GPU" if it is the only one, else by maker, or
    /// by kind if the maker is the same.
    pub fn gpu_name(&self, i: usize) -> String {
        let g = &self.gpus[i];
        let alike = |same: fn(&Gpu, &Gpu) -> bool| self.gpus.iter().filter(|o| same(o, g)).count();
        if self.gpus.len() == 1 {
            "GPU".into()
        } else if alike(|a, b| a.vendor == b.vendor) == 1 {
            g.vendor.into()
        } else if alike(|a, b| a.discrete == b.discrete) == 1 {
            if g.discrete { "DGPU" } else { "IGPU" }.into()
        } else {
            format!("GPU {}", i + 1)
        }
    }

    /// The same where it stands beside the CPU: a maker alone could mean either.
    pub fn gpu_title(&self, i: usize) -> String {
        let name = self.gpu_name(i);
        if name == self.gpus[i].vendor { name + " GPU" } else { name }
    }

    /// Speed of the fan that cools this GPU. Laptops with two fans have one for
    /// the CPU and one for the card; elsewhere fans cannot be told apart.
    pub fn gpu_fan(&self, i: usize) -> Option<u32> {
        let shared = || if i == 0 && self.gpus[i].discrete && self.fans.len() == 2 { self.fans[1] } else { None };
        self.gpus[i].fan.or_else(shared)
    }

    pub fn on_battery(&self) -> bool {
        self.battery.is_some_and(|b| b.charge == Charge::Discharging)
    }
}

fn percent(used: u64, total: u64) -> f32 {
    if total == 0 { 0.0 } else { used as f32 * 100.0 / total as f32 }
}
