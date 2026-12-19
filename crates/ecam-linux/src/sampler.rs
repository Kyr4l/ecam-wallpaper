//! Reads the machine. Sources are grouped by how much a read costs, because
//! some are surprisingly slow: a fan speed can take 200 ms on HP laptops.

use crate::gpu::{GpuDev, find_gpus};
use crate::source::{Source, entries, file_name, number, text};
use ecam_core::{Battery, Charge, Core, Disk, Net, Snapshot, Thread, Zram};
use std::ffi::CString;
use std::time::Instant;

/// Seconds between reads of each group.
const SLOW: f32 = 10.0;
const FANS_COOL: f32 = 60.0;
const FANS_HOT: f32 = 10.0;
const DISCOVER: f32 = 60.0;
/// Loads over less time than this would only be noise.
const BRIEF: f32 = 0.2;

struct NetDev {
    name: String,
    wireless: bool,
    state: Source,
}

pub struct Sampler {
    buf: Vec<u8>,
    now: Snapshot,
    last: Option<Instant>,
    slow_age: f32,
    fan_age: f32,
    discover_age: f32,

    stat: Option<Source>,
    meminfo: Option<Source>,
    uptime: Option<Source>,
    netdev: Option<Source>,
    pressure: [Option<Source>; 3],
    cpu_temp: Option<Source>,
    /// One for each of the snapshot's cores.
    core_temps: Vec<Option<Source>>,
    threads: Vec<ThreadTicks>,
    freqs: Vec<Source>,
    throttle: Option<Source>,
    nvme: Option<Source>,
    pch: Option<Source>,
    fans: Vec<Source>,
    /// Where each fan's scale ends: its highest speed, as far as that is known.
    fan_scales: Vec<u32>,
    /// Someone else tells the speeds, so the slow reading can be saved.
    pub fans_known: bool,
    battery: Option<Source>,
    ac: Option<Source>,
    backlight: Option<(Source, f64)>,
    gpus: Vec<GpuDev>,
    /// Size in KiB and statistics of each zram device used as swap.
    zram: Vec<(u64, Source)>,
    /// Whether to load the NVIDIA library for load, temperature and clock.
    pub gpu_readings: bool,
    nets: Vec<NetDev>,
    bluetooth: Vec<Source>,
    mounts: Vec<(String, CString)>,

    cpu_ticks: (u64, u64),
    throttle_count: f64,
    net_bytes: Option<(u64, u64)>,
}

impl Default for Sampler {
    fn default() -> Self {
        Self::new()
    }
}

impl Sampler {
    pub fn new() -> Self {
        let mut s = Self {
            buf: vec![0; 16 * 1024],
            now: Snapshot::default(),
            last: None,
            slow_age: f32::MAX,
            // Too slow for the first sample, so they follow with the second.
            fan_age: FANS_COOL - 1.0,
            discover_age: f32::MAX,
            stat: Source::open("/proc/stat"),
            meminfo: Source::open("/proc/meminfo"),
            uptime: Source::open("/proc/uptime"),
            netdev: Source::open("/proc/net/dev"),
            pressure: ["cpu", "io", "memory"].map(|k| Source::open(format!("/proc/pressure/{k}"))),
            cpu_temp: None,
            core_temps: vec![],
            threads: vec![],
            freqs: vec![],
            throttle: Source::open("/sys/devices/system/cpu/cpu0/thermal_throttle/package_throttle_count"),
            nvme: None,
            pch: None,
            fans: vec![],
            fan_scales: vec![],
            fans_known: false,
            battery: None,
            ac: None,
            backlight: None,
            gpus: find_gpus(),
            zram: vec![],
            gpu_readings: false,
            nets: vec![],
            bluetooth: vec![],
            mounts: vec![],
            cpu_ticks: (0, 0),
            throttle_count: f64::MAX,
            net_bytes: None,
        };
        s.find_hwmon();
        for cpu in entries("/sys/devices/system/cpu") {
            s.freqs.extend(Source::open(cpu.join("cpufreq/scaling_cur_freq")));
        }
        let max = number("/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq");
        s.now.cpu_max_mhz = max.map(|khz| (khz / 1000.0) as u32);
        for dir in entries("/sys/class/backlight").into_iter().take(1) {
            if let (Some(now), Some(max)) = (Source::open(dir.join("brightness")), number(dir.join("max_brightness"))) {
                s.backlight = Some((now, max.max(1.0)));
            }
        }
        s
    }

