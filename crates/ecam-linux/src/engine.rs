//! The background thread: sample, decide, and tell the front end only when
//! something it would draw has changed. One engine serves all screens, each
//! with its own settings; the machine is only read once.

use crate::sampler::{Sampler, local_time};
use ecam_core::demo::{self, Demo};
use ecam_core::{Alert, Config, Monitor, Notices, Page, Profile, Role, Scene, Snapshot, View, roles};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

/// How often the picture moves against burn-in, in seconds.
const SHIFT: u64 = 120;
/// Loads need two readings. After the first one the next follows this soon.
const SOON: Duration = Duration::from_millis(300);

/// Where a screen is: the main one sorts first, then from left to right.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub further: bool,
    pub x: i32,
    pub y: i32,
}

pub type ScreenId = u32;

/// One ECAM: a wallpaper, or the preview on the settings page.
#[derive(Default)]
struct Screen {
    id: ScreenId,
    /// Stands for the screen at the same place, and has no say in what is read.
    preview: bool,
    running: bool,
    place: Option<Place>,
    config: Config,
    monitor: Monitor,
    demo: Option<Demo>,
    /// `None` until the first reading.
    snapshot: Option<Snapshot>,
    alerts: Vec<Alert>,
    /// Which page and which shift are due; see `View`.
    turn: (u32, u32),
}

impl Screen {
    /// Takes over a reading; returns whether anything looks different now.
    /// `again` means that the reading is the same as last time, and `ticks` that
    /// the seconds matter, see `Shared::ticks`.
    fn update(&mut self, reading: Option<&Snapshot>, again: bool, ticks: bool, age: u64) -> bool {
        let c = &self.config;
        let demo = match c.demo {
            1 => Some(Demo::Normal),
            2 => Some(Demo::Caution),
            3 => Some(Demo::Warning),
            _ => None,
        };
        if demo != self.demo {
            (self.monitor, self.demo) = (Monitor::default(), demo);
        }
        let Some(mut snapshot) = demo.map(demo::snapshot).or_else(|| reading.cloned()) else { return false };
        snapshot.seconds = snapshot.seconds.filter(|_| ticks);
        snapshot.disks.retain(|d| !c.hides_disk(&d.name));
        if again {
            self.monitor.again();
        }
        let mut alerts = self.monitor.update(&snapshot, c);
        if demo.is_some() {
            // Skip the confirmation delay.
            for _ in 0..8 {
                alerts = self.monitor.update(&snapshot, c);
            }
        }
        let count = |on: bool, every: u64| if on { (age / every.max(1)) as u32 } else { 0 };
        let turn = (count(c.cycle_pages > 0, c.cycle_pages.max(0) as u64), count(c.shift_pixels, SHIFT));
        let same = self.snapshot.as_ref() == Some(&snapshot) && self.alerts == alerts && self.turn == turn;
        if !same {
            (self.snapshot, self.alerts, self.turn) = (Some(snapshot), alerts, turn);
        }
        !same
    }

    /// Whether the cores and fans are on show.
    fn shows_cores(&self, role: Role) -> bool {
        let called = role.alert_pages && self.alerts.iter().any(|a| a.page == Page::Engine);
        role.displays != 1 && (matches!(role.page, 0 | 3) || self.config.cycle_pages > 0 || called)
    }
}

/// What does not come from the sampler.
#[derive(Clone, Default)]
struct Facts {
    notices: Notices,
    profile: Option<Profile>,
    failed_units: Vec<String>,
    /// Speed that a fan controller asks for, and its highest, in RPM.
    fan_level: Option<(u32, u32)>,
    /// What Plasma is set to, as in `Config::units`.
    units: i32,
}

impl Facts {
    fn add_to(&self, s: &mut Snapshot) {
        (s.profile, s.notices) = (self.profile, self.notices);
        s.failed_units.clone_from(&self.failed_units);
        if let Some((rpm, most)) = self.fan_level {
            (s.fans, s.fan_scales, s.fans_set) = (vec![Some(rpm)], vec![most], true);
        }
    }
}

#[derive(Default)]
struct Shared {
    quit: bool,
    screens: Vec<Screen>,
    last_id: ScreenId,
    facts: Facts,
}

/// What the running screens need together.
#[derive(Clone, Copy, Default)]
struct Wanted {
    running: bool,
    /// Something else than demos.
    real: bool,
    cores: bool,
    gpu_readings: bool,
    /// Pages turn, even in a demo.
    turning: bool,
    /// The time is shown with seconds.
    seconds: bool,
}

impl Shared {
    fn screen(&self, id: ScreenId) -> Option<&Screen> {
        self.screens.iter().find(|s| s.id == id)
    }

