//! Native half of the Android live wallpaper. Java collects the readings and
//! owns the canvas; the rules and the layout live here. See `Native.java`.
//!
//! Everything runs on the app's main thread. Panics are caught, because
//! unwinding into the Java runtime is not allowed.

use ecam_core::demo::Demo;
use ecam_core::phone::{Config, Dial, Phone, PhoneMonitor, PhoneView};
use ecam_core::{Alert, Scene};
use jni_sys::{JNIEnv, jboolean, jclass, jfloat, jfloatArray, jint, jintArray, jcharArray, jlong, jlongArray, jshortArray, jsize};
use std::fs::File;
use std::os::unix::fs::FileExt;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Number of readings passed by Java, in the order of `phone()`.
const VALUES: usize = 28;
/// Number of settings passed by Java, in the order of `config()`.
const SETTINGS: usize = 27;

#[derive(Default)]
struct State {
    monitor: PhoneMonitor,
    config: Config,
    /// What is on screen; `None` before the first reading.
    shown: Option<(Phone, Vec<Alert>)>,
    demo: i32,
    scene: Scene,
    text: Vec<u16>,
    clocks: Vec<File>,
    max_mhz: u32,
}

fn guard<T>(fallback: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(fallback)
}

fn khz(f: &File) -> Option<u32> {
    let mut buf = [0; 16];
    let n = f.read_at(&mut buf, 0).ok()?;
    std::str::from_utf8(&buf[..n]).ok()?.trim().parse().ok()
}

impl State {
    fn new() -> Self {
        let open = |i: u32, file: &str| File::open(format!("/sys/devices/system/cpu/cpufreq/policy{i}/{file}")).ok();
        let max = (0..16).filter_map(|i| khz(&open(i, "cpuinfo_max_freq")?)).max().unwrap_or(0);
        Self {
            clocks: (0..16).filter_map(|i| open(i, "scaling_cur_freq")).collect(),
            max_mhz: max / 1000,
            ..Self::default()
        }
    }

    /// Returns whether anything visible changed.
    fn update(&mut self, v: &[i64; VALUES], demo: i32) -> bool {
        if demo != self.demo {
            (self.demo, self.monitor) = (demo, PhoneMonitor::default());
        }
        let mut phone = match demo {
            1 => Phone::demo(Demo::Normal),
            2 => Phone::demo(Demo::Caution),
            3 => Phone::demo(Demo::Warning),
            _ => {
                let mut p = phone(v);
                p.mhz = self.clocks.iter().filter_map(khz).max().map(|k| k / 1000);
                p.max_mhz = self.max_mhz;
                p
            }
        };
        phone.quantize();
        if demo != 0 {
            self.monitor.update(&phone, &self.config); // Skip the confirmation delay.
        }
        let next = Some((phone.clone(), self.monitor.update(&phone, &self.config)));
        let changed = self.shown != next;
        self.shown = next;
        changed
    }

    /// Returns the sizes of the result: vertices, indices, runs, characters.
    fn build(&mut self, view: PhoneView) -> Option<[usize; 4]> {
        let (phone, alerts) = self.shown.as_ref()?;
        self.scene.build_phone(phone, alerts, &self.config, view);
        // Java addresses text in UTF-16 units.
        self.text.clear();
        for r in &mut self.scene.runs {
            let start = self.text.len();
            self.text.extend(self.scene.text[r.offset as usize..(r.offset + r.len) as usize].encode_utf16());
            (r.offset, r.len) = (start as u32, (self.text.len() - start) as u32);
        }
        let s = &self.scene;
        let sizes = [s.vertices.len(), s.indices.len(), s.runs.len(), self.text.len()];
        sizes.iter().all(|&n| n <= 0xffff).then_some(sizes)
    }
}