    fn find_hwmon(&mut self) {
        let mut core_temps: Vec<((u32, u32), Source)> = vec![];
        for dir in entries("/sys/class/hwmon") {
            let name = text(dir.join("name")).unwrap_or_default();
            let temp = |i: u32| Source::open(dir.join(format!("temp{i}_input")));
            match name.as_str() {
                "coretemp" => {
                    self.cpu_temp = temp(1);
                    self.now.cpu_temp_limit = number(dir.join("temp1_crit")).map_or(0.0, |v| (v / 1000.0) as f32);
                    let label = |i: u32| text(dir.join(format!("temp{i}_label")));
                    let package = label(1).and_then(|l| l.strip_prefix("Package id ")?.parse().ok()).unwrap_or(0);
                    // Numbers may be missing in between.
                    for i in 2..200 {
                        let core = label(i).and_then(|l| l.strip_prefix("Core ")?.parse().ok());
                        if let Some((core, source)) = core.zip(temp(i)) {
                            core_temps.push(((package, core), source));
                        }
                    }
                }
                "k10temp" => self.cpu_temp = temp(1),
                "nvme" if self.nvme.is_none() => self.nvme = temp(1),
                n if n.starts_with("pch") => self.pch = temp(1),
                _ => {}
            }
            // A graphics card brings its own fan; see gpu.rs.
            let card = matches!(name.as_str(), "amdgpu" | "radeon" | "nouveau" | "i915" | "xe");
            if self.fans.is_empty() && !card {
                self.fans = (1..9).map_while(|i| Source::open(dir.join(format!("fan{i}_input")))).collect();
                let told = |i: usize| number(dir.join(format!("fan{}_max", i + 1))).filter(|m| *m > 0.0).map(|m| m as u32);
                self.fan_scales = (0..self.fans.len()).map(|i| told(i).unwrap_or(0)).collect();
            }
        }
        let keys;
        (keys, self.now.cores, self.threads) = group(&topology());
        self.core_temps = keys.iter().map(|k| Some(core_temps.swap_remove(core_temps.iter().position(|t| t.0 == *k)?).1)).collect();
    }

    /// Things that come and go: disks, network cards, power supplies.
    fn discover(&mut self) {
        (self.battery, self.ac) = (None, None);
        for dir in entries("/sys/class/power_supply") {
            // Mice and headsets also appear here, with scope "Device".
            if text(dir.join("scope")).as_deref() == Some("Device") {
                continue;
            }
            match text(dir.join("type")).as_deref() {
                Some("Battery") if self.battery.is_none() => self.battery = Source::open(dir.join("uevent")),
                Some("Mains") if self.ac.is_none() => self.ac = Source::open(dir.join("online")),
                _ => {}
            }
        }
        self.nets = entries("/sys/class/net")
            .into_iter()
            .filter(|d| d.join("device").exists())
            .filter_map(|d| {
                let state = Source::open(d.join("operstate"))?;
                Some(NetDev { name: file_name(&d).to_owned(), wireless: d.join("wireless").exists(), state })
            })
            .collect();
        self.bluetooth = entries("/sys/class/rfkill")
            .into_iter()
            .filter(|d| text(d.join("type")).as_deref() == Some("bluetooth"))
            .filter_map(|d| Source::open(d.join("state")))
            .collect();
        self.zram = text("/proc/swaps").map(|t| zram_swaps(&t)).unwrap_or_default().into_iter().filter_map(|(name, size)| {
            Some((size, Source::open(format!("/sys/block/{name}/mm_stat"))?))
        }).collect();
        self.mounts = text("/proc/mounts").map(|t| real_mounts(&t)).unwrap_or_default();
    }

    /// Forces the slow group on the next sample, after a plug or unplug.
    pub fn power_changed(&mut self) {
        self.slow_age = f32::MAX;
        self.discover_age = f32::MAX;
    }

