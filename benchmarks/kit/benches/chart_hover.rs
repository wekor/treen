use gpui::prelude::FluentBuilder as _;
use gpui::*;
use gpui_kit::component::{
    chart::{AreaChart, BarChart, CandlestickChart, LineChart, PieChart, RadarChart, SankeyChart},
    plot::shape::{BarAlignment, SankeyLink},
};
use harness::hover::{Benchmark, Kind, Series, candle, panel_size};

#[cfg(feature = "memory")]
#[global_allocator]
static ALLOCATOR: harness::memory::CountingAllocator<std::alloc::System> =
    harness::memory::CountingAllocator::new(std::alloc::System);

fn chart(series: &Series) -> AnyElement {
    // Kit owns its input. Index the shared rows to avoid copying the dataset.
    let id = ("plot", series.id);
    let rows = 0..series.rows.len();
    let labels = series.rows.clone();
    let values = series.rows.clone();
    let format = series.formatter();
    // Match Treen's visible category count for 360 × 200 panels with system text.
    let ticks = match (series.kind, rows.len()) {
        (Kind::HorizontalBar, _) => 7,
        (Kind::LineReference | Kind::LineTooltip, _) => 9,
        (_, harness::CHART_POINTS) => 10,
        (_, 192) => 9,
        _ => 7,
    };
    match series.kind {
        Kind::Line | Kind::LineReference | Kind::LineTooltip => LineChart::new(rows)
            .id(id)
            .appear(false)
            .name("Value")
            .x(move |i| labels[*i].0.clone())
            .y(move |i| values[*i].1)
            .x_tick_count(ticks)
            .y_axis(true)
            .y_domain(0., 120.)
            .y_padding(0., 0.)
            .y_tick_count(5)
            .y_tick_format(|v| format!("{v:.2}"))
            .grid_dashed(false)
            .when(series.kind == Kind::LineReference, |chart| chart.reference_line(65.))
            .map(|chart| {
                if series.kind == Kind::LineTooltip {
                    let rows = series.rows.clone();
                    chart.tooltip_content(move |i, _, _| div().child(SharedString::from(format(rows[*i].1))))
                } else {
                    chart.tooltip_value(move |_, v| format(v).into())
                }
            })
            .into_any_element(),
        Kind::Area => AreaChart::new(rows)
            .id(id)
            .appear(false)
            .name("Value")
            .x(move |i| labels[*i].0.clone())
            .y(move |i| values[*i].1)
            .x_tick_count(ticks)
            .y_axis(true)
            .y_domain(0., 120.)
            .y_padding(0., 0.)
            .y_tick_count(5)
            .y_tick_format(|v| format!("{v:.2}"))
            .grid_dashed(false)
            .tooltip_value(move |_, _, v| format(v).into())
            .into_any_element(),
        Kind::WideBar | Kind::IdentityBar | Kind::WindowBar => unreachable!("Treen-specific workload"),
        Kind::Bar | Kind::GradientBar | Kind::HorizontalBar => BarChart::new(rows)
            .when(series.kind == Kind::GradientBar, |chart| {
                let data = series.rows.clone();
                chart.fill_gradient(move |i, _, position| {
                    let tip = if data[*i].1 >= 60. {
                        rgb(0x175bae)
                    } else {
                        rgb(0x139980)
                    };
                    [
                        linear_color_stop(rgb(0xafd9ff), position(0.)),
                        linear_color_stop(tip, position(100.)),
                    ]
                })
            })
            .when(series.kind == Kind::HorizontalBar, |chart| {
                chart.alignment(BarAlignment::Left)
            })
            .id(id)
            .appear(false)
            .name("Value")
            .band(move |i| labels[*i].0.clone())
            .value(move |i| values[*i].1)
            .padding_inner(0.3)
            .padding_outer(0.15)
            .corner_radii(px(4.))
            .band_tick_count(ticks)
            .value_axis(true)
            .value_tick_count(5)
            .value_tick_format(|v| format!("{v:.2}"))
            .grid_dashed(false)
            .tooltip_value(move |_, v| format(v).into())
            .into_any_element(),
        Kind::Candle => {
            let open = values.clone();
            let high = values.clone();
            let low = values.clone();
            let margin = rows.len().div_ceil(ticks);
            CandlestickChart::new(rows)
                .id(id)
                .appear(false)
                .x(move |i| labels[*i].0.clone())
                .open(move |i| candle(open[*i].1).open)
                .high(move |i| candle(high[*i].1).high)
                .low(move |i| candle(low[*i].1).low)
                .close(move |i| candle(values[*i].1).close)
                .grid(false)
                .body_width_ratio(1.)
                .tick_margin(margin)
                .tooltip_value(move |_, _, v| format(v).into())
                .into_any_element()
        }
        Kind::Pie | Kind::Donut => PieChart::new(rows)
            .id(id)
            .appear(false)
            .value(move |i| values[*i].1 as f32)
            .outer_radius(96.)
            .inner_radius_ratio(if series.kind == Kind::Donut { 0.6 } else { 0. })
            .tooltip_name(move |i| labels[*i].0.clone())
            .tooltip_value(move |_, v, share| format!("{} ({share:.1}%)", format(v as f64)).into())
            .into_any_element(),
        Kind::Radar => RadarChart::new(rows)
            .id(id)
            .appear(false)
            .name("Value")
            .label(move |i| labels[*i].0.clone())
            .value(move |i| values[*i].1)
            .grid_levels(4)
            .max_value(100.)
            .tooltip_value(move |_, _, v| format(v).into())
            .into_any_element(),
        Kind::Sankey | Kind::SankeyLabels => {
            let links = series
                .links()
                .map(|link| SankeyLink::new(link.source, link.target, link.value));
            SankeyChart::new(rows, links)
                .id(id)
                .appear(false)
                .map(|chart| {
                    if series.kind == Kind::SankeyLabels {
                        chart.node_label(|_| "Node".into()).tooltip_name(|_| "Node".into())
                    } else {
                        chart
                            .node_label(move |i| labels[*i].0.clone())
                            .tooltip_name(move |i| values[*i].0.clone())
                    }
                })
                .node_width(12.)
                .node_padding(4.)
                .node_corner_radius(px(2.))
                .tooltip_value(move |_, v| format(v).into())
                .into_any_element()
        }
        Kind::Segmented => unreachable!("Kit has no segmented bar chart"),
    }
}

// Kit has no chart-specific retained view. Cache one GPUI entity per chart.
#[derive(Clone, IntoElement)]
struct Panel(Entity<Series>);

impl RenderOnce for Panel {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.0.cached(panel_size(StyleRefinement::default()))
    }
}

fn main() -> Result<()> {
    Benchmark {
        library: "kit",
        line_paths: 2, // The series and the x-axis baseline.
        init: gpui_kit::component::theme::init,
        build: chart,
        panel: |series, cx| Panel(cx.new(|_| series)),
    }
    .run()
}