fn phone(v: &[i64; VALUES]) -> Phone {
    let on = |i: usize| v[i] != 0;
    Phone {
        thermal: u16::try_from(v[0]).ok(),
        thermal_status: v[1].clamp(0, 6) as u8,
        bat_percent: v[2].clamp(0, 100) as u8,
        bat_decidegrees: v[3] as i32,
        bat_milliwatts: v[4].max(0) as u32,
        charging: on(5),
        plugged: on(6),
        bat_healthy: on(7),
        mem_used_mib: v[8].max(0) as u32,
        mem_total_mib: v[9].max(0) as u32,
        mem_low: on(10),
        disk_used_mib: v[11].max(0) as u32,
        disk_total_mib: v[12].max(0) as u32,
        wifi: on(13),
        mobile: on(14),
        bluetooth: on(15),
        airplane: on(16),
        saver: on(17),
        rx_bps: v[18].max(0) as u64,
        tx_bps: v[19].max(0) as u64,
        uptime_min: v[20].max(0) as u32,
        vpn: on(21),
        do_not_disturb: on(22),
        calls: v[23].clamp(0, 999) as u16,
        messages: v[24].clamp(0, 999) as u16,
        mail: v[25].clamp(0, 999) as u16,
        alarm: u16::try_from(v[26]).ok(),
        signal: i16::try_from(v[27]).ok().filter(|&s| s < 0),
        ..Phone::default()
    }
}

fn config(v: &[i32; SETTINGS]) -> Config {
    let on = |i: usize| v[i] != 0;
    let dial = |n: &i32| match n {
        1 => Some(Dial::Thermal),
        2 => Some(Dial::Clock),
        3 => Some(Dial::BatTemp),
        4 => Some(Dial::Battery),
        5 => Some(Dial::Memory),
        6 => Some(Dial::Storage),
        7 => Some(Dial::Signal),
        _ => None,
    };
    Config {
        size: v[0] as f32 / 100.0,
        columns: v[1].clamp(0, 4) as u8,
        dials: v[2..8].iter().filter_map(dial).collect(),
        bars: [on(8), on(9), on(10), on(11)],
        messages: on(12),
        footer: on(13),
        theme: v[14].clamp(0, 3) as u8,
        brightness: v[15] as f32 / 100.0,
        weight: [0.7, 1.0, 1.6][v[16].clamp(0, 2) as usize],
        bat_low: v[17] as f32,
        bat_hot: v[18] as f32,
        disk_high: v[19] as f32,
        vpn_alert: on(20),
        quiet: on(21),
        show_calls: on(22),
        show_messages: on(23),
        show_mail: on(24),
        show_vpn: on(25),
        show_alarm: on(26),
    }
}

macro_rules! jni {
    ($env:ident . $f:ident ( $($a:expr),* )) => {
        if let Some(f) = (**$env).$f { f($env, $($a),*) }
    };
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_kyr4l_ecam_Native_create(_: *mut JNIEnv, _: jclass) -> jlong {
    guard(0, || Box::into_raw(Box::new(State::new())) as jlong)
}

/// # Safety
/// `state` must come from `create` and not be used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_kyr4l_ecam_Native_destroy(_: *mut JNIEnv, _: jclass, state: jlong) {
    if state != 0 {
        // SAFETY: ownership returns to Rust, as the caller promises.
        guard((), || drop(unsafe { Box::from_raw(state as *mut State) }));
    }
}

/// # Safety
/// `state` must be live and `values` an array of at least `VALUES` longs.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_kyr4l_ecam_Native_update(env: *mut JNIEnv, _: jclass, state: jlong, values: jlongArray, demo: jint) -> jboolean {
    let mut v = [0; VALUES];
    // SAFETY: promised by the caller; the copy is bounded by `v`.
    let state = unsafe {
        jni!(env.GetLongArrayRegion(values, 0, VALUES as jsize, v.as_mut_ptr()));
        &mut *(state as *mut State)
    };
    guard(false, || state.update(&v, demo)).into()
}

/// # Safety
/// `state` must be live and `values` an array of at least `SETTINGS` ints.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_kyr4l_ecam_Native_configure(env: *mut JNIEnv, _: jclass, state: jlong, values: jintArray) {
    let mut v = [0; SETTINGS];
    // SAFETY: promised by the caller; the copy is bounded by `v`.
    let state = unsafe {
        jni!(env.GetIntArrayRegion(values, 0, SETTINGS as jsize, v.as_mut_ptr()));
        &mut *(state as *mut State)
    };
    guard((), || state.config = config(&v));
}