    /// `fans` asks for fresh fan speeds because they are on screen.
    pub fn sample(&mut self, fans: bool) -> Snapshot {
        let t = Instant::now();
        let dt = self.last.replace(t).map_or(0.0, |l| (t - l).as_secs_f32());
        // First, so that the very first picture is complete.
        self.discover_age += dt;
        if self.discover_age >= DISCOVER {
            self.discover_age = 0.0;
            self.discover();
        }
        self.fast(dt, fans);
        self.slow_age += dt;
        if self.slow_age >= SLOW {
            self.slow_age = 0.0;
            self.slow();
        }
        self.fan_age += dt;
        let hot = fans || self.now.cpu_temp.is_some_and(|t| t >= 70.0);
        if !self.fans_known && self.fan_age >= if hot { FANS_HOT } else { FANS_COOL } {
            self.fan_age = 0.0;
            self.now.fans.resize(self.fans.len(), None);
            for (known, fan) in self.now.fans.iter_mut().zip(&self.fans) {
                *known = fan_speed(*known, fan.number().map(|v| v as u32));
            }
            // The small fans of a laptop turn faster.
            let usual = if self.now.battery.is_some() { 6000 } else { 3000 };
            for (scale, &rpm) in self.fan_scales.iter_mut().zip(&self.now.fans) {
                *scale = fan_scale(*scale, usual, rpm.unwrap_or(0));
            }
            self.now.fan_scales.clone_from(&self.fan_scales);
        }
        let mut out = self.now.clone();
        out.quantize();
        out
    }

    /// `threads` asks for the load of each thread.
    fn fast(&mut self, dt: f32, threads: bool) {
        let (buf, now) = (&mut self.buf, &mut self.now);
        let enough = self.cpu_ticks.1 == 0 || dt >= BRIEF;
        let stat = self.stat.as_ref().filter(|_| enough).and_then(|s| s.read(buf));
        if let Some(stat) = stat.filter(|_| threads) {
            for (id, ticks) in thread_ticks(stat) {
                let Some(t) = self.threads.iter_mut().find(|t| t.id == id) else { continue };
                let (busy, total) = (ticks.0.saturating_sub(t.last.0), ticks.1.saturating_sub(t.last.1));
                if total > 0
                    && let Some(thread) = &mut now.cores[t.core].threads[t.place]
                {
                    thread.load = busy as f32 * 100.0 / total as f32;
                }
                t.last = ticks;
            }
        }
        if let Some((busy, total)) = stat.and_then(cpu_ticks) {
            let (b, t) = (busy.saturating_sub(self.cpu_ticks.0), total.saturating_sub(self.cpu_ticks.1));
            if t > 0 {
                now.cpu_load = b as f32 * 100.0 / t as f32;
            }
            self.cpu_ticks = (busy, total);
        }
        if let Some(t) = self.meminfo.as_ref().and_then(|s| s.read(buf)) {
            let get = |key: &str| field(t, key).unwrap_or(0);
            now.mem_total_kib = get("MemTotal:");
            now.mem_used_kib = now.mem_total_kib.saturating_sub(get("MemAvailable:"));
            now.swap_total_kib = get("SwapTotal:");
            now.swap_used_kib = now.swap_total_kib.saturating_sub(get("SwapFree:"));
        }
        now.zram = (!self.zram.is_empty()).then(|| {
            let (mut sum, mut stored) = (Zram::default(), 0);
            for (total, stat) in &self.zram {
                let [data, ram] = stat.read(buf).map_or([0; 2], mm_stat);
                stored += data;
                sum.ram_kib += ram / 1024;
                sum.total_kib += total;
            }
            sum.used_kib = stored / 1024;
            if sum.ram_kib > 0 && stored >= 1 << 20 {
                sum.ratio = sum.used_kib as f32 / sum.ram_kib as f32;
            }
            sum
        });
        if let Some(up) = self.uptime.as_ref().and_then(|s| s.read(buf)) {
            now.uptime_min = up.split('.').next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0) / 60;
        }
        let mut pressure = [0.0; 3];
        let ok = self.pressure.iter().zip(&mut pressure).all(|(s, out)| {
            s.as_ref().and_then(|s| stall_avg60(s.read(buf)?)).map(|v| *out = v).is_some()
        });
        now.pressure = ok.then_some(pressure);

