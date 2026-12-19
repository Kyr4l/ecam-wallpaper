//! C interface for the Plasma plugin; see `plasma/plugin/ecam.h`.
//!
//! Every function catches panics, because unwinding into C++ is undefined and
//! aborting would close the user's desktop.

use crate::engine::Engine;
use crate::gpu::gpu_names;
use ecam_core::{Config, Notices, Scene, TextRun, Vertex, View};
use std::ffi::{CStr, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};

fn guard<T>(fallback: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(fallback)
}

struct Context(*mut c_void);
// SAFETY: the plugin guarantees that `changed` may be called from any thread.
unsafe impl Send for Context {}

/// One display's picture and its own settings.
#[derive(Default)]
pub struct SceneBuffer {
    scene: Scene,
    config: Config,
}

#[repr(C)]
pub struct SceneData {
    vertices: *const Vertex,
    vertex_count: usize,
    indices: *const u16,
    index_count: usize,
    runs: *const TextRun,
    run_count: usize,
    text: *const u8,
    text_len: usize,
}

#[unsafe(no_mangle)]
pub extern "C" fn ecam_start(changed: extern "C" fn(*mut c_void), context: *mut c_void) -> *mut Engine {
    let context = Context(context);
    guard(std::ptr::null_mut(), move || {
        let engine = Engine::start(move || {
            let c = &context;
            changed(c.0);
        });
        engine.map_or(std::ptr::null_mut(), |e| Box::into_raw(Box::new(e)))
    })
}

/// # Safety
/// `engine` must come from `ecam_start` and not be used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ecam_stop(engine: *mut Engine) {
    if !engine.is_null() {
        // SAFETY: ownership returns to Rust, as the caller promises.
        guard((), || drop(unsafe { Box::from_raw(engine) }));
    }
}

/// # Safety
/// `engine` must be null or a live engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ecam_set_running(engine: *const Engine, on: bool) {
    // SAFETY: promised by the caller.
    if let Some(e) = unsafe { engine.as_ref() } {
        guard((), || e.set_running(on));
    }
}

/// Applies `Key=value` lines to the engine, the scene, or both; what is left
/// out takes its default.
///
/// # Safety
/// Both pointers must be null or live, `scene` not in use elsewhere, and
/// `settings` a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ecam_configure(engine: *const Engine, scene: *mut SceneBuffer, settings: *const c_char) {
    if settings.is_null() {
        return;
    }
    // SAFETY: promised by the caller.
    let (engine, scene, settings) = unsafe { (engine.as_ref(), scene.as_mut(), CStr::from_ptr(settings)) };
    guard((), || {
        let config = Config::parse(&settings.to_string_lossy());
        if let Some(s) = scene {
            s.config = config.clone();
        }
        if let Some(e) = engine {
            e.configure(config);
        }
    });
}

/// Unread notifications by kind.
///
/// # Safety
/// `engine` must be null or a live engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ecam_set_notices(engine: *const Engine, messages: u16, mail: u16, other: u16, do_not_disturb: bool) {
    // SAFETY: promised by the caller.
    if let Some(e) = unsafe { engine.as_ref() } {
        guard((), || e.set_notices(Notices { messages, mail, other, do_not_disturb }));
    }
}

/// # Safety
/// `engine` must be null or live, and `name` a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ecam_set_profile(engine: *const Engine, name: *const c_char) {
    // SAFETY: promised by the caller.
    if let (Some(e), false) = (unsafe { engine.as_ref() }, name.is_null()) {
        let name = unsafe { CStr::from_ptr(name) };
        guard((), || e.set_profile(&name.to_string_lossy()));
    }
}

/// The speed that a fan controller asks for, and its highest; 0 if unknown.
///
/// # Safety
/// `engine` must be null or a live engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ecam_set_fan_level(engine: *const Engine, rpm: u32, most: u32) {
    // SAFETY: promised by the caller.
    if let Some(e) = unsafe { engine.as_ref() } {
        guard((), || e.set_fan_level((rpm > 0 && most > 0).then_some((rpm, most))));
    }
}

/// `units` holds one unit name per line.
///
/// # Safety
/// `engine` must be null or live, and `units` a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ecam_set_failed_units(engine: *const Engine, units: *const c_char) {
    // SAFETY: promised by the caller.
    if let (Some(e), false) = (unsafe { engine.as_ref() }, units.is_null()) {
        let units = unsafe { CStr::from_ptr(units) };
        guard((), || {
            let units = units.to_string_lossy();
            e.set_failed_units(units.lines().filter(|l| !l.is_empty()).map(str::to_owned).collect());
        });
    }
}

/// Writes the names of the GPUs (0), disks (1) or fans (2), one per line, and
/// returns their length. Names that do not fit into `size` bytes are left out.
///
/// # Safety
/// `engine` must be null or live, and `out` have room for `size` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ecam_names(engine: *const Engine, kind: u32, out: *mut u8, size: usize) -> usize {
    // SAFETY: promised by the caller.
    let engine = unsafe { engine.as_ref() };
    let names = guard(vec![], || match kind {
        0 => gpu_names(),
        1 => engine.map(Engine::disk_names).unwrap_or_default(),
        _ => engine.map(Engine::fan_names).unwrap_or_default(),
    });
    let mut text = String::new();
    for n in names {
        if text.len() + n.len() < size {
            text += &n;
            text.push('\n');
        }
    }
    if !out.is_null() {
        // SAFETY: `text` is at most `size` bytes long.
        unsafe { std::ptr::copy_nonoverlapping(text.as_ptr(), out, text.len()) };
    }
    text.len()
}

#[unsafe(no_mangle)]
pub extern "C" fn ecam_scene_new() -> *mut SceneBuffer {
    Box::into_raw(Box::default())
}

/// Someone chose a page, so present alerts no longer call up theirs.
///
/// # Safety
/// `scene` must be null or live, and not in use elsewhere.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ecam_choose_page(scene: *mut SceneBuffer) {
    // SAFETY: promised by the caller.
    if let Some(s) = unsafe { scene.as_mut() } {
        s.scene.choose_page();
    }
}

/// # Safety
/// `scene` must come from `ecam_scene_new` and not be used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ecam_scene_free(scene: *mut SceneBuffer) {
    if !scene.is_null() {
        // SAFETY: ownership returns to Rust, as the caller promises.
        drop(unsafe { Box::from_raw(scene) });
    }
}

/// Draws the current state into `scene`. The returned pointers stay valid
/// until the scene is built again or freed.
///
/// # Safety
/// Both pointers must be live, and `scene` must not be in use elsewhere.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ecam_build(engine: *const Engine, scene: *mut SceneBuffer, width: f32, height: f32, dpr: f32) -> SceneData {
    // SAFETY: promised by the caller.
    let (engine, SceneBuffer { scene, config }) = unsafe { (&*engine, &mut *scene) };
    let ok = guard(false, || {
        engine.build(scene, config, View { width, height, dpr, ..View::default() });
        true
    });
    if !ok {
        *scene = Scene::default();
    }
    SceneData {
        vertices: scene.vertices.as_ptr(),
        vertex_count: scene.vertices.len(),
        indices: scene.indices.as_ptr(),
        index_count: scene.indices.len(),
        runs: scene.runs.as_ptr(),
        run_count: scene.runs.len(),
        text: scene.text.as_ptr(),
        text_len: scene.text.len(),
    }
}
