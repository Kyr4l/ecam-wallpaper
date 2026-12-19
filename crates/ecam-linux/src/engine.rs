//! The background thread: sample, decide, and tell the front end only when
//! something it would draw has changed.

use crate::sampler::Sampler;
use ecam_core::demo::{self, Demo};
use ecam_core::{Alert, Config, Monitor, Notices, Page, Profile, Scene, Snapshot, View};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How often the picture moves against burn-in, in seconds.
const SHIFT: u64 = 120;

#[derive(Default)]
struct Shared {
    running: bool,
    quit: bool,
    config: Config,
    notices: Notices,
    profile: Option<Profile>,
    failed_units: Vec<String>,
    /// Speed that a fan controller asks for, and its highest, in RPM.
    fan_level: Option<(u32, u32)>,
    /// `None` until the first reading.
    snapshot: Option<Snapshot>,
    alerts: Vec<Alert>,
    /// Which page and which shift are due; see `View`.
    turn: (u32, u32),
}

struct Inner {
    shared: Mutex<Shared>,
    /// An eventfd that interrupts the thread's sleep.
    wake: libc::c_int,
}

impl Inner {
    fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        // SAFETY: the descriptor was created in `Engine::start` and the thread has ended.
        unsafe { libc::close(self.wake) };
    }
}

pub struct Engine {
    inner: Arc<Inner>,
    thread: Option<JoinHandle<()>>,
}

impl Engine {
    /// `changed` runs on the background thread.
    pub fn start(changed: impl Fn() + Send + 'static) -> Option<Self> {
        // SAFETY: plain system call.
        let wake = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) };
        if wake < 0 {
            return None;
        }
        let inner = Arc::new(Inner { shared: Mutex::default(), wake });
        let thread = std::thread::Builder::new().name("ecam".into()).stack_size(128 * 1024).spawn({
            let inner = inner.clone();
            move || run(&inner, changed)
        });
        Some(Self { inner, thread: Some(thread.ok()?) })
    }

    fn update(&self, f: impl FnOnce(&mut Shared)) {
        f(&mut self.inner.lock());
        // SAFETY: writes eight bytes to an open eventfd.
        unsafe { libc::write(self.inner.wake, (&raw const ONE).cast(), 8) };
    }

    /// While not running the thread sleeps without any timer.
    pub fn set_running(&self, on: bool) {
        self.update(|s| s.running = on);
    }

    /// What to sample, how often, and when to complain.
    pub fn configure(&self, config: Config) {
        if self.inner.lock().config != config {
            self.update(|s| s.config = config);
        }
    }

    pub fn set_notices(&self, notices: Notices) {
        self.update(|s| s.notices = notices);
    }

    pub fn set_profile(&self, name: &str) {
        self.update(|s| s.profile = Profile::parse(name));
    }

    pub fn set_fan_level(&self, level: Option<(u32, u32)>) {
        if self.inner.lock().fan_level != level {
            self.update(|s| s.fan_level = level);
        }
    }

    pub fn set_failed_units(&self, units: Vec<String>) {
        self.update(|s| s.failed_units = units);
    }

    /// `config` only decides the look here, so each screen may have its own.
    pub fn build(&self, scene: &mut Scene, config: &Config, view: View) {
        let s = self.inner.lock();
        let (page, shift) = s.turn;
        scene.build(s.snapshot.as_ref(), &s.alerts, config, View { page, shift, ..view });
    }

    /// Disks as they are shown; none before the first reading.
    pub fn disk_names(&self) -> Vec<String> {
        self.inner.lock().snapshot.iter().flat_map(|s| &s.disks).map(|d| d.name.clone()).collect()
    }

    /// Fans as they are shown.
    pub fn fan_names(&self) -> Vec<String> {
        let s = self.inner.lock();
        let Some(s) = &s.snapshot else { return vec![] };
        (1..=s.fans.len()).map(|i| if s.fans_set { "Fans".into() } else { format!("Fan {i}") }).collect()
    }

    pub fn state(&self) -> (Option<Snapshot>, Vec<Alert>) {
        let s = self.inner.lock();
        (s.snapshot.clone(), s.alerts.clone())
    }
}

static ONE: u64 = 1;