        now.cpu_temp = self.cpu_temp.as_ref().and_then(Source::celsius);
        for (core, temp) in now.cores.iter_mut().zip(&self.core_temps) {
            core.temp = temp.as_ref().and_then(Source::celsius);
        }
        now.cpu_mhz = self.freqs.iter().filter_map(Source::number).reduce(f64::max).map(|khz| (khz / 1000.0) as u32);
        if let Some(n) = self.throttle.as_ref().and_then(Source::number) {
            now.throttling = n > self.throttle_count;
            self.throttle_count = n;
        }
        now.gpus.clear();
        now.gpus.extend(self.gpus.iter_mut().map(|g| g.read(self.gpu_readings, dt)));

        if let Some(t) = self.netdev.as_ref().and_then(|s| s.read(buf)) {
            let bytes = net_bytes(t, |name| self.nets.iter().any(|n| n.name == name));
            if let Some(old) = self.net_bytes.filter(|_| (BRIEF..90.0).contains(&dt)) {
                now.rx_bps = (bytes.0.saturating_sub(old.0) as f32 / dt) as u64;
                now.tx_bps = (bytes.1.saturating_sub(old.1) as f32 / dt) as u64;
            }
            self.net_bytes = (!self.nets.is_empty()).then_some(bytes);
        }
        (now.clock, now.date, _) = local_time();
    }

    fn slow(&mut self) {
        let (buf, now) = (&mut self.buf, &mut self.now);
        now.battery = self.battery.as_ref().and_then(|s| battery(s.read(buf)?));
        now.ac_online = self.ac.as_ref().and_then(Source::number).map(|v| v > 0.0);
        now.backlight = self.backlight.as_ref().and_then(|(s, max)| Some((s.number()? * 100.0 / max).round() as u8));
        now.nvme_temp = self.nvme.as_ref().and_then(Source::celsius);
        now.pch_temp = self.pch.as_ref().and_then(Source::celsius);
        now.nets.clear();
        for n in &self.nets {
            let up = n.state.read(buf).is_some_and(|s| s.trim() == "up");
            now.nets.push(Net { name: n.name.to_uppercase(), up, wireless: n.wireless });
        }
        now.vpn = vpn_up();
        now.bluetooth = self.bluetooth.iter().any(|s| s.number() == Some(1.0));
        now.disks = self.mounts.iter().filter_map(|(name, path)| disk(name, path)).collect();
    }
}

/// Whether a tunnel is up. WireGuard, OpenVPN and the like all create an
/// interface without link-layer addresses (type 65534) or a PPP link (512).
fn vpn_up() -> bool {
    entries("/sys/class/net").into_iter().any(|d| {
        let tunnel = matches!(text(d.join("type")).as_deref(), Some("65534" | "512"));
        // Tunnels have no carrier to report, so "unknown" is normal.
        tunnel && text(d.join("operstate")).is_some_and(|s| s != "down")
    })
}

/// Busy and total time since boot, summed over all CPUs.
fn cpu_ticks(stat: &str) -> Option<(u64, u64)> {
    ticks(stat.lines().next()?.strip_prefix("cpu ")?)
}

/// The same for each thread, with its number.
fn thread_ticks(stat: &str) -> impl Iterator<Item = (u16, (u64, u64))> {
    stat.lines().skip(1).map_while(|l| l.strip_prefix("cpu")).filter_map(|l| {
        let (id, rest) = l.split_once(' ')?;
        Some((id.parse().ok()?, ticks(rest)?))
    })
}

fn ticks(fields: &str) -> Option<(u64, u64)> {
    let mut v = [0u64; 8];
    for (out, f) in v.iter_mut().zip(fields.split_ascii_whitespace()) {
        *out = f.parse().ok()?;
    }
    let total: u64 = v.iter().sum();
    Some((total - v[3] - v[4], total))
}

/// Where a thread belongs in the snapshot, and its last count.
struct ThreadTicks {
    id: u16,
    core: usize,
    place: usize,
    last: (u64, u64),
}