    fn role(&self, me: &Screen) -> Role {
        if me.place.is_none() {
            return Role::alone(&me.config);
        }
        let stands_for = |s: &Screen| me.preview && s.place == me.place;
        let mut all: Vec<&Screen> =
            self.screens.iter().filter(|s| s.id == me.id || s.place.is_some() && !s.preview && !stands_for(s)).collect();
        all.sort_by_key(|s| s.place);
        let list: Vec<_> = all.iter().map(|s| (&s.config, s.running)).collect();
        let mine = all.iter().position(|s| s.id == me.id).unwrap_or(0);
        roles(&list)[mine]
    }

    /// The settings as they work out for a screen.
    fn settled(&self, me: &Screen) -> Config {
        let c = self.role(me).apply(&me.config);
        Config { units: if c.units == 0 { self.facts.units } else { c.units }, ..c }
    }

    /// Whether a screen shows the time with seconds.
    fn ticks(&self, me: &Screen) -> bool {
        let c = &me.config;
        c.clock_seconds && c.show_status && [c.status1, c.status2, c.status3].contains(&4) && self.role(me).displays != 1
    }

    fn wanted(&self) -> Wanted {
        let mut w = Wanted::default();
        for s in self.screens.iter().filter(|s| s.running) {
            let real = s.config.demo == 0;
            w.running = true;
            w.real |= real;
            w.cores |= real && s.shows_cores(self.role(s));
            w.gpu_readings |= real && s.config.gpu_readings && !s.preview;
            w.turning |= s.config.cycle_pages > 0;
            w.seconds |= real && self.ticks(s);
        }
        w
    }

    /// The shortest time between readings that a running screen asks for.
    fn period(&self, on_battery: bool) -> Duration {
        let running = self.screens.iter().filter(|s| s.running && !s.preview).map(|s| &s.config);
        running.map(|c| period(c, on_battery)).min().unwrap_or(period(&Config::default(), on_battery))
    }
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

    /// Wakes the thread if `f` says that it changed something.
    fn update(&self, f: impl FnOnce(&mut Shared) -> bool) {
        if f(&mut self.inner.lock()) {
            // SAFETY: writes eight bytes to an open eventfd.
            unsafe { libc::write(self.inner.wake, (&raw const ONE).cast(), 8) };
        }
    }

    fn update_screen(&self, id: ScreenId, f: impl FnOnce(&mut Screen) -> bool) {
        self.update(|s| s.screens.iter_mut().find(|s| s.id == id).is_some_and(f));
    }

    /// A new screen. It neither runs nor has a place yet.
    pub fn add_screen(&self, preview: bool) -> ScreenId {
        let mut s = self.inner.lock();
        s.last_id += 1;
        let id = s.last_id;
        s.screens.push(Screen { id, preview, ..Screen::default() });
        id
    }

    pub fn remove_screen(&self, id: ScreenId) {
        self.update(|s| {
            s.screens.retain(|s| s.id != id);
            true
        });
    }

    /// While no screen runs the thread sleeps without any timer.
    pub fn set_running(&self, id: ScreenId, on: bool) {
        self.update_screen(id, |s| std::mem::replace(&mut s.running, on) != on);
    }

    /// `None` for a wallpaper that is on no screen, as after unplugging one.
    pub fn set_place(&self, id: ScreenId, place: Option<Place>) {
        self.update_screen(id, |s| std::mem::replace(&mut s.place, place) != place);
    }

    /// What to show, how often to look, and when to complain.
    pub fn configure(&self, id: ScreenId, config: Config) {
        self.update_screen(id, |s| {
            let new = s.config != config;
            s.config = config;
            new
        });
    }

    fn set_fact<T: PartialEq>(&self, value: T, place: impl FnOnce(&mut Facts) -> &mut T) {
        self.update(|s| {
            let old = place(&mut s.facts);
            let new = *old != value;
            *old = value;
            new
        });
    }

    pub fn set_notices(&self, notices: Notices) {
        self.set_fact(notices, |f| &mut f.notices);
    }

    pub fn set_profile(&self, name: &str) {
        self.set_fact(Profile::parse(name), |f| &mut f.profile);
    }

    pub fn set_fan_level(&self, level: Option<(u32, u32)>) {
        self.set_fact(level, |f| &mut f.fan_level);
    }

    /// The units that Plasma is set to; for screens with no choice of their own.
    pub fn set_units(&self, units: i32) {
        self.set_fact(units, |f| &mut f.units);
    }

    pub fn set_failed_units(&self, units: Vec<String>) {
        self.set_fact(units, |f| &mut f.failed_units);
    }