/// Lays the display out and returns four 16-bit sizes, or 0 without data.
///
/// # Safety
/// `state` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_kyr4l_ecam_Native_build(_: *mut JNIEnv, _: jclass, state: jlong, width: jfloat, top: jfloat, bottom: jfloat) -> jlong {
    // SAFETY: promised by the caller.
    let state = unsafe { &mut *(state as *mut State) };
    let sizes = guard(None, || state.build(PhoneView { width, top, bottom }));
    sizes.map_or(0, |s| s.iter().fold(0, |acc, &n| acc << 16 | n as jlong))
}

/// Copies the result of `build` out.
///
/// # Safety
/// `state` must be live and the arrays large enough for the sizes `build`
/// returned; Java throws, and nothing is written, if one is not.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn Java_io_github_kyr4l_ecam_Native_copy(
    env: *mut JNIEnv,
    _: jclass,
    state: jlong,
    points: jfloatArray,
    colors: jintArray,
    indices: jshortArray,
    places: jfloatArray,
    spans: jintArray,
    text: jcharArray,
) {
    // SAFETY: promised by the caller.
    let state = unsafe { &*(state as *const State) };
    let argb = |c: [u8; 4]| i32::from_be_bytes([c[3], c[0], c[1], c[2]]);
    let s = &state.scene;
    let Some((p, c, at, span)) = guard(None, || {
        let p: Vec<f32> = s.vertices.iter().flat_map(|v| [v.x, v.y]).collect();
        let c: Vec<i32> = s.vertices.iter().map(|v| argb(v.rgba)).collect();
        let at: Vec<f32> = s.runs.iter().flat_map(|r| [r.x, r.y, r.size]).collect();
        let span: Vec<i32> = s.runs.iter().flat_map(|r| [r.offset as i32, r.len as i32, argb(r.rgba)]).collect();
        Some((p, c, at, span))
    }) else {
        return;
    };
    // SAFETY: each length matches its source, and Java checks the target. An
    // exception from one call makes the next ones illegal, hence the check.
    unsafe {
        let failed = || (**env).ExceptionCheck.is_some_and(|f| f(env) != 0);
        jni!(env.SetFloatArrayRegion(points, 0, p.len() as jsize, p.as_ptr()));
        if failed() { return }
        jni!(env.SetIntArrayRegion(colors, 0, c.len() as jsize, c.as_ptr()));
        if failed() { return }
        jni!(env.SetShortArrayRegion(indices, 0, s.indices.len() as jsize, s.indices.as_ptr().cast()));
        if failed() { return }
        jni!(env.SetFloatArrayRegion(places, 0, at.len() as jsize, at.as_ptr()));
        if failed() { return }
        jni!(env.SetIntArrayRegion(spans, 0, span.len() as jsize, span.as_ptr()));
        if failed() { return }
        jni!(env.SetCharArrayRegion(text, 0, state.text.len() as jsize, state.text.as_ptr()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redraws_only_on_visible_change_and_never_without_data() {
        let mut s = State::default();
        let view = PhoneView { width: 1080.0, top: 134.0, bottom: 1340.0 };
        assert!(s.build(view).is_none());
        let mut v = [0; VALUES];
        (v[2], v[3], v[7], v[9], v[12]) = (80, 250, 1, 8000, 1000);
        assert!(s.update(&v, 0));
        assert!(!s.update(&v, 0));
        v[18] = 40; // bytes per second: rounds to 0 KB/s
        assert!(!s.update(&v, 0));
        v[2] = 79;
        assert!(s.update(&v, 0));
        let [vertices, _, runs, chars] = s.build(view).unwrap();
        assert!(vertices > 100 && runs > 20 && chars > 100);
        // The degree sign is two bytes but one UTF-16 unit.
        let r = s.scene.runs.last().unwrap();
        assert_eq!((r.offset + r.len) as usize, chars);
    }
}