/// Number, package and core of each thread, in order.
fn topology() -> Vec<(u16, u32, u32)> {
    let mut all: Vec<_> = entries("/sys/devices/system/cpu")
        .iter()
        .filter_map(|dir| {
            let id = file_name(dir).strip_prefix("cpu")?.parse().ok()?;
            let of = |name: &str| number(dir.join("topology").join(name)).map(|v| v as u32);
            Some((id, of("physical_package_id")?, of("core_id")?))
        })
        .collect();
    all.sort_unstable();
    all
}

/// Puts the threads into their cores. Returns package and number of each core,
/// the cores, and the threads.
fn group(all: &[(u16, u32, u32)]) -> (Vec<(u32, u32)>, Vec<Core>, Vec<ThreadTicks>) {
    let (mut keys, mut cores, mut threads) = (vec![], Vec::<Core>::new(), vec![]);
    for &(id, package, core) in all {
        let i = keys.iter().position(|k| *k == (package, core)).unwrap_or_else(|| {
            keys.push((package, core));
            cores.push(Core { id: core as u16, ..Core::default() });
            cores.len() - 1
        });
        if let Some(place) = cores[i].threads.iter().position(Option::is_none) {
            cores[i].threads[place] = Some(Thread { id, load: 0.0 });
            threads.push(ThreadTicks { id, core: i, place, last: (0, 0) });
        }
    }
    (keys, cores, threads)
}

/// The number after `key`, which must start a line.
fn field(text: &str, key: &str) -> Option<u64> {
    text.lines().find_map(|l| l.strip_prefix(key))?.split_ascii_whitespace().next()?.parse().ok()
}

/// A fan's speed. Some drivers say 0 whatever the fan does, so 0 only counts
/// once the fan has told a real speed.
fn fan_speed(before: Option<u32>, now: Option<u32>) -> Option<u32> {
    now.filter(|&rpm| rpm > 0 || before.is_some())
}

/// The end of a fan's scale: what is known (0 for nothing) or usual, unless the
/// fan has just shown that it can turn faster.
fn fan_scale(known: u32, usual: u32, rpm: u32) -> u32 {
    let scale = if known > 0 { known } else { usual };
    if rpm > scale { rpm.div_ceil(1000) * 1000 } else { scale }
}

/// Names and sizes in KiB of the zram devices in /proc/swaps.
fn zram_swaps(swaps: &str) -> Vec<(String, u64)> {
    let line = |l: &str| {
        let mut f = l.split_ascii_whitespace();
        let name = f.next()?.rsplit('/').next()?.to_owned();
        Some((name, f.nth(1)?.parse().ok()?))
    };
    swaps.lines().filter_map(line).filter(|(name, _)| name.starts_with("zram")).collect()
}

/// Bytes stored and bytes of memory used, from zram's mm_stat.
fn mm_stat(text: &str) -> [u64; 2] {
    let mut f = text.split_ascii_whitespace().map(|v| v.parse().unwrap_or(0));
    [f.next().unwrap_or(0), f.nth(1).unwrap_or(0)]
}

fn stall_avg60(text: &str) -> Option<f32> {
    text.lines().next()?.split_once("avg60=")?.1.split(' ').next()?.parse().ok()
}

fn net_bytes(text: &str, wanted: impl Fn(&str) -> bool) -> (u64, u64) {
    let mut sum = (0, 0);
    for line in text.lines().skip(2) {
        let Some((name, rest)) = line.split_once(':') else { continue };
        if wanted(name.trim()) {
            let mut f = rest.split_ascii_whitespace().map(|v| v.parse::<u64>().unwrap_or(0));
            sum.0 += f.next().unwrap_or(0);
            sum.1 += f.nth(7).unwrap_or(0);
        }
    }
    sum
}

