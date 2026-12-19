//! C interface for the Plasma plugin; see `plasma/plugin/ecam.h`.
//!
//! Every function catches panics, because unwinding into C++ is undefined and
//! aborting would close the user's desktop.

use crate::engine::{Engine, Place, ScreenId};
use crate::gpu::gpu_names;
use ecam_core::{Config, Notices, Role, Scene, TextRun, Vertex, View};
use std::ffi::{CStr, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};

fn guard<T>(fallback: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(fallback)
}

struct Context(*mut c_void);
// SAFETY: the plugin guarantees that `changed` may be called from any thread.
unsafe impl Send for Context {}

/// One screen's picture, and the one before to compare with.
#[derive(Default)]
pub struct SceneBuffer {
    screen: ScreenId,
    scene: Scene,
    before: Scene,
}

/// Parts of the picture that are new; see `ecam_build`.
const SHAPES: u32 = 1;
const TEXT: u32 = 2;

impl SceneBuffer {
    fn build(&mut self, engine: &Engine, view: View) -> u32 {
        // The old picture gives its memory to the next one.
        let Self { scene, before, .. } = self;
        std::mem::swap(&mut scene.vertices, &mut before.vertices);
        std::mem::swap(&mut scene.indices, &mut before.indices);
        std::mem::swap(&mut scene.runs, &mut before.runs);
        std::mem::swap(&mut scene.text, &mut before.text);
        engine.build(self.screen, scene, view);
        let shapes = scene.vertices != before.vertices || scene.indices != before.indices;
        let text = scene.runs != before.runs || scene.text != before.text;
        (u32::from(shapes) * SHAPES) | (u32::from(text) * TEXT)
    }
}

/// What a screen shows, in terms of the settings with the same names.
#[repr(C)]
pub struct RoleData {
    displays: i32,
    page: i32,
    given: bool,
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
/// Both pointers must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ecam_set_running(engine: *const Engine, scene: *const SceneBuffer, on: bool) {
    // SAFETY: promised by the caller.
    let (engine, scene) = unsafe { (&*engine, &*scene) };
    guard((), || engine.set_running(scene.screen, on));
}

/// Where the screen of this scene is. Without `present` it is on none.
///
/// # Safety
/// Both pointers must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ecam_set_place(engine: *const Engine, scene: *const SceneBuffer, present: bool, primary: bool, x: i32, y: i32) {
    // SAFETY: promised by the caller.
    let (engine, scene) = unsafe { (&*engine, &*scene) };
    guard((), || engine.set_place(scene.screen, present.then_some(Place { further: !primary, x, y })));
}

/// Applies `Key=value` lines; what is left out takes its default.
///
/// # Safety
/// The first two pointers must be live, and `settings` a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ecam_configure(engine: *const Engine, scene: *const SceneBuffer, settings: *const c_char) {
    // SAFETY: promised by the caller.
    let (engine, scene, settings) = unsafe { (&*engine, &*scene, CStr::from_ptr(settings)) };
    guard((), || engine.configure(scene.screen, Config::parse(&settings.to_string_lossy())));
}

/// What the screen shows, which may depend on the other screens.
///
/// # Safety
/// Both pointers must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ecam_role(engine: *const Engine, scene: *const SceneBuffer) -> RoleData {
    // SAFETY: promised by the caller.
    let (engine, scene) = unsafe { (&*engine, &*scene) };
    let Role { displays, page, given, .. } = guard(None, || engine.role(scene.screen)).unwrap_or(Role::alone(&Config::default()));
    RoleData { displays, page, given }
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

/// The units that Plasma is set to: 1 IEC, 2 JEDEC, 3 metric.
///
/// # Safety
/// `engine` must be null or a live engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ecam_set_units(engine: *const Engine, units: i32) {
    // SAFETY: promised by the caller.
    if let Some(e) = unsafe { engine.as_ref() } {
        guard((), || e.set_units(units));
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
/// `engine` and `scene` must be null or live, and `out` have room for `size`
/// bytes. Only the GPUs are known without the other two.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ecam_names(engine: *const Engine, scene: *const SceneBuffer, kind: u32, out: *mut u8, size: usize) -> usize {
    // SAFETY: promised by the caller.
    let on = unsafe { engine.as_ref().zip(scene.as_ref()) };
    let names = guard(vec![], || match (kind, on) {
        (0, _) => gpu_names(),
        (1, Some((engine, scene))) => engine.disk_names(scene.screen),
        (2, Some((engine, scene))) => engine.fan_names(scene.screen),
        _ => vec![],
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

/// A picture for one more screen. A `preview` stands for the screen at the same
/// place, and has no say in what is read.
///
/// # Safety
/// `engine` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ecam_scene_new(engine: *const Engine, preview: bool) -> *mut SceneBuffer {
    // SAFETY: promised by the caller.
    let engine = unsafe { &*engine };
    let screen = guard(0, || engine.add_screen(preview));
    Box::into_raw(Box::new(SceneBuffer { screen, ..SceneBuffer::default() }))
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
/// `engine` must be live, `scene` come from `ecam_scene_new` with it, and not
/// be used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ecam_scene_free(engine: *const Engine, scene: *mut SceneBuffer) {
    // SAFETY: promised by the caller; ownership returns to Rust.
    let (engine, scene) = unsafe { (&*engine, Box::from_raw(scene)) };
    guard((), || engine.remove_screen(scene.screen));
}

/// Draws the current state into `scene`. Returns what is new in the picture: 1
/// for the shapes, 2 for the text, 3 for both, 0 for nothing.
///
/// # Safety
/// Both pointers must be live, and `scene` must not be in use elsewhere.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ecam_build(engine: *const Engine, scene: *mut SceneBuffer, width: f32, height: f32, dpr: f32) -> u32 {
    // SAFETY: promised by the caller.
    let (engine, scene) = unsafe { (&*engine, &mut *scene) };
    guard(None, || Some(scene.build(engine, View { width, height, dpr, ..View::default() }))).unwrap_or_else(|| {
        (scene.scene, scene.before) = Default::default();
        SHAPES | TEXT
    })
}

/// The picture of the last `ecam_build`. The pointers stay valid until the
/// next one.
///
/// # Safety
/// `scene` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ecam_scene_data(scene: *const SceneBuffer) -> SceneData {
    // SAFETY: promised by the caller.
    let scene = unsafe { &(*scene).scene };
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
