//! Measure linked hover, sustained drags, accessibility and optional GPU submission.
//! Run one case per process. See benchmarks/README.md for inputs and output units.
use gpui::*;
use harness::{FRAMES, WARMUP, hover::panel_size};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
    time::Instant,
};
use treen_ui::{ChartData, ChartLayer, ChartView, ChartViewport, LayerChart};

#[cfg(feature = "memory")]
#[global_allocator]
static ALLOCATOR: harness::memory::CountingAllocator<std::alloc::System> =
    harness::memory::CountingAllocator::new(std::alloc::System);

struct Panels(Vec<ChartView<ChartData>>);

impl Render for Panels {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_wrap()
            .content_start()
            .children(self.0.clone())
    }
}

// The test window owns its renderer. Keep access to its per-submission counters.
#[derive(Clone)]
struct Renderer(Rc<RefCell<Box<dyn PlatformHeadlessRenderer>>>);
impl PlatformHeadlessRenderer for Renderer {
    fn sprite_atlas(&self) -> Arc<dyn PlatformAtlas> {
        self.0.borrow().sprite_atlas()
    }
    fn render_scene(&mut self, scene: &Scene, size: Size<DevicePixels>) -> Result<()> {
        self.0.borrow_mut().render_scene(scene, size)
    }
    fn render_scene_to_image(&mut self, scene: &Scene, size: Size<DevicePixels>) -> Result<image::RgbaImage> {
        self.0.borrow_mut().render_scene_to_image(scene, size)
    }
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1).filter(|s| s != "--bench");
    let case = args.next().unwrap_or_else(|| "shared".to_owned());
    let exact = case.ends_with("-exact");
    let mode = case.strip_suffix("-exact").unwrap_or(&case).to_owned();
    let n: usize = args.next().unwrap_or_else(|| "2048".to_owned()).parse()?;
    let count: usize = args.next().unwrap_or_else(|| "12".to_owned()).parse()?;
    assert!(matches!(
        mode.as_str(),
        "shared" | "separate" | "off" | "brush" | "pan" | "a11y" | "control" | "gpu"
    ));
    assert!(n > 1 && (1..=12).contains(&count));
    let builds: Rc<Vec<_>> = Rc::new((0..count).map(|_| Cell::new(0usize)).collect());
    let tooltip = Rc::new(Cell::new(None));
    let end = (n - 1) as f64;
    let mount = |cx: &mut App| {
        treen_theme::init(cx);
        cx.set_reduce_motion(true);
        let global = ChartViewport::new(0., end, cx);
        if mode == "pan" {
            global.set_range(end * 0.25, end * 0.75, cx);
        }
        let mut panels = Panels(Vec::new());
        for id in 0..count {
            let view = match mode.as_str() {
                "off" => None,
                "separate" => Some(ChartViewport::new(0., end, cx)),
                _ => Some(global.clone()),
            };
            let data = ChartData::bounded(
                n,
                (0..n).map(|i| {
                    let wave = 35. * (i as f64 / n as f64 * 14. + id as f64).sin();
                    (i, 60. + wave.round() + (i + 1) as f64 / (n as f64 * 2.))
                }),
                cx,
            );
            let builds = builds.clone();
            let tooltip = tooltip.clone();
            let panel = ChartView::new(
                data,
                move |data, _| {
                    builds[id].set(builds[id].get() + 1);
                    let active = tooltip.clone();
                    let layer = ChartLayer::line("Value", data);
                    let chart = LayerChart::new(("test", id))
                        .layer(if exact { layer.sample_buckets(0) } else { layer })
                        .accessibility_label("Benchmark data")
                        .x_tick_count(7)
                        .y_domain(0, 120)
                        .y_tick_format(|v| format!("{v:.2}"))
                        .value_format(move |v| {
                            active.set(Some((id, v)));
                            format!("{v:.2}")
                        })
                        .size_full();
                    match &view {
                        Some(v) => chart.viewport(v),
                        None => chart.x_domain(0., end),
                    }
                    .into_any_element()
                },
                cx,
            );
            panels.0.push(panel_size(panel));
        }
        (panels, global)
    };
    let viewport = size(px(1080.), px(800.));
    let pos = |i: usize| point(px(if i.is_multiple_of(2) { 100. } else { 255. }), px(97.));
    if matches!(mode.as_str(), "control" | "a11y") {
        let mut app = TestAppContext::single();
        let (panels, _) = app.update(mount);
        let (_, cx) = app.add_window_view(move |_, _| panels);
        cx.simulate_resize(viewport);
        cx.simulate_scale_factor_change(2.);
        if mode == "a11y" {
            cx.simulate_accessibility_activation();
        }
        measure(&case, n, &builds, None, |i| {
            cx.simulate_mouse_move(pos(i), None, Modifiers::default());
            cx.run_until_parked();
            Ok(())
        })?;
        if mode == "a11y" {
            let tree = cx.update(|w, _| w.debug_a11y_tree_json().expect("missing accessibility tree"));
            assert!(tree.matches("Benchmark data").count() >= count);
        }
        return Ok(());
    }
    let gpu = if mode == "gpu" {
        Some(Renderer(Rc::new(RefCell::new(
            gpui_platform::current_headless_renderer()?.expect("missing GPU renderer"),
        ))))
    } else {
        None
    };
    let renderer = gpu.clone();
    let mut app = HeadlessAppContext::with_platform(gpui_platform::bench_text_system(), Arc::new(()), move || {
        Ok(renderer.clone().map(|g| Box::new(g) as _))
    });
    let (panels, global) = app.update(mount);
    let window = app.open_window(viewport, |_, cx| cx.new(|_| panels))?.into();
    app.simulate_window_scale_factor_change(window, 2.);
    app.run_until_parked();
    let dragging = matches!(mode.as_str(), "pan" | "brush");
    let modifiers = Modifiers {
        shift: mode == "brush",
        ..Default::default()
    };
    let start = point(px(170.), px(97.));
    if dragging {
        app.update_window(window, |_, w, cx| {
            w.simulate_mouse_move(start, cx);
            w.dispatch_event(
                PlatformInput::MouseDown(MouseDownEvent {
                    position: start,
                    modifiers,
                    button: MouseButton::Left,
                    click_count: 1,
                    ..Default::default()
                }),
                cx,
            );
        })?;
        app.run_until_parked();
    }
    measure(&case, n, &builds, gpu.as_ref(), |i| {
        let prev = tooltip.take();
        let before = app.update(|cx| (global.range(cx), global.selection(cx)));
        app.update_window(window, |_, w, cx| {
            if dragging {
                w.dispatch_event(
                    PlatformInput::MouseMove(MouseMoveEvent {
                        position: pos(i),
                        modifiers,
                        pressed_button: Some(MouseButton::Left),
                    }),
                    cx,
                );
            } else {
                w.simulate_mouse_move(pos(i), cx);
            }
        })?;
        app.run_until_parked();
        if let Some(gpu) = &gpu {
            // A headless test frame stops after painting. Explicitly submit exactly one scene per input.
            app.update_window(window, |_, w, _| {
                gpu.0
                    .borrow_mut()
                    .render_scene(w.rendered_scene(), viewport.to_device_pixels(2.))
            })??;
        }
        if dragging {
            assert_ne!(before, app.update(|cx| (global.range(cx), global.selection(cx))));
        } else {
            let current = tooltip.get().expect("no tooltip");
            assert_eq!(current.0, 0);
            assert_ne!(prev, Some(current));
            if mode == "shared" {
                assert!(app.update(|cx| global.cursor(cx)).is_some());
            }
        }
        Ok(())
    })?;
    if dragging {
        app.update_window(window, |_, w, cx| {
            w.dispatch_event(
                PlatformInput::MouseUp(MouseUpEvent {
                    position: pos(FRAMES - 1),
                    modifiers,
                    button: MouseButton::Left,
                    click_count: 1,
                }),
                cx,
            );
        })?;
    }
    Ok(())
}

