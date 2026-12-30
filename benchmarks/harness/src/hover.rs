//! Measure chart mounts and dirty-window redraws from GPUI pointer dispatch.

mod charts;

use crate::{CHART_POINTS, CHARTS, FRAMES, WARMUP};
pub use charts::{Kind, candle};
use gpui::*;
use std::{cell::Cell, rc::Rc};

#[cfg(not(feature = "memory"))]
use crate::cpu_ns;
#[cfg(feature = "memory")]
use crate::memory::stats;

const PANEL_WIDTH: f32 = 360.;

pub fn panel_size<T: Styled>(element: T) -> T {
    element.w(px(PANEL_WIDTH)).h(px(200.)).flex_none()
}

#[derive(Default)]
struct Trace {
    builds: Cell<usize>,
    tooltip: Cell<Option<(usize, f64)>>,
}

#[derive(Clone)]
pub struct Series {
    pub id: usize,
    pub kind: Kind,
    pub rows: Rc<[(SharedString, f64)]>,
    trace: Rc<Trace>,
    build: fn(&Series) -> AnyElement,
}

impl Series {
    pub fn chart(&self) -> AnyElement {
        self.trace.builds.set(self.trace.builds.get() + 1);
        (self.build)(self)
    }

    pub fn formatter(&self) -> impl Fn(f64) -> String + use<> {
        let id = self.id;
        let trace = self.trace.clone();
        move |value| {
            // Axis ticks are integers. The two hovered samples have distinct non-integer values.
            if value.fract() != 0. {
                trace.tooltip.set(Some((id, value)));
            }
            format!("{value:.2}")
        }
    }
}

impl Render for Series {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.chart()
    }
}

struct Dashboard<V> {
    series: Vec<Series>,
    views: Vec<V>,
    mounted: bool,
}

impl<V: Clone + IntoElement + 'static> Render for Dashboard<V> {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let grid = div().size_full().flex().flex_wrap().content_start();
        if !self.mounted {
            grid
        } else if self.views.is_empty() {
            grid.children(self.series.iter().map(|s| panel_size(div()).child(s.chart())))
        } else {
            grid.children(self.views.iter().cloned())
        }
    }
}

#[cfg(not(feature = "memory"))]
fn cpu_since(start: Option<u128>) -> Option<u128> {
    Some(cpu_ns()? - start?)
}

#[cfg(not(feature = "memory"))]
fn field(ns: Option<u128>) -> String {
    ns.map(|n| n.to_string()).unwrap_or_default()
}

const REMOUNTS: usize = 9;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Shared,
    Distinct,
    DistinctHovered,
}

/// Both adapters receive identical source rows, geometry and input events.
pub struct Benchmark<V> {
    pub library: &'static str,
    pub line_paths: usize,
    pub init: fn(&mut App),
    pub build: fn(&Series) -> AnyElement,
    pub panel: fn(Series, &mut App) -> V,
}

#[derive(Clone, Copy)]
enum Signal {
    Rounded,
    Wave,
    Zigzag,
}

impl Signal {
    fn value(self, id: usize, i: usize, rows: usize) -> f64 {
        let wave = 35. * (i as f64 / rows as f64 * 14. + id as f64).sin();
        let y = match self {
            Self::Rounded => wave.round(),
            Self::Wave => wave,
            Self::Zigzag => wave + if i.is_multiple_of(2) { 1. } else { -1. },
        };
        60. + y + (i + 1) as f64 / (rows as f64 * 2.)
    }
}

