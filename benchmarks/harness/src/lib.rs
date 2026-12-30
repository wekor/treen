//! The GPUI window, input, frame loop and measurements shared by the benchmark apps.

#[cfg(feature = "hover")]
pub mod hover;
#[cfg(feature = "memory")]
pub mod memory;
pub mod shared;
mod spec;
#[cfg(feature = "tabs")]
pub mod tabs;

pub use spec::*;

use gpui::*;
use serde_json::json;
use std::{io::Write as _, time::Instant};

pub const WIDTH: f32 = 1200.;
pub const HEIGHT: f32 = 800.;
/// Frames drawn before measuring, so caches, atlases and lazy state settle.
pub const WARMUP: usize = 120;
pub const FRAMES: usize = 600;

/// Some themes resolve the system font during setup. Charge this work to
/// startup for both libraries before comparing the first component draw.
#[cfg(any(feature = "tabs", feature = "hover"))]
fn resolve_system_font(app: &mut HeadlessAppContext) {
    app.update(|cx| cx.text_system().resolve_font(&font(".SystemUIFont")));
}

#[cfg(all(any(feature = "tabs", feature = "hover"), not(feature = "memory")))]
pub fn cpu_ns() -> Option<u128> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        use rustix::time::{ClockId, clock_gettime};
        let time = clock_gettime(ClockId::ProcessCPUTime);
        Some(std::time::Duration::try_from(time).ok()?.as_nanos())
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    None
}

#[cfg(all(any(feature = "tabs", feature = "hover"), not(feature = "memory")))]
/// Physical footprint in bytes where the process API exposes it.
pub fn footprint() -> Option<u64> {
    #[cfg(target_os = "macos")]
    {
        let mut usage = std::mem::MaybeUninit::<libc::rusage_info_v0>::uninit();
        // SAFETY: V0 matches the output buffer. The kernel initializes it on success.
        unsafe {
            if libc::proc_pid_rusage(libc::getpid(), libc::RUSAGE_INFO_V0, usage.as_mut_ptr().cast()) == 0 {
                return Some(usage.assume_init().ri_phys_footprint);
            }
        }
    }
    None
}

/// Work for the window after the scene's borrow ends: dispatching input re-enters the view.
pub type After = Option<Box<dyn FnOnce(&mut Window, &mut App)>>;

/// One page of one library. The host calls `render` every frame it is notified.
pub trait Scene: 'static {
    fn render(&mut self, frame: usize, window: &mut Window, cx: &mut Context<Host>) -> AnyElement;

    /// Once, after the first frame: focus an input, open a menu, hover the content.
    fn setup(&mut self, _window: &mut Window, _cx: &mut Context<Host>) -> After {
        None
    }

    /// Before each frame. State that follows the frame number belongs in `render`; use this for
    /// input and for library calls such as opening a dialog.
    fn step(&mut self, _frame: usize, _window: &mut Window, _cx: &mut Context<Host>) -> After {
        None
    }

    /// Whether the page re-renders every frame. A scene driven only by input (scrolling, typing)
    /// returns false and must dispatch input from `step` every frame.
    fn redraw(&self) -> bool {
        true
    }
}

/// The root view of each app; each library wraps it in its own root.
pub struct Host {
    frame: usize,
    scene: Box<dyn Scene>,
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame = self.frame;
        div().size_full().child(self.scene.render(frame, window, cx))
    }
}

#[derive(Clone, Copy)]
pub struct Args {
    pub scene: &'static str,
    /// Quit right after the first frame and print its time.
    startup: Option<Instant>,
}

/// Filter before opening a window so unsupported comparisons cannot produce a timing.
pub fn args(supports: fn(&str) -> bool) -> Args {
    let start = Instant::now();
    let mut args = std::env::args().skip(1);
    let first = args.next();
    let scenes = SCENES.iter().filter(|s| supports(s.name));
    if first.as_deref() == Some("--list") {
        for spec in scenes {
            println!("{} {}", spec.name, spec.group);
        }
        std::process::exit(0);
    }
    let names = scenes.map(|s| s.name);
    let scene = names.clone().find(|&name| Some(name) == first.as_deref());
    match (scene, args.next().as_deref(), args.next()) {
        (Some(scene), None, None) => Args { scene, startup: None },
        (Some(scene), Some("startup"), None) => Args {
            scene,
            startup: Some(start),
        },
        _ => {
            eprintln!(
                "expected <scene> [startup] or --list\nscenes: {}",
                names.collect::<Vec<_>>().join(" ")
            );
            std::process::exit(2);
        }
    }
}