fn battery(uevent: &str) -> Option<Battery> {
    let raw = |key: &str| uevent.lines().find_map(|l| l.strip_prefix("POWER_SUPPLY_")?.strip_prefix(key)?.strip_prefix('='));
    let micro = |key: &str| raw(key)?.parse::<f32>().ok().map(|v| v.abs() / 1e6);
    let volts = micro("VOLTAGE_NOW").unwrap_or(0.0);
    let nominal = micro("VOLTAGE_MIN_DESIGN").unwrap_or(volts);
    // Some batteries count charge in Ah instead of energy in Wh.
    let energy = |wh: &str, ah: &str| micro(wh).or_else(|| Some(micro(ah)? * nominal)).unwrap_or(0.0);
    Some(Battery {
        percent: raw("CAPACITY")?.parse().ok()?,
        energy_wh: energy("ENERGY_NOW", "CHARGE_NOW"),
        full_wh: energy("ENERGY_FULL", "CHARGE_FULL"),
        design_wh: energy("ENERGY_FULL_DESIGN", "CHARGE_FULL_DESIGN"),
        volts,
        watts: micro("POWER_NOW").or_else(|| Some(micro("CURRENT_NOW")? * volts)).unwrap_or(0.0),
        charge: match raw("STATUS") {
            Some("Discharging") => Charge::Discharging,
            Some("Charging") => Charge::Charging,
            _ => Charge::Idle,
        },
    })
}

/// One mount per local block device, the root first. Network mounts are left
/// out: asking a dead server for free space would hang.
fn real_mounts(mounts: &str) -> Vec<(String, CString)> {
    let mut seen: Vec<&str> = vec![];
    let mut out = vec![];
    for line in mounts.lines() {
        let mut f = line.split(' ');
        let (Some(dev), Some(path)) = (f.next(), f.next()) else { continue };
        let skip = ["/boot", "/efi", "/snap/", "/var/lib/", "/run/"].iter().any(|p| path.starts_with(p)) && !path.starts_with("/run/media/");
        if !dev.starts_with("/dev/") || dev.starts_with("/dev/loop") || skip || seen.contains(&dev) {
            continue;
        }
        seen.push(dev);
        let path = path.replace("\\040", " ");
        let name = match path.rsplit('/').next() {
            Some("") | None => "ROOT".to_owned(),
            Some(n) => n.rsplit_once("ssd-").map_or(n, |(_, n)| n).to_uppercase(),
        };
        out.extend(CString::new(path).ok().map(|p| (name, p)));
    }
    out
}

fn disk(name: &str, path: &CString) -> Option<Disk> {
    // SAFETY: `path` is NUL-terminated and statvfs fills the zeroed struct.
    let st = unsafe {
        let mut st: libc::statvfs = std::mem::zeroed();
        (libc::statvfs(path.as_ptr(), &mut st) == 0).then_some(st)?
    };
    let gib = |blocks: u64| (blocks as f64 * st.f_frsize as f64 / (1u64 << 30) as f64) as f32;
    let used = st.f_blocks - st.f_bfree;
    // As df does: the share of what a normal user could fill.
    let usable = used + st.f_bavail;
    (usable > 0).then(|| Disk {
        name: name.to_owned(),
        used_gib: gib(used),
        total_gib: gib(st.f_blocks),
        percent: used as f32 * 100.0 / usable as f32,
    })
}

type Clock = (u8, u8);
type Date = (u8, u8, u8);