impl<V: Clone + IntoElement + 'static> Benchmark<V> {
    fn measure(&self, name: &str, rows: usize, cached: bool, signal: Signal, page: Page, kind: Kind) -> Result<()> {
        let hovered = page == Page::DistinctHovered;
        let pointer = if hovered {
            point(px(255.), px(97.))
        } else {
            point(px(-40.), px(-40.))
        };
        let library = self.library;
        let trace = Rc::new(Trace::default());
        let mut app = HeadlessAppContext::new(gpui_platform::bench_text_system());
        #[cfg(not(feature = "memory"))]
        let setup = cpu_ns();
        app.update(|cx| {
            (self.init)(cx);
            cx.set_reduce_motion(true);
        });
        app.run_until_parked();
        #[cfg(not(feature = "memory"))]
        let theme_ns = cpu_since(setup);
        crate::resolve_system_font(&mut app);
        let window = app.open_window(size(px(1080.), px(800.)), |_, cx| {
            let series = (0..CHARTS)
                .map(|id| {
                    let prefix = if page == Page::Shared {
                        'P'
                    } else {
                        char::from(b'A' + id as u8)
                    };
                    let rows = (0..rows)
                        .map(|i| {
                            // Keep the same glyph count when the libraries choose different tick positions.
                            let label = match kind {
                                Kind::LineReference | Kind::LineTooltip | Kind::HorizontalBar => {
                                    format!("{prefix}{i:02}")
                                }
                                _ => format!("{prefix}{i}"),
                            };
                            (label.into(), signal.value(id, i, rows))
                        })
                        .collect();
                    Series {
                        id,
                        kind,
                        rows,
                        trace: trace.clone(),
                        build: self.build,
                    }
                })
                .collect();
            cx.new(|_| Dashboard {
                series,
                views: Vec::new(),
                mounted: false,
            })
        })?;
        app.simulate_window_scale_factor_change(window.into(), 2.);
        let host = app.update(|cx| window.root(cx).unwrap());
        let mount = |app: &mut HeadlessAppContext, mounted| -> Result<()> {
            trace.tooltip.set(None);
            trace.builds.set(0);
            app.update_window(window.into(), |_, _, cx| {
                host.update(cx, |page, cx| {
                    page.mounted = mounted;
                    page.views = if cached && mounted {
                        page.series.iter().cloned().map(|s| (self.panel)(s, cx)).collect()
                    } else {
                        Vec::new()
                    };
                    cx.notify();
                });
            })?;
            app.run_until_parked();
            if mounted {
                // Kit schedules stationary hover for the next platform frame.
                // A headless window never receives that frame on its own.
                app.update_window(window.into(), |_, w, cx| w.simulate_next_frame(cx))?;
                app.run_until_parked();
                assert_eq!(trace.tooltip.get().map(|(id, _)| id), hovered.then_some(0));
                assert_eq!(trace.builds.get(), CHARTS + usize::from(hovered));
            } else {
                // Establish the next mount's pointer position outside the timed interval.
                app.update_window(window.into(), |_, w, cx| w.simulate_mouse_move(pointer, cx))?;
                app.run_until_parked();
                // Flush both of GPUI's frame buffers before reading the empty baseline.
                for _ in 0..3 {
                    app.update_window(window.into(), |_, w, cx| w.draw(cx).clear(cx))?;
                }
            }
            app.update_window(window.into(), |_, w, cx| {
                if mounted {
                    kind.check_mount(w, rows, self.line_paths);
                } else {
                    assert!(w.rendered_scene().paths.is_empty());
                    assert!(w.rendered_scene().quads.is_empty());
                    assert!(host.read(cx).series.iter().all(|s| Rc::strong_count(&s.rows) == 1));
                }
            })?;
            Ok(())
        };
        mount(&mut app, false)?;
        #[cfg(feature = "memory")]
        let empty = stats();
        #[cfg(not(feature = "memory"))]
        let first = cpu_ns();
        mount(&mut app, true)?;
        #[cfg(not(feature = "memory"))]
        let (first_ns, startup_ns) = (cpu_since(first), cpu_since(setup));
        #[cfg(feature = "memory")]
        let (first_bytes, first_live_bytes) = {
            let mounted = stats();
            (
                mounted.allocated_bytes - empty.allocated_bytes,
                mounted.live_bytes() - empty.live_bytes(),
            )
        };
        let (points, paths, quads, glyphs) = app.update_window(window.into(), |_, w, _| {
            let scene = w.rendered_scene();
            (
                kind.points(w, rows),
                scene.paths.len(),
                scene.quads.len(),
                scene.monochrome_sprites.len(),
            )
        })?;
        let hover = |app: &mut HeadlessAppContext, i: usize| -> Result<()> {
            let last = trace.tooltip.take();
            trace.builds.set(0);
            app.update_window(window.into(), |_, w, cx| w.simulate_mouse_move(points[i % 2], cx))?;
            app.run_until_parked();
            assert_eq!(trace.tooltip.get().unwrap().0, 0);
            assert_ne!(trace.tooltip.get(), last);
            assert_eq!(trace.builds.get(), if cached { 1 } else { CHARTS });
            Ok(())
        };
        #[cfg(feature = "memory")]
        let (baseline, first_hover_allocs, first_hover_bytes, first_hover_live_bytes) = {
            // Capture the first change before warming fonts and remounting the charts.
            let before = stats();
            hover(&mut app, 0)?;
            let after = stats();
            for i in 1..WARMUP {
                hover(&mut app, i)?;
            }
            mount(&mut app, false)?;
            let baseline = stats().live_bytes();
            mount(&mut app, true)?;
            (
                baseline,
                after.allocations - before.allocations,
                after.allocated_bytes - before.allocated_bytes,
                after.live_bytes() - before.live_bytes(),
            )
        };
        #[cfg(not(feature = "memory"))]
        let first_hover = cpu_ns();
        hover(&mut app, 0)?;
        #[cfg(not(feature = "memory"))]
        let first_hover_ns = cpu_since(first_hover);
        for i in 1..WARMUP {
            hover(&mut app, i)?;
        }

        #[cfg(not(feature = "memory"))]
        {
            let mut elapsed = [0u128; FRAMES];
            let start = cpu_ns();
            for (i, sample) in elapsed.iter_mut().enumerate() {
                let now = std::time::Instant::now();
                hover(&mut app, WARMUP + i)?;
                *sample = now.elapsed().as_nanos();
            }
            let cpu = cpu_since(start).map(|ns| ns / FRAMES as u128);
            let builds = trace.builds.get();
            let mut remounts = [None; REMOUNTS];
            let mut first_moves = [None; REMOUNTS];
            let mut second_moves = [None; REMOUNTS];
            for (j, sample) in remounts.iter_mut().enumerate() {
                mount(&mut app, false)?;
                let start = cpu_ns();
                mount(&mut app, true)?;
                *sample = cpu_since(start);
                let begin = cpu_ns();
                hover(&mut app, 0)?;
                first_moves[j] = cpu_since(begin);
                let begin = cpu_ns();
                hover(&mut app, 1)?;
                second_moves[j] = cpu_since(begin);
                for i in 2..4 {
                    hover(&mut app, i)?;
                }
            }
            remounts.sort_unstable();
            first_moves.sort_unstable();
            second_moves.sort_unstable();
            elapsed.sort_unstable();
            println!(
                "{library},{name},{builds},{},{},{},{},{},{},{},{},{},{},{paths},{quads},{glyphs}",
                field(cpu),
                elapsed[FRAMES / 2 - 1],
                elapsed[FRAMES * 95 / 100 - 1],
                field(theme_ns),
                field(startup_ns),
                field(first_ns),
                field(first_hover_ns),
                field(remounts[REMOUNTS / 2]),
                field(first_moves[REMOUNTS / 2]),
                field(second_moves[REMOUNTS / 2])
            );
        }
        #[cfg(feature = "memory")]
        {
            let mut bytes = [0; FRAMES];
            let mut calls = [0; FRAMES];
            let start = stats().live_bytes();
            for i in 0..FRAMES {
                let before = stats();
                hover(&mut app, WARMUP + i)?;
                let after = stats();
                bytes[i] = after.allocated_bytes - before.allocated_bytes;
                calls[i] = after.allocations - before.allocations;
            }
            let end = stats().live_bytes();
            let builds = trace.builds.get();
            mount(&mut app, false)?;
            let removed = stats().live_bytes();
            // Compare two checkpoints after removal so one-time capacity changes are visible.
            let mut growth = [0; 2];
            let mut remounts = [0; REMOUNTS];
            for cycle in 1..=128 {
                let before = stats().allocated_bytes;
                mount(&mut app, true)?;
                if let Some(sample) = remounts.get_mut(cycle - 1) {
                    *sample = stats().allocated_bytes - before;
                }
                for i in 0..4 {
                    hover(&mut app, i)?;
                }
                mount(&mut app, false)?;
                if cycle == 16 {
                    growth[0] = stats().live_bytes() - removed;
                }
            }
            let unmounted = stats().live_bytes();
            growth[1] = unmounted - removed;
            let unmounted_from_initial = unmounted - empty.live_bytes();
            remounts.sort_unstable();
            calls.sort_unstable();
            bytes.sort_unstable();
            println!(
                "{library},{name},{builds},{},{},{},{},{},{},{},{first_bytes},{first_live_bytes},{},{},{paths},{quads},{glyphs},{first_hover_allocs},{first_hover_bytes},{first_hover_live_bytes},{unmounted_from_initial}",
                calls[FRAMES / 2 - 1],
                bytes[FRAMES / 2 - 1],
                end - baseline,
                end - start,
                removed - baseline,
                growth[0],
                growth[1],
                remounts[REMOUNTS / 2],
                end - empty.live_bytes()
            );
        }
        Ok(())
    }

    pub fn run(self) -> Result<()> {
        #[cfg(not(feature = "memory"))]
        println!(
            "library,scene,builds,cpu_mean_ns,elapsed_p50_ns,elapsed_p95_ns,theme_ns,startup_ns,first_ns,first_hover_ns,remount_ns,warm_first_ns,warm_second_ns,paths,quads,glyphs"
        );
        #[cfg(feature = "memory")]
        println!(
            "library,scene,builds,allocs_p50,bytes_p50,live_bytes,growth_bytes,removed_bytes,remount16_bytes,remount128_bytes,first_bytes,first_live_bytes,remount_bytes,live_from_initial,paths,quads,glyphs,first_hover_allocs,first_hover_bytes,first_hover_live_bytes,unmounted_from_initial"
        );
        let filter = std::env::args().skip(1).find(|s| !s.starts_with('-'));
        let cases = [
            ("inline-48", CHART_POINTS, false, Signal::Rounded, Page::Shared),
            ("cached-48", CHART_POINTS, true, Signal::Rounded, Page::Shared),
            ("inline-2048", 2048, false, Signal::Rounded, Page::Shared),
            ("cached-2048", 2048, true, Signal::Rounded, Page::Shared),
            ("cached-wave-2048", 2048, true, Signal::Wave, Page::Shared),
            ("cached-zigzag-2048", 2048, true, Signal::Zigzag, Page::Shared),
            (
                "cached-distinct-48",
                CHART_POINTS,
                true,
                Signal::Rounded,
                Page::Distinct,
            ),
            ("cached-distinct-2048", 2048, true, Signal::Rounded, Page::Distinct),
            (
                "cached-hovered-48",
                CHART_POINTS,
                true,
                Signal::Rounded,
                Page::DistinctHovered,
            ),
            (
                "cached-hovered-2048",
                2048,
                true,
                Signal::Rounded,
                Page::DistinctHovered,
            ),
        ];
        let mut measured = false;
        for (name, rows, cached, signal, page) in cases {
            if filter.as_deref().is_none_or(|f| f == name) {
                self.measure(name, rows, cached, signal, page, Kind::Line)?;
                measured = true;
            }
        }
        for &(name, kind, rows) in charts::CASES {
            if matches!(
                kind,
                Kind::Segmented | Kind::WideBar | Kind::IdentityBar | Kind::WindowBar
            ) && self.library == "kit"
            {
                continue;
            }
            if filter.as_deref().is_none_or(|f| f == name) {
                self.measure(name, rows, true, Signal::Rounded, Page::Distinct, kind)?;
                measured = true;
            }
        }
        assert!(
            measured,
            "unknown or unsupported chart case {filter:?} for {}",
            self.library
        );
        Ok(())
    }
}
