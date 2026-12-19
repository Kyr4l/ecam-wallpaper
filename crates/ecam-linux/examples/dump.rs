//! Writes the display as SVG: `dump [live|normal|caution|warning]`.
//! `dump bench SECONDS [nogpu]` runs the live engine and reports what it costs.

use ecam_core::{Config, Scene, View};
use ecam_linux::Engine;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::Duration;

static CHANGES: AtomicU32 = AtomicU32::new(0);

fn main() {
    let mode = std::env::args().nth(1).unwrap_or("live".into());
    let engine = Engine::start(|| {
        CHANGES.fetch_add(1, Relaxed);
    })
    .expect("engine starts");
    // Further settings may come from the environment, as in `ECAM="Theme=2 Page=3"`.
    let extra = std::env::var("ECAM").unwrap_or_default().replace(' ', "\n");
    let mut config = Config::parse(&extra);
    config.demo = ["", "normal", "caution", "warning"].iter().position(|m| *m == mode).unwrap_or(0) as i32;
    config.gpu_readings = std::env::args().nth(3).as_deref() != Some("nogpu");
    let screen = engine.add_screen(false);
    engine.configure(screen, config);
    engine.set_profile("balanced");
    engine.set_running(screen, true);
    let mut scene = Scene::default();
    let view = View { width: 1600.0, height: 900.0, dpr: 1.2, ..View::default() };

    if mode == "bench" {
        let secs = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(60);
        std::thread::sleep(Duration::from_secs(5));
        let (cpu, n) = (cpu_seconds(), CHANGES.load(Relaxed));
        std::thread::sleep(Duration::from_secs(secs));
        let cpu = cpu_seconds() - cpu;
        println!("cpu {:.4} % of one core, {} redraws in {secs} s", cpu * 100.0 / secs as f64, CHANGES.load(Relaxed) - n);
        let t = std::time::Instant::now();
        for _ in 0..1000 {
            engine.build(screen, &mut scene, view);
        }
        println!("build {:.1} us, {} vertices, {} runs", t.elapsed().as_secs_f64() * 1e3, scene.vertices.len(), scene.runs.len());
        for l in std::fs::read_to_string("/proc/self/smaps_rollup").unwrap_or_default().lines() {
            if ["Rss:", "Pss:", "Private_Dirty:"].iter().any(|k| l.starts_with(k)) {
                println!("{l}");
            }
        }
        return;
    }

    std::thread::sleep(Duration::from_millis(if mode == "live" { 3500 } else { 300 }));
    engine.build(screen, &mut scene, view);
    let (w, h) = (view.width, view.height);
    println!("<svg xmlns='http://www.w3.org/2000/svg' width='{w}' height='{h}' viewBox='0 0 {w} {h}' shape-rendering='crispEdges'>");
    for t in scene.indices.chunks(3) {
        let v = [t[0], t[1], t[2]].map(|i| scene.vertices[i as usize]);
        // SVG has no per-vertex colour, so drop the antialiasing fringe.
        if v.iter().all(|v| v.rgba[3] == 255) {
            let [r, g, b, _] = v[0].rgba;
            println!("<path fill='rgb({r},{g},{b})' d='M{} {}L{} {}L{} {}z'/>", v[0].x, v[0].y, v[1].x, v[1].y, v[2].x, v[2].y);
        }
    }
    for r in &scene.runs {
        let [red, g, b, _] = r.rgba;
        let t = &scene.text[r.offset as usize..(r.offset + r.len) as usize];
        println!("<text xml:space='preserve' x='{}' y='{}' font-size='{}' fill='rgb({red},{g},{b})' font-family='B612 Mono'>{t}</text>", r.x, r.y, r.size);
    }
    println!("</svg>");
    eprintln!("{:#?}", engine.state(screen));
}

fn cpu_seconds() -> f64 {
    // SAFETY: getrusage fills the zeroed struct.
    let u = unsafe {
        let mut u: libc::rusage = std::mem::zeroed();
        libc::getrusage(libc::RUSAGE_SELF, &mut u);
        u
    };
    let s = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 / 1e6;
    s(u.ru_utime) + s(u.ru_stime)
}