pub(crate) fn local_time() -> (Clock, Date, u8) {
    // SAFETY: both calls only write to the locals passed in.
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        ((tm.tm_hour as u8, tm.tm_min as u8), (tm.tm_wday as u8, tm.tm_mday as u8, tm.tm_mon as u8), tm.tm_sec as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cpu_time() {
        assert_eq!(cpu_ticks("cpu  10 1 5 80 4 0 0 0 0 0\ncpu0 1"), Some((16, 100)));
    }

    #[test]
    fn parses_pressure_and_meminfo() {
        assert_eq!(stall_avg60("some avg10=0.00 avg60=1.25 avg300=0.9 total=1\nfull avg60=9"), Some(1.25));
        assert_eq!(field("MemTotal:  100 kB\nMemAvailable:   40 kB\n", "MemAvailable:"), Some(40));
    }

    #[test]
    fn threads_find_their_core() {
        let stat = "cpu  10 1 5 80 4 0 0 0 0 0\ncpu0 1 0 0 9 0 0 0 0 0 0\ncpu12 3 0 0 1 0 0 0 0 0 0\nintr 5";
        assert_eq!(thread_ticks(stat).collect::<Vec<_>>(), [(0, (1, 10)), (12, (3, 4))]);
        // Two cores with two threads, one with a single one, on two packages.
        let (keys, cores, threads) = group(&[(0, 0, 0), (1, 0, 8), (2, 0, 0), (3, 0, 8), (4, 1, 0)]);
        assert_eq!(keys, [(0, 0), (0, 8), (1, 0)]);
        let ids = |c: &Core| c.threads.map(|t| t.map(|t| t.id));
        assert_eq!(cores.iter().map(ids).collect::<Vec<_>>(), [[Some(0), Some(2)], [Some(1), Some(3)], [Some(4), None]]);
        assert_eq!(threads.iter().map(|t| (t.id, t.core, t.place)).collect::<Vec<_>>(), [(0, 0, 0), (1, 1, 0), (2, 0, 1), (3, 1, 1), (4, 2, 0)]);
    }

    #[test]
    fn a_fan_scale_grows_but_never_shrinks() {
        assert_eq!(fan_scale(0, 6000, 2300), 6000);
        assert_eq!(fan_scale(1800, 3000, 1200), 1800);
        assert_eq!(fan_scale(6000, 6000, 6400), 7000);
        assert_eq!(fan_scale(7000, 6000, 0), 7000);
    }

    #[test]
    fn a_fan_stands_still_only_if_it_has_turned() {
        assert_eq!(fan_speed(None, Some(0)), None);
        assert_eq!(fan_speed(None, Some(2300)), Some(2300));
        assert_eq!(fan_speed(Some(2300), Some(0)), Some(0));
        assert_eq!(fan_speed(Some(0), Some(0)), Some(0));
        assert_eq!(fan_speed(Some(2300), None), None);
    }

    #[test]
    fn finds_compressed_swap() {
        let t = "Filename Type Size Used Priority\n/dev/zram0 partition 15553176 368888 100\n/dev/sda2 partition 8000 0 -2\n";
        assert_eq!(zram_swaps(t), [("zram0".to_owned(), 15553176)]);
        assert_eq!(mm_stat(" 281993216 48786164 52944896        0 53870592\n"), [281993216, 52944896]);
    }

    #[test]
    fn sums_only_wanted_cards() {
        let t = "h\nh\n    lo: 9 0 0 0 0 0 0 0 9 0\n  eno1: 100 1 0 0 0 0 0 0 20 1\n";
        assert_eq!(net_bytes(t, |n| n == "eno1"), (100, 20));
    }

    #[test]
    fn one_mount_per_device() {
        let t = "/dev/a / btrfs rw 0 0\n/dev/a /home btrfs rw 0 0\n/dev/b /boot/efi vfat rw 0 0\nhost:/x /nfs nfs rw 0 0\n/dev/c /mnt/My\\040Disk ext4 rw 0 0\n";
        let names: Vec<_> = real_mounts(t).into_iter().map(|m| m.0).collect();
        assert_eq!(names, ["ROOT", "MY DISK"]);
    }

    #[test]
    fn battery_in_amp_hours_is_converted() {
        let b = battery("POWER_SUPPLY_STATUS=Charging\nPOWER_SUPPLY_CAPACITY=50\nPOWER_SUPPLY_VOLTAGE_MIN_DESIGN=10000000\nPOWER_SUPPLY_VOLTAGE_NOW=12000000\nPOWER_SUPPLY_CHARGE_NOW=2000000\nPOWER_SUPPLY_CURRENT_NOW=1000000\n").unwrap();
        assert_eq!((b.percent, b.energy_wh, b.watts, b.charge), (50, 20.0, 12.0, Charge::Charging));
    }

    #[test]
    fn samples_this_machine() {
        let s = Sampler::new().sample(false);
        assert!(s.mem_total_kib > 0 && !s.disks.is_empty());
        let swaps = text("/proc/swaps").unwrap_or_default();
        assert_eq!(s.zram.is_some(), !zram_swaps(&swaps).is_empty(), "known from the first reading on");
    }
}