impl Drop for Engine {
    fn drop(&mut self) {
        self.update(|s| s.quit = true);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn run(inner: &Inner, changed: impl Fn()) {
    let uevents = open_uevents();
    let mut sampler = Sampler::new();
    let mut monitor = Monitor::default();
    let mut demo_shown = None;
    let start = Instant::now();
    let mut next = start;
    let mut due = true;
    loop {
        let (running, config, profile, failed, notices, fan_level, on_engine_page) = {
            let s = inner.lock();
            if s.quit {
                break;
            }
            let c = &s.config;
            let called = c.alert_pages && s.alerts.iter().any(|a| a.page == Page::Engine);
            let engine = matches!(c.page, 0 | 3) || c.cycle_pages > 0 || called;
            (s.running, c.clone(), s.profile, s.failed_units.clone(), s.notices, s.fan_level, engine && c.displays != 1)
        };
        sampler.gpu_readings = config.gpu_readings;
        sampler.fans_known = fan_level.is_some();
        let demo = match config.demo {
            1 => Some(Demo::Normal),
            2 => Some(Demo::Caution),
            3 => Some(Demo::Warning),
            _ => None,
        };
        if running && due {
            if demo != demo_shown {
                monitor = Monitor::default();
                demo_shown = demo;
            }
            let mut snapshot = match demo {
                Some(d) => demo::snapshot(d),
                None => sampler.sample(on_engine_page),
            };
            if demo.is_none() {
                snapshot.profile = profile;
                snapshot.failed_units = failed;
                snapshot.notices = notices;
                if let Some((rpm, most)) = fan_level {
                    (snapshot.fans, snapshot.fan_scales, snapshot.fans_set) = (vec![Some(rpm)], vec![most], true);
                }
            }
            snapshot.disks.retain(|d| !config.hides_disk(&d.name));
            let on_battery = snapshot.on_battery();
            let mut alerts = monitor.update(&snapshot, &config);
            if demo.is_some() {
                // Skip the confirmation delay.
                for _ in 0..8 {
                    alerts = monitor.update(&snapshot, &config);
                }
            }
            let age = start.elapsed().as_secs();
            let count = |on: bool, every: u64| if on { (age / every.max(1)) as u32 } else { 0 };
            let turn = (count(config.cycle_pages > 0, config.cycle_pages.max(0) as u64), count(config.shift_pixels, SHIFT));
            let mut s = inner.lock();
            if s.snapshot.as_ref() != Some(&snapshot) || s.alerts != alerts || s.turn != turn {
                (s.snapshot, s.alerts, s.turn) = (Some(snapshot), alerts, turn);
                drop(s);
                changed();
            }
            next = Instant::now() + period(&config, on_battery);
        }
        // A demo stands still, unless its pages turn.
        let timeout = if running && (demo.is_none() || config.cycle_pages > 0) {
            next.saturating_duration_since(Instant::now()).as_millis() as i32 + 1
        } else {
            -1
        };
        let (woken, power) = wait(inner.wake, uevents, timeout);
        if power {
            sampler.power_changed();
        }
        due = woken || power || Instant::now() >= next;
    }
    if uevents >= 0 {
        // SAFETY: opened above and not used again.
        unsafe { libc::close(uevents) };
    }
}

fn period(c: &Config, on_battery: bool) -> Duration {
    let secs = if on_battery && c.refresh_battery > 0 { c.refresh_battery } else { c.refresh };
    Duration::from_secs(secs.clamp(1, 60) as u64)
}

/// Sleeps until woken, a power supply changes, or the timeout ends.
fn wait(wake: libc::c_int, uevents: libc::c_int, timeout: i32) -> (bool, bool) {
    let mut fds = [wake, uevents].map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
    let mut buf = [0u8; 4096];
    // SAFETY: the pointers and lengths describe the local arrays above.
    // poll ignores a negative descriptor.
    unsafe {
        libc::poll(fds.as_mut_ptr(), 2, timeout);
        let woken = fds[0].revents != 0;
        if woken {
            libc::read(wake, buf.as_mut_ptr().cast(), 8);
        }
        let mut power = false;
        if fds[1].revents != 0 {
            loop {
                let n = libc::recv(uevents, buf.as_mut_ptr().cast(), buf.len(), libc::MSG_DONTWAIT);
                if n <= 0 {
                    break;
                }
                power |= buf[..n as usize].split(|&b| b == 0).any(|f| f == b"SUBSYSTEM=power_supply");
            }
        }
        (woken, power)
    }
}

/// The kernel's device events, used to notice the charger at once.
fn open_uevents() -> libc::c_int {
    // SAFETY: the address struct is fully initialised and its size is passed.
    unsafe {
        let fd = libc::socket(libc::AF_NETLINK, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC | libc::SOCK_NONBLOCK, libc::NETLINK_KOBJECT_UEVENT);
        let mut addr: libc::sockaddr_nl = std::mem::zeroed();
        addr.nl_family = libc::AF_NETLINK as u16;
        addr.nl_groups = 1;
        if fd >= 0 && libc::bind(fd, (&raw const addr).cast(), size_of_val(&addr) as u32) != 0 {
            libc::close(fd);
            return -1;
        }
        fd
    }
}
