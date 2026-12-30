//! Redraw a moving numeric window. Include data insertion, drawing and event processing.
//! Run each case in a fresh process. See the benchmark README for arguments and units.

use gpui::*;
use std::{collections::VecDeque, sync::Arc};
use treen_ui::{ChartData, ChartLayer, LayerChart, LineChart};

#[cfg(feature = "memory")]
#[global_allocator]
static ALLOCATOR: harness::memory::CountingAllocator<std::alloc::System> =
    harness::memory::CountingAllocator::new(std::alloc::System);

fn sample(i: usize) -> (f64, f64) {
    let wave = ((i / 13) % 67) as f64;
    (i as f64, 10. + wave + if i.is_multiple_of(2) { 0. } else { 18. })
}

fn field(i: usize, slot: usize, sparse: bool) -> (f64, f64) {
    let (x, y) = sample(i);
    (
        x + if sparse { slot as f64 / 4. } else { 0. },
        y + [0., 5., -3., 2.][slot],
    )
}

enum Source {
    Empty,
    Rows(VecDeque<(f64, f64)>),
    Indexed(ChartData, bool),
    Layers([ChartData; 4], bool, bool),
}

struct Page {
    source: Source,
    frames: usize,
    mean: bool,
    fixed: bool,
    exact: bool,
    detail: bool,
    inspect: bool,
    column: bool,
}
impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.frames += 1;
        let detail = self.detail;
        let end = |n: usize| (n.saturating_sub(1023), n);
        match &self.source {
            Source::Indexed(data, scatter) => {
                let mut chart = LayerChart::new("scale");
                if detail {
                    let last = data.point(data.len(cx) - 1, cx).unwrap().0 as usize;
                    let (lo, hi) = end(last);
                    chart = chart.x_domain(lo, hi);
                }
                chart
                    .layer(if *scatter {
                        ChartLayer::scatter("Signal", data).sample_buckets(if self.column { 0 } else { 1024 })
                    } else if self.mean {
                        ChartLayer::moving_average("Signal", data, 7).sample_buckets(1024)
                    } else if self.fixed {
                        ChartLayer::line("Signal", data).sample_buckets(1024)
                    } else {
                        ChartLayer::line("Signal", data)
                    })
                    .interactive(self.inspect)
                    .grid(false)
                    .x_axis(self.inspect)
                    .y_axis(false)
                    .y_domain(0, 100)
                    .size_full()
                    .into_any_element()
            }
            Source::Layers(sources, candles, _) => {
                let mut chart = LayerChart::new("multi")
                    .legend(false)
                    .interactive(false)
                    .grid(false)
                    .x_axis(false)
                    .y_axis(false)
                    .y_domain(0, 110)
                    .size_full();
                if *candles {
                    let [open, high, low, close] = sources;
                    chart = chart.layer(
                        ChartLayer::candles("Price", open, high, low, close).sample_buckets(if self.exact {
                            0
                        } else {
                            1024
                        }),
                    );
                } else {
                    for (name, source) in ["A", "B", "C", "D"].into_iter().zip(sources) {
                        chart = chart.layer(ChartLayer::line(name, source).sample_buckets(1024));
                    }
                }
                chart.into_any_element()
            }
            Source::Empty => div().into_any_element(),
            Source::Rows(rows) => {
                let mut chart = LineChart::new("scale", rows);
                if detail {
                    let (lo, hi) = end(rows.back().unwrap().0 as usize);
                    chart = chart.linear().x_domain(lo, hi);
                }
                chart
                    .x_value(|p| p.0)
                    .series("Signal", |p| p.1)
                    .interactive(false)
                    .grid(false)
                    .x_axis(false)
                    .y_axis(false)
                    .y_domain(0, 100)
                    .size_full()
                    .into_any_element()
            }
        }
    }
}

