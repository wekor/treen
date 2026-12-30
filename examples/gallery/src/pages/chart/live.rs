//! Stream independently sampled signals into two linked charts.
use treen::{
    Button, ChartData, ChartLayer, ChartSeries, ChartViewport, LayerChart, Plot, Shape,
    gpui::{Bounds, PathBuilder, point, size},
    prelude::*,
};

struct Peak;

impl Shape for Peak {
    fn paint(&self, plot: &mut Plot<'_>, window: &mut Window, _: &mut App) {
        for i in 0..plot.samples().len() {
            let Some(p) = plot.point(i) else { continue };
            let r = if plot.active == Some(i) { px(5.) } else { px(3.5) };
            plot.paint_path((p, r), plot.fill, window, move || {
                let mut shape = PathBuilder::fill();
                shape.move_to(p - point(px(0.), r));
                shape.line_to(p + point(r, px(0.)));
                shape.line_to(p + point(px(0.), r));
                shape.line_to(p - point(r, px(0.)));
                shape.close();
                shape.build().ok()
            });
            plot.hit_rect(i, Bounds::centered_at(p, size(px(14.), px(14.))));
        }
    }
}

pub struct Live {
    view: ChartViewport,
    signal: ChartData,
    targets: ChartData,
    peaks: ChartData,
    counts: ChartData,
    next: usize,
}

fn sample(i: usize) -> f64 {
    let x = i as f64;
    49. + 22. * (x / 4.).sin() + 9. * (x / 1.72).cos() + ((i * 17) % 11) as f64
}

impl Live {
    pub fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        let empty = || std::iter::empty::<(usize, f64)>();
        let mut live = Self {
            view: ChartViewport::new(0., 60., cx),
            signal: ChartData::bounded(60, empty(), cx),
            targets: ChartData::bounded(20, empty(), cx),
            peaks: ChartData::bounded(12, empty(), cx),
            counts: ChartData::bounded(20, empty(), cx),
            next: 1,
        };
        live.view.set_min_span(6., cx);
        live.append(60, cx);
        live
    }

    fn append(&mut self, n: usize, cx: &mut App) {
        let span = self.next..self.next + n;
        self.signal.extend(span.clone().map(|i| (i, sample(i))), cx);
        self.targets.extend(
            span.clone().filter(|i| i % 3 == 2).map(|i| (i, 50 + (i / 12 % 3) * 6)),
            cx,
        );
        self.peaks.extend_keyed(
            span.clone()
                .filter(|i| sample(*i) > 76. && sample(*i) > sample(i - 1) && sample(*i) >= sample(i + 1))
                .map(|i| (i, i, sample(i))),
            cx,
        );
        self.counts
            .extend(span.filter(|i| i % 3 == 2).map(|i| (i, 10 + (i * 29) % 74)), cx);
        self.next += n;
        let end = (self.next - 1) as f64;
        self.view.set_domain(end - 60., end, cx);
    }
}

impl Render for Live {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let zh = &*treen::rust_i18n::locale() == "zh-CN";
        let label = |a: &'static str, b: &'static str| if zh { a } else { b };
        let signal = label("负载", "Load");
        let counts = label("请求量", "Requests");
        let t = cx.theme();
        let detail = LayerChart::new("load")
            .accessibility_label(signal)
            .viewport(&self.view)
            .layer(ChartLayer::area(
                ChartSeries::new(signal).id("load").fill(t.chart_2),
                &self.signal,
            ))
            .layer(
                ChartLayer::moving_average(
                    ChartSeries::new(label("3 期均值", "3-point mean"))
                        .id("mean")
                        .fill(t.chart_4),
                    &self.signal,
                    3,
                )
                .smooth(),
            )
            .layer(ChartLayer::custom(
                ChartSeries::new(label("峰值", "Peaks")).id("peak").fill(t.warning),
                &self.peaks,
                Peak,
            ))
            .y_domain(0, 100)
            .y_ticks(4)
            .x_axis(false)
            .value_format(|v| format!("{v:.0}"))
            .interactive_legend(true)
            .legend_position(treen::ChartLegendPosition::Top)
            .h(px(154.));
        let summary = LayerChart::auto()
            .accessibility_label(counts)
            .viewport(&self.view)
            .layer(ChartLayer::bars(
                ChartSeries::new(counts).id("requests").fill(t.chart_3),
                &self.counts,
            ))
            .y_domain(0, 100)
            .target(
                ChartSeries::new(label("目标", "Target")).id("goal").fill(t.foreground),
                &self.targets,
            )
            .legend(false)
            .y_ticks(2)
            .bar_radius(px(3.))
            .max_bar_width(px(22.))
            .bar_ratio(0.68)
            .x_tick_count(7)
            .h(px(72.));
        let range = self.view.selection(cx).map(|(a, b)| format!("{a:.1} – {b:.1}"));
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_2()
            .child(detail)
            .child(summary)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(t.muted_foreground)
                            .child(range.unwrap_or_else(|| {
                                label(
                                    "Ctrl / ⌘ + 滚轮缩放，拖动平移，Shift + 拖动框选",
                                    "Ctrl / ⌘ + wheel to zoom, drag to pan, Shift + drag to select",
                                )
                                .to_owned()
                            })),
                    )
                    .child(
                        Button::new("append")
                            .label(label("追加数据", "Append"))
                            .on_click(cx.listener(|this, _, _, cx| this.append(6, cx))),
                    )
                    .child(
                        Button::new("reset")
                            .label(label("重置", "Reset"))
                            .on_click(cx.listener(|this, _, _, cx| this.view.reset(cx))),
                    ),
            )
    }
}

pub fn main() {
    treen::application().run(|cx| {
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.activate(true);
        cx.open_window(WindowOptions::default(), treen::init(Live::new))
            .detach_and_log_err(cx);
    });
}