pub fn window_options(cx: &App) -> WindowOptions {
    // Pin the primary display. Without a display id macOS opens the window on the screen that has
    // focus, so the refresh rate would depend on where the user last clicked.
    let display = cx.primary_display().map(|display| display.id());
    let bounds = Bounds::centered(display, size(px(WIDTH), px(HEIGHT)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        display_id: display,
        titlebar: Some(TitlebarOptions {
            title: Some("bench".into()),
            ..Default::default()
        }),
        focus: true,
        show: true,
        ..Default::default()
    }
}

/// Build the host inside the library's window builder and start the frame loop.
pub fn host(scene: Box<dyn Scene>, args: Args, window: &mut Window, cx: &mut Context<Host>) -> Host {
    let view = cx.entity();
    window.on_next_frame(move |window, cx| {
        if let Some(start) = args.startup {
            let ms = start.elapsed().as_secs_f64() * 1000.;
            println!("{}", json!({ "scene": args.scene, "first_frame_ms": ms }));
            cx.quit();
            return;
        }
        let after = view.update(cx, |host, cx| host.scene.setup(window, cx));
        if let Some(after) = after {
            after(window, cx);
        }
        window.refresh();
        schedule(window, 0, args.scene, view, None);
    });
    Host { frame: 0, scene }
}

// --- input helpers for `setup` and `step` ---

pub fn content_center() -> Point<Pixels> {
    point(px(WIDTH / 2.), px(HEIGHT / 2.))
}

pub fn key(keystroke: &'static str) -> After {
    let keystroke = Keystroke::parse(keystroke).expect("valid keystroke");
    Some(Box::new(move |window, cx| {
        window.dispatch_keystroke(keystroke, cx);
    }))
}

/// 20 letters, then 20 backspaces, so the text stays the same length and both edit paths run.
pub fn typing(frame: usize) -> After {
    key(if frame % 40 < 20 {
        ["a", "b", "c", "d", "e"][frame % 5]
    } else {
        "backspace"
    })
}

pub const SCROLL_STEP: f32 = 24.;

/// Scroll down by `SCROLL_STEP` at the centre of the content.
pub fn scroll() -> After {
    input(PlatformInput::Scroll(ScrollEvent {
        position: content_center(),
        delta: ScrollDelta::Pixels(point(px(0.), px(-SCROLL_STEP))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        source: ScrollSource::Pointer,
    }))
}

pub fn hover(position: Point<Pixels>) -> After {
    input(PlatformInput::MouseMove(MouseMoveEvent {
        position,
        pressed_button: None,
        modifiers: Modifiers::default(),
    }))
}

fn input(event: PlatformInput) -> After {
    Some(Box::new(move |window, cx| {
        window.dispatch_event(event, cx);
    }))
}

// --- frame loop and report ---

struct Measure {
    started: Instant,
    last: Instant,
    intervals_us: Vec<u64>,
    baseline: FrameDurationSnapshot,
}

// Each callback owns the samples until it hands them to the next frame.
fn schedule(window: &Window, frame: usize, scene: &'static str, view: Entity<Host>, mut measure: Option<Box<Measure>>) {
    window.on_next_frame(move |window, cx| {
        if let Some(m) = &mut measure {
            let now = Instant::now();
            m.intervals_us.push((now - m.last).as_micros() as u64);
            m.last = now;
            if m.intervals_us.len() == FRAMES {
                report(scene, m, window);
                // Ongoing animations can keep the event loop alive after quit.
                std::io::stdout().flush().expect("write measurements");
                std::process::exit(0);
            }
        } else if frame == WARMUP {
            let now = Instant::now();
            measure = Some(Box::new(Measure {
                started: now,
                last: now,
                intervals_us: Vec::with_capacity(FRAMES),
                baseline: window.frame_duration_snapshot(),
            }));
        }
        let after = view.update(cx, |host, cx| {
            host.frame = frame;
            if host.scene.redraw() {
                cx.notify();
            }
            host.scene.step(frame, window, cx)
        });
        if let Some(after) = after {
            after(window, cx);
        }
        schedule(window, frame + 1, scene, view, measure);
    });
}

fn report(scene: &str, m: &mut Measure, window: &Window) {
    let mut draw = window.frame_duration_snapshot().draw_duration_histogram;
    draw.subtract(&m.baseline.draw_duration_histogram)
        .expect("histograms only grow");
    m.intervals_us.sort_unstable();
    let interval = |q: f64| m.intervals_us[((FRAMES - 1) as f64 * q).round() as usize];
    let us = |ns: u64| ns as f64 / 1000.;
    let result = json!({
        "scene": scene,
        "frames": m.intervals_us.len(),
        "wall_s": (m.last - m.started).as_secs_f64(),
        "interval_p50_us": interval(0.5),
        "interval_p95_us": interval(0.95),
        "interval_max_us": interval(1.0),
        "draws": draw.len(),
        "draw_p50_us": us(draw.value_at_quantile(0.5)),
        "draw_p95_us": us(draw.value_at_quantile(0.95)),
        "draw_p99_us": us(draw.value_at_quantile(0.99)),
        "draw_max_us": us(draw.max()),
    });
    println!("{result}");
}