#[cfg(not(feature = "memory"))]
fn metrics() -> (i64, i64, i64) {
    (
        harness::cpu_ns().unwrap_or_default() as i64,
        harness::footprint().unwrap_or_default() as i64,
        0,
    )
}
#[cfg(feature = "memory")]
fn metrics() -> (i64, i64, i64) {
    let s = harness::memory::stats();
    (s.allocated_bytes as i64, s.live_bytes(), s.allocations as i64)
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1).filter(|s| s != "--bench");
    let case = args.next().unwrap_or_else(|| "rows".to_string());
    let n = args.next().unwrap_or_else(|| "100000".to_string()).parse::<usize>()?;
    let steps = args.next().unwrap_or_else(|| "60".to_string()).parse::<usize>()?;
    assert!(n >= 2 && steps > 0);
    let hit_only = case == "hit-column";
    let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
    app.update(|cx| {
        treen_theme::init(cx);
        cx.set_reduce_motion(true);
    });
    let win = app.open_window(size(px(960.), px(360.)), |_, cx| {
        cx.new(|_| Page {
            source: Source::Empty,
            frames: 0,
            mean: case == "mean",
            fixed: case == "indexed",
            exact: case == "ohlc-exact",
            detail: case.ends_with("-detail") || case == "late",
            inspect: matches!(case.as_str(), "inspect" | "column" | "hit-column"),
            column: hit_only || case == "column",
        })
    })?;
    app.simulate_window_scale_factor_change(win.into(), 2.);
    let page = app.update(|cx| win.entity(cx).unwrap());
    let draw = |app: &mut HeadlessAppContext, next: Option<usize>| -> Result<()> {
        if let Some(next) = next {
            app.update(|cx| {
                page.update(cx, |p, cx| match &mut p.source {
                    Source::Rows(rows) => {
                        rows.pop_front();
                        rows.push_back(sample(next));
                        cx.notify();
                    }
                    Source::Indexed(data, _) => {
                        data.extend([if p.column { (0., sample(next).1) } else { sample(next) }], cx)
                    }
                    Source::Layers(sources, _, sparse) => {
                        for (i, source) in sources.iter().enumerate() {
                            let (x, y) = field(next, i, *sparse);
                            source.push(x, y, cx);
                        }
                    }
                    Source::Empty => unreachable!(),
                });
            });
        } else {
            app.update_window(win.into(), |_, w, cx| {
                w.refresh();
                w.draw(cx).clear(cx);
            })?;
        }
        app.run_until_parked();
        Ok(())
    };
    for _ in 0..5 {
        draw(&mut app, None)?;
    }
    let empty = metrics();
    app.update(|cx| {
        page.update(cx, |p, cx| {
            let points = (0..n).map(sample);
            p.source = match case.as_str() {
                "aligned" | "sparse" | "ohlc" | "ohlc-exact" => {
                    let sparse = case == "sparse";
                    let fields =
                        std::array::from_fn(|i| ChartData::bounded(n, (0..n).map(|j| field(j, i, sparse)), cx));
                    Source::Layers(fields, case.starts_with("ohlc"), sparse)
                }
                "rows" | "rows-detail" => Source::Rows(points.collect()),
                "column" | "hit-column" => {
                    Source::Indexed(ChartData::bounded(n, points.map(|(_, y)| (0., y)), cx), true)
                }
                "late" => {
                    // Interleave two producers, delivering each adjacent pair out of order.
                    let late = (0..n).map(|i| sample(if (i ^ 1) < n { i ^ 1 } else { i }));
                    Source::Indexed(ChartData::bounded(1024, late, cx), false)
                }
                "indexed" | "mean" | "adaptive" | "indexed-detail" | "scatter" | "inspect" => Source::Indexed(
                    ChartData::bounded(n, points, cx),
                    matches!(case.as_str(), "scatter" | "inspect"),
                ),
                _ => panic!("unknown case"),
            };
        })
    });
    let loaded = metrics();
    draw(&mut app, None)?;
    let first = metrics();
    let primitives = app.update_window(win.into(), |_, w, _| {
        let scene = w.rendered_scene();
        (scene.paths.len(), scene.quads.len())
    })?;
    assert!(primitives.0 + primitives.1 > 0);
    if matches!(case.as_str(), "inspect" | "column" | "hit-column") {
        app.update_window(win.into(), |_, w, cx| {
            w.simulate_mouse_move(point(px(480.), px(39.)), cx)
        })?;
        app.run_until_parked();
    }
    for i in 0..10 {
        draw(&mut app, Some(n + i))?;
    }
    let count = |app: &mut HeadlessAppContext| app.update(|cx| page.read(cx).frames);
    let before = count(&mut app);
    let mut times = Vec::with_capacity(steps);
    let start = metrics();
    let mut high = start.1;
    for i in 0..steps {
        let begin = std::time::Instant::now();
        if hit_only {
            // Both positions hit the same marker. Measure event routing and
            // nearest-neighbor lookup independently of data and scene rebuilds.
            let x = if i.is_multiple_of(2) { 479.5 } else { 480.5 };
            app.update_window(win.into(), |_, w, cx| w.simulate_mouse_move(point(px(x), px(39.)), cx))?;
            app.run_until_parked();
        } else {
            draw(&mut app, Some(n + 10 + i))?;
        }
        times.push(begin.elapsed().as_nanos() as u64);
        if i % 100 == 99 {
            high = high.max(metrics().1);
        }
    }
    let end = metrics();
    let rendered = count(&mut app) - before;
    if hit_only {
        assert_eq!(rendered, 0);
    } else if matches!(case.as_str(), "inspect" | "column") {
        // A stationary pointer crossing a moving sample also refreshes the tooltip.
        assert!(rendered >= steps);
    } else {
        assert_eq!(rendered, steps);
    }
    times.sort_unstable();
    println!(
        "{case},{n},{steps},{},{},{},{},{},{},{},{},{},{},{},{},{rendered}",
        loaded.0 - empty.0,
        first.0 - loaded.0,
        (end.0 - start.0) / steps as i64,
        (end.2 - start.2) / steps as i64,
        end.1,
        end.1 - empty.1,
        end.1 - start.1,
        high.max(end.1) - start.1,
        times[steps / 2],
        times[steps * 95 / 100],
        primitives.0,
        primitives.1
    );
    Ok(())
}