    pub fn role(&self, id: ScreenId) -> Option<Role> {
        let s = self.inner.lock();
        s.screen(id).map(|me| s.role(me))
    }

    pub fn build(&self, id: ScreenId, scene: &mut Scene, view: View) {
        let s = self.inner.lock();
        let Some(me) = s.screen(id) else { return };
        let (page, shift) = me.turn;
        scene.build(me.snapshot.as_ref(), &me.alerts, &s.settled(me), View { page, shift, ..view });
    }

    /// Disks as this screen counts them; none before the first reading.
    pub fn disk_names(&self, id: ScreenId) -> Vec<String> {
        let (snapshot, _) = self.state(id);
        snapshot.into_iter().flat_map(|s| s.disks).map(|d| d.name).collect()
    }

    /// Fans as they are shown.
    pub fn fan_names(&self, id: ScreenId) -> Vec<String> {
        let Some(s) = self.state(id).0 else { return vec![] };
        (1..=s.fans.len()).map(|i| if s.fans_set { "Fans".into() } else { format!("Fan {i}") }).collect()
    }

    pub fn state(&self, id: ScreenId) -> (Option<Snapshot>, Vec<Alert>) {
        let s = self.inner.lock();
        s.screen(id).map(|s| (s.snapshot.clone(), s.alerts.clone())).unwrap_or_default()
    }
}

static ONE: u64 = 1;