fn measure(
    mode: &str,
    n: usize,
    builds: &[Cell<usize>],
    gpu: Option<&Renderer>,
    mut step: impl FnMut(usize) -> Result<()>,
) -> Result<()> {
    let count = builds.len();
    // Keep the producer from running hundreds of frames ahead of the GPU.
    // Poll GPUI in batches, since it reports completed submissions together.
    const BATCH: usize = 3;
    for i in 0..WARMUP {
        step(i)?;
        if let Some(gpu) = gpu
            && ((i + 1).is_multiple_of(BATCH) || i + 1 == WARMUP)
        {
            gpu.0.borrow_mut().take_gpu_stats()?;
        }
    }
    let mut stats = GpuStats::default();
    if gpu.is_some() {
        stats.frame_times.reserve(FRAMES);
    }
    for n in builds.iter() {
        n.set(0);
    }
    let mut elapsed = Vec::with_capacity(FRAMES);
    #[cfg(feature = "memory")]
    let before = harness::memory::stats();
    #[cfg(not(feature = "memory"))]
    let before = harness::cpu_ns().unwrap();
    for i in 0..FRAMES {
        let t = Instant::now();
        step(i)?;
        if let Some(gpu) = gpu
            && ((i + 1).is_multiple_of(BATCH) || i + 1 == FRAMES)
        {
            let mut batch = gpu.0.borrow_mut().take_gpu_stats()?;
            stats.frame_times.append(&mut batch.frame_times);
            stats
                .vertex_shader_invocations
                .append(&mut batch.vertex_shader_invocations);
            stats
                .fragment_shader_invocations
                .append(&mut batch.fragment_shader_invocations);
        }
        elapsed.push(t.elapsed().as_nanos());
    }
    #[cfg(feature = "memory")]
    let (cost, allocs, total) = {
        let after = harness::memory::stats();
        (
            (after.allocated_bytes - before.allocated_bytes) as u128 / FRAMES as u128,
            (after.allocations - before.allocations) as u128 / FRAMES as u128,
            after.live_bytes(),
        )
    };
    #[cfg(not(feature = "memory"))]
    let (cost, allocs, total) = (
        (harness::cpu_ns().unwrap() - before) / FRAMES as u128,
        0,
        harness::footprint().unwrap(),
    );
    if gpu.is_some() {
        let times = &mut stats.frame_times;
        assert_eq!(times.len(), FRAMES, "expected one GPU draw per input");
        times.sort_unstable();
        let avg = |counts: &[u64]| counts.iter().sum::<u64>().checked_div(counts.len() as u64);
        eprintln!(
            "GPU draws={} p50={}ns p95={}ns mean vertex={:?} fragment={:?}",
            times.len(),
            times[times.len() / 2].as_nanos(),
            times[times.len() * 95 / 100].as_nanos(),
            avg(&stats.vertex_shader_invocations),
            avg(&stats.fragment_shader_invocations)
        );
    }
    elapsed.sort_unstable();
    let all = builds.iter().map(Cell::get).sum::<usize>();
    let touched = builds.iter().filter(|b| b.get() > 0).count();
    println!(
        "{mode},{n},{count},{cost},{allocs},{total},{},{},{touched},{},{}",
        elapsed[FRAMES / 2],
        elapsed[FRAMES * 95 / 100],
        builds[0].get() as f64 / FRAMES as f64,
        all as f64 / FRAMES as f64
    );
    Ok(())
}