impl Drop for Engine {
    fn drop(&mut self) {
        self.update(|s| {
            s.quit = true;
            true
        });
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn run(inner: &Inner, changed: impl Fn()) {
    let uevents = open_uevents();
    let mut sampler = Sampler::new();
    let start = Instant::now();
    // The last reading, when it was made, and for what.
    let mut reading: Option<Snapshot> = None;
    let (mut read_at, mut read_for) = (None, Wanted::default());
    let mut next = start;
    let (mut woken, mut power) = (true, false);
    loop {
        let (wanted, facts) = {
            let s = inner.lock();
            if s.quit {
                break;
            }
            (s.wanted(), s.facts.clone())
        };
        if wanted.running {
            // Someone looks at things that were not read so far.
            let more = wanted.cores && !read_for.cores || wanted.gpu_readings && !read_for.gpu_readings;
            if let Some(at) = read_at.filter(|_| more) {
                next = next.min(at + SOON);
            }
            let now = Instant::now();
            let due = now >= next || power;
            // Other news must not cause a reading: loads over a moment are only
            // noise, and alerts would be confirmed too early.
            let fresh = wanted.real && (due || reading.is_none());
            if fresh {
                sampler.gpu_readings = wanted.gpu_readings;
                sampler.fans_known = facts.fan_level.is_some();
                reading = Some(sampler.sample(wanted.cores));
                read_for = wanted;
            }
            if due || woken || fresh || wanted.seconds {
                let complete = reading.as_ref().map(|r| {
                    let mut r = r.clone();
                    facts.add_to(&mut r);
                    let (clock, date, second) = local_time();
                    (r.clock, r.date, r.seconds) = (clock, date, Some(second));
                    r
                });
                let age = start.elapsed().as_secs();
                let mut s = inner.lock();
                // Covered screens keep up, so that they are right at once later.
                let mut news = false;
                let ticks: Vec<_> = s.screens.iter().map(|screen| s.ticks(screen)).collect();
                for (screen, ticks) in s.screens.iter_mut().zip(ticks) {
                    news |= screen.update(complete.as_ref(), !fresh, ticks, age) && screen.running;
                }
                if due || fresh {
                    let usual = s.period(complete.as_ref().is_some_and(Snapshot::on_battery));
                    next = now
                        + if fresh && read_at.is_none() {
                            SOON
                        } else if wanted.seconds {
                            // Together with a tick, to draw only once.
                            usual.saturating_sub(Duration::from_secs(1)) + to_next_second()
                        } else {
                            usual
                        };
                }
                drop(s);
                if news {
                    changed();
                }
            }
            if fresh {
                read_at = Some(now);
            }
        }
        // Demos stand still, unless their pages turn.
        let timeout = if wanted.running && (wanted.real || wanted.turning) {
            let left = next.saturating_duration_since(Instant::now());
            let left = if wanted.seconds { left.min(to_next_second()) } else { left };
            left.as_millis() as i32 + 1
        } else {
            -1
        };
        (woken, power) = wait(inner.wake, uevents, timeout);
        if power {
            sampler.power_changed();
        }
    }
    if uevents >= 0 {
        // SAFETY: opened above and not used again.
        unsafe { libc::close(uevents) };
    }
}

fn to_next_second() -> Duration {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
    Duration::from_secs(1) - Duration::from_nanos(now.subsec_nanos().into())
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

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(config: Config) -> Screen {
        Screen { running: true, config, ..Screen::default() }
    }

    fn at(id: ScreenId, x: i32, preview: bool) -> Screen {
        Screen { id, preview, place: Some(Place { further: x != 0, x, y: 0 }), ..screen(Config::default()) }
    }

    #[test]
    fn each_screen_follows_its_own_settings() {
        let mut reading = demo::snapshot(Demo::Normal);
        reading.disks[0].percent = 85.0;
        let (mut strict, mut other) = (screen(Config { storage_high: 80, ..Config::default() }), screen(Config::default()));
        assert!(strict.update(Some(&reading), false, false, 0) && other.update(Some(&reading), false, false, 0));
        assert_eq!((strict.alerts.len(), other.alerts.len()), (1, 0));
        assert!(!other.update(Some(&reading), false, false, 0), "nothing new");
        other.config = Config { demo: 3, hidden_disks: "ROOT".into(), ..Config::default() };
        assert!(other.update(Some(&reading), true, false, 0));
        assert!(other.alerts.iter().any(|a| a.message == "OVERHEAT"), "a demo needs no confirmation");
        assert_eq!(other.snapshot.unwrap().disks.len(), 1);
        assert_eq!(strict.snapshot.unwrap().disks.len(), 2);
    }

    #[test]
    fn only_a_clock_with_seconds_ticks() {
        let mut s = Shared { screens: vec![at(1, 0, false), at(2, 1920, false)], ..Shared::default() };
        assert!(!s.wanted().seconds);
        for screen in &mut s.screens {
            screen.config.clock_seconds = true;
        }
        assert!(s.wanted().seconds);
        assert_eq!([0, 1].map(|i| s.ticks(&s.screens[i])), [false, true], "the first one has no clock");
        s.screens[1].running = false;
        assert!(!s.wanted().seconds, "nobody sees it");
        (s.screens[1].running, s.screens[1].config.status2) = (true, 5);
        assert!(!s.wanted().seconds);

        let mut reading = demo::snapshot(Demo::Normal);
        let (mut with, mut without) = (screen(Config::default()), screen(Config::default()));
        assert!(with.update(Some(&reading), false, true, 0) && without.update(Some(&reading), false, false, 0));
        reading.seconds = Some(57);
        assert!(with.update(Some(&reading), true, true, 1) && !without.update(Some(&reading), true, false, 1));
    }

    #[test]
    fn a_preview_stands_for_its_screen() {
        let mut s = Shared { screens: vec![at(1, 1920, false), at(2, 0, false), at(3, 1920, true)], ..Shared::default() };
        let role = |s: &Shared, id| s.role(s.screen(id).unwrap());
        assert_eq!([1, 2, 3].map(|id| role(&s, id).displays), [2, 1, 2], "the main screen has the engines");
        s.screens[2].config.displays = 1;
        assert_eq!([1, 2, 3].map(|id| role(&s, id).displays), [2, 1, 1], "a preview changes nothing elsewhere");
        s.screens[0].place = None;
        assert_eq!([1, 2].map(|id| role(&s, id).displays), [0, 0], "one screen is left, and one wallpaper without any");
    }

    #[test]
    fn units_come_from_plasma_unless_chosen() {
        let mut s = Shared { screens: vec![at(1, 0, false), at(2, 1920, false)], ..Shared::default() };
        s.facts.units = 2;
        s.screens[1].config.units = 1;
        assert_eq!([0, 1].map(|i| s.settled(&s.screens[i]).units), [2, 1]);
    }

    #[test]
    fn the_screens_share_one_reading() {
        let mut s = Shared { screens: vec![at(1, 0, false), at(2, 1920, false), at(3, 3840, true)], ..Shared::default() };
        assert!(s.wanted().real && s.wanted().cores && !s.wanted().gpu_readings);
        s.screens[1].config = Config { refresh: 5, gpu_readings: true, ..Config::default() };
        s.screens[2].config = Config { refresh: 1, ..Config::default() };
        assert!(s.wanted().gpu_readings);
        assert_eq!(s.period(false), Duration::from_secs(2), "the preview has no say");
        s.screens[0].running = false;
        assert_eq!(s.period(false), Duration::from_secs(5));
        // Only the engine display is left to be seen, which shows no cores.
        (s.screens[0].running, s.screens[1].running, s.screens[2].running) = (true, false, false);
        assert!(!s.wanted().cores && !s.wanted().gpu_readings);
        s.screens[0].running = false;
        assert!(!s.wanted().running);
    }
}
