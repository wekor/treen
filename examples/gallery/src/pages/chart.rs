//! Chart examples and the snippets copied from the Gallery.

mod api;
pub mod example;
pub mod live;
mod previews;

use super::{Variant, variant};
pub(crate) use api::reference;
pub(super) use previews::Views;

// Each live preview keeps its own chart view. Copied snippets remain standalone.
macro_rules! chart {
    ($title:literal, $draw:path, $code:expr) => {
        variant(
            $title,
            |preview, cx| previews::render($title, preview, $draw, cx),
            $code,
        )
    };
}

// Keep the sample data in each copied snippet so it can run on its own.
macro_rules! visits {
    ($chart:literal) => {
        concat!(
            r#"let months = [
    ("一月", 186, 80), ("二月", 305, 200), ("三月", 237, 120),
    ("四月", 73, 190), ("五月", 209, 130), ("六月", 214, 140),
];
"#,
            $chart
        )
    };
}

pub(crate) const USAGE: Variant = chart!("usage", previews::usage, |_| {
    r#"treen::BarChart::new("visits", [("一月", 186), ("二月", 305), ("三月", 237)])
    .category_count(4)
    .accessibility_label("访问量")
    .label(|row| row.0)
    .series("访问量", |row| row.1)"#
});

pub(crate) const VARIANTS: &[Variant] = &[
    chart!("examples.basic", previews::basic, |_| {
        r#"let visits = [
    ("一月", 186), ("二月", 305), ("三月", 237),
    ("四月", 73), ("五月", 209), ("六月", 214),
];
treen::BarChart::new("visits", visits)
    .accessibility_label("访问量")
    .label(|month| month.0)
    .series("访问量", |month| month.1)"#
    }),
    chart!("examples.chart_grouped", previews::grouped, |_| {
        r#"use treen::gpui::{ParentElement, div};

struct Month {
    id: usize,
    name: &'static str,
    desktop: usize,
    mobile: u64,
}

let months = [
    Month { id: 1, name: "一月", desktop: 186, mobile: 80 },
    Month { id: 2, name: "二月", desktop: 305, mobile: 200 },
    Month { id: 3, name: "三月", desktop: 237, mobile: 120 },
    Month { id: 4, name: "四月", desktop: 73, mobile: 190 },
    Month { id: 5, name: "五月", desktop: 209, mobile: 130 },
    Month { id: 6, name: "六月", desktop: 214, mobile: 140 },
];
let visits = treen::BarChart::new("visits", months.as_slice())
    .accessibility_label("访问量")
    .appear(true)
    .row_id(|month| month.id)
    .label(|month| month.name)
    .series("桌面端", |month| month.desktop)
    .series("移动端", |month| month.mobile);
div().child(visits)"#
    }),
    chart!("examples.chart_stacked", previews::stacked, |_| {
        visits!(
            r#"treen::BarChart::new("visits", months)
    .accessibility_label("访问量")
    .stacked()
    .value_labels(true)
    .tooltip_total("合计")
    .label(|r| r.0)
    .series("桌面端", |r| r.1)
    .series("移动端", |r| r.2)"#
        )
    }),
    chart!("examples.chart_mixed", previews::mixed, |_| {
        r#"use treen::{BarChart, ChartSeries, ChartStroke, gpui::px, theme::ActiveTheme as _};

let t = cx.theme();
let months = [
    ("一月", 186, 0.32), ("二月", 305, 0.41), ("三月", 237, 0.38),
    ("四月", 73, 0.52), ("五月", 209, 0.47), ("六月", 214, 0.61),
];
let ink = t.chart_1;
let mean = ChartSeries::new("三个月均值")
    .stroke(ChartStroke::new(t.chart_4, px(2.)).dashed(px(5.), px(3.)));
BarChart::new("mixed", months)
    .accessibility_label("访问量")
    .row_id(|m| m.0)
    .label(|m| m.0)
    .series_with_color("桌面端", ink, |m| m.1)
    .bar_fill_by_row(|m| m.1 >= 250, move |met, bar| {
        let tip = if *met { ink } else { ink.opacity(0.8) };
        bar.gradient_between((0., ink.opacity(0.3)), (bar.data_range.1, tip))
    })
    .bar_label_by_row(
        |m| m.1 >= 250,
        |met, _, value| if *met { value.to_string() } else { String::new() },
    )
    .moving_average(mean, 3, |m| m.1)
    .secondary_series(ChartSeries::new("转化率").stroke(ChartStroke::new(t.chart_5, px(2.))), |m| m.2)
    .y_axis_title("访问量")
    .secondary_title("转化率")
    .secondary_domain(0, 1)
    .secondary_format(|v| format!("{:.0}%", 100. * v))
    .reference_band("目标区间", 140, 200, t.chart_2.opacity(0.12))
    .named_reference_line("目标", 250, t.chart_3)
    .interactive_legend(true)
    .legend_height(px(44.))"#
    }),
    chart!("examples.chart_scatter", previews::scatter, |_| {
        r#"let points = [
    (2, 10), (5, 100), (5, 20), (7, 782), (14, 40),
    (15, 20), (24, 110), (27, 920), (32, 90),
];
treen::ScatterChart::new_visible("scatter", &points, (0, 35), |r| r.0)
    .accessibility_label("访问量")
    .x_axis_title("延迟 (ms)")
    .y_axis_title("访问量")
    .y_log(true)
    .series("访问量", |r| r.1)
    .x_keep_last(true)"#
    }),
    chart!("examples.chart_horizontal", previews::horizontal, |_| {
        visits!(
            r#"treen::BarChart::new("visits", months)
    .accessibility_label("访问量")
    .horizontal()
    .label(|r| r.0)
    .series("桌面端", |r| r.1)
    .reference_line(225)"#
        )
    }),
    chart!("examples.chart_line", previews::line, |_| {
        visits!(
            r#"use treen::gpui::{ParentElement, div};

treen::LineChart::new("visits", months)
    .accessibility_label("访问量")
    .label(|r| r.0)
    .series("桌面端", |r| r.1)
    .series("移动端", |r| r.2)
    .tooltip_content(|tip, _, _| {
        let total: f64 = tip.rows.iter().map(|row| row.value).sum();
        div().child(format!("{} · 合计 {total}", tip.label))
    })"#
        )
    }),
    super::standalone(
        "examples.chart_dashboard",
        |preview, _| super::demo(&preview.examples.chart_example, example::Dashboard::new),
        |_| include_str!("chart/example.rs"),
    ),
    super::standalone(
        "examples.chart_layers",
        |preview, _| super::demo(&preview.examples.chart_live, live::Live::new),
        |_| include_str!("chart/live.rs"),
    ),
    chart!("examples.chart_step", previews::step, |_| {
        visits!(
            r#"treen::LineChart::new("visits", months)
    .accessibility_label("访问量")
    .step()
    .dots()
    .label(|r| r.0)
    .series("桌面端", |r| r.1)"#
        )
    }),
    chart!("examples.chart_sparkline", previews::sparkline, |_| {
        r#"use treen::gpui::{Styled, px};

treen::LineChart::new("trend", [186, 305, 237, 73, 209, 214])
    .accessibility_label("桌面端")
    .series("桌面端", |n| *n)
    .linear()
    .sparkline()
    .h(px(88.))"#
    }),
    chart!("examples.chart_area", previews::area, |_| {
        visits!(
            r#"treen::AreaChart::new("visits", months)
    .accessibility_label("访问量")
    .stacked()
    .step()
    .label(|r| r.0)
    .series("桌面端", |r| r.1)
    .series("移动端", |r| r.2)"#
        )
    }),
    chart!("examples.chart_format", previews::formatted, |_| {
        r#"use treen::theme::ActiveTheme as _;

use treen::gpui::{linear_color_stop, linear_gradient};

let ink = cx.theme().success;
let ramp = linear_gradient(0., linear_color_stop(ink.opacity(0.05), 0.),
    linear_color_stop(ink.opacity(0.6), 1.));
let rates = [
    ("一月", 0.32), ("二月", 0.41), ("三月", 0.38),
    ("四月", 0.52), ("五月", 0.47), ("六月", 0.61),
];
treen::AreaChart::new("rate", rates)
    .accessibility_label("转化率")
    .linear()
    .y_domain(0, 1)
    .value_format(|share| format!("{:.0}%", share * 100.))
    .label(|r| r.0)
    .series_with_fill("转化率", treen::ChartFill::native(ramp, ink), |r| r.1)"#
    }),
    chart!("examples.chart_pie", previews::pie, |_| {
        r#"let sources = [("搜索", 420), ("直接访问", 260), ("社交媒体", 180), ("外部链接", 90)];
treen::PieChart::new("sources", sources)
    .accessibility_label("访问量")
    .value_labels(true)
    .label(|r| r.0)
    .value(|r| r.1)"#
    }),
    chart!("examples.chart_donut", previews::donut, |_| {
        r#"let sources = [("搜索", 420), ("直接访问", 260), ("社交媒体", 180), ("外部链接", 90)];
treen::PieChart::new("sources", sources)
    .accessibility_label("访问量")
    .donut()
    .center_label("950")
    .value_labels(true)
    .legend_position(treen::ChartLegendPosition::Right)
    .label(|r| r.0)
    .value(|r| r.1)"#
    }),
    chart!("examples.chart_colors", previews::colors, |_| {
        r#"use treen::theme::ActiveTheme as _;

let t = cx.theme();
let orders = [("已送达", 84, t.success), ("已退回", 16, t.destructive)];
treen::PieChart::new("orders", orders)
    .accessibility_label("订单状态")
    .inner_radius(0.76)
    .label(|r| r.0)
    .value(|r| r.1)
    .color(|r| r.2)"#
    }),
    chart!("examples.chart_radar", previews::radar, |_| {
        r#"let categories = [
    ("房租", 90, 80), ("餐饮", 65, 70), ("出行", 40, 55),
    ("医疗", 30, 20), ("娱乐", 50, 35),
];
treen::RadarChart::new("spending", categories)
    .accessibility_label("支出")
    .max(100)
    .levels(5)
    .dots()
    .label(|r| r.0)
    .series("今年", |r| r.1)
    .series("去年", |r| r.2)"#
    }),
    chart!("examples.chart_candlestick", previews::candlestick, |_| {
        r#"use treen::theme::ActiveTheme as _;

let days = [
    ("一月", 102, 108, 99, 106), ("二月", 106, 112, 104, 110),
    ("三月", 110, 111, 101, 103), ("四月", 103, 107, 100, 105),
    ("五月", 105, 115, 104, 113), ("六月", 113, 116, 107, 109),
];
treen::CandlestickChart::new("price", days)
    .accessibility_label("价格")
    .label(|r| r.0)
    .open(|r| r.1)
    .high(|r| r.2)
    .low(|r| r.3)
    .close(|r| r.4)
    .rising(cx.theme().destructive)
    .falling(cx.theme().success)"#
    }),
    chart!("examples.chart_sankey", previews::sankey, |_| {
        r#"use treen::gpui::px;

let links = [
    ("search", "home", 420), ("direct", "home", 260),
    ("home", "signup", 310), ("home", "leave", 370),
    ("signup", "paid", 120), ("signup", "free", 190),
];
treen::SankeyChart::new("funnel", links)
    .accessibility_label("访问量")
    .source(|link| link.0)
    .target(|link| link.1)
    .node_label(|id| match id {
        "search" => "搜索", "direct" => "直接访问", "home" => "首页",
        "signup" => "注册", "leave" => "离开", "paid" => "付费",
        "free" => "免费", _ => "其他",
    })
    .value(|link| link.2)
    .node_width(px(16.))
    .node_gap(px(24.))"#
    }),
    chart!("examples.chart_targets", previews::targets, |_| {
        r#"let months = [
    ("一月", 42, 16, 9, 5, 80), ("二月", 62, 20, 12, 6, 90),
    ("三月", 58, 14, 18, 8, 105), ("四月", 76, 19, 13, 7, 100),
    ("五月", 51, 18, 16, 6, 95), ("六月", 64, 18, 20, 8, 120),
];
treen::BarChart::new("orders", months)
    .accessibility_label("订单状态")
    .stacked()
    .label(|r| r.0)
    .series("已送达", |r| r.1)
    .series("运输中", |r| r.2)
    .series("待发货", |r| r.3)
    .series("已退回", |r| r.4)
    .target("目标", |r| r.5)"#
    }),
    chart!("examples.chart_by_row", previews::by_row, |_| {
        r#"use treen::theme::ActiveTheme as _;

let t = cx.theme();
let rates = [
    ("一月", 0.32), ("二月", 0.41), ("三月", 0.38),
    ("四月", 0.52), ("五月", 0.47), ("六月", 0.61),
];
treen::BarChart::new("rate", rates)
    .accessibility_label("转化率")
    .label(|r| r.0)
    .value_labels(true)
    .max_bar_width(treen::gpui::px(30.))
    .bar_radius(treen::gpui::px(3.))
    .y_tick_values([0., 0.25, 0.5, 0.75, 1.])
    .x_keep_last(true)
    .tooltip_position(treen::ChartTooltipPosition::Above)
    .series_by_row(|r| match r.0 {
        "六月" => ("统计中", r.1, t.chart_1),
        _ if r.1 >= 0.4 => ("达标", r.1, t.chart_2),
        _ => ("未达标", r.1, t.chart_5),
    })
    .value_format(|v| format!("{:.0}%", v * 100.))"#
    }),
    chart!("examples.chart_segments", previews::segments, |_| {
        r#"use treen::gpui::{ParentElement, Styled, div};
use treen::{ChartFill, SegmentedBar, theme::ActiveTheme as _};

let t = cx.theme();
let parts = [("已送达", 52), ("运输中", 23), ("待发货", 16), ("已退回", 9)];
let orders = SegmentedBar::new("orders", parts.as_slice())
    .accessibility_label("订单状态")
    .label(|r| r.0)
    .value(|r| r.1)
    .segment_gap(treen::gpui::px(3.))
    .value_labels(true)
    .h(treen::gpui::px(64.))
    .legend(true);
let usage = [
    ("额度内", 50, ChartFill::solid(t.chart_1)),
    ("超额", 18, ChartFill::solid(t.destructive)),
];
let quota = SegmentedBar::new("quota", usage.as_slice())
    .accessibility_label("用量与额度")
    .label(|r| r.0)
    .value(|r| r.1)
    .fill(|r| r.2)
    .capacity(100)
    .target("额度", 50)
    .target_color(t.chart_5)
    .legend(true);

div().flex().flex_col().gap(t.space().s16)
    .child("订单状态").child(orders)
    .child("用量与额度").child(quota)"#
    }),
    chart!("examples.chart_stripes", previews::stripes, |_| {
        r##"use treen::{BarChart, ChartFill, theme::ActiveTheme as _};

// Add this to your theme JSON
// { "colors": { "chart-stripe": "#d97925" } }
let t = cx.theme();
let ink = t.color("chart-stripe").unwrap_or(t.warning);
let stripe = ChartFill::striped(t.background, ink);
let months = [
    ("一月", 36, 52, 65, 44, 31, 24),
    ("二月", 58, 80, 68, 36, 46, 34),
    ("三月", 56, 42, 48, 78, 54, 38),
    ("四月", 72, 64, 88, 56, 62, 48),
    ("五月", 60, 54, 72, 64, 56, 42),
];
BarChart::new("region-orders", months)
    .accessibility_label("各地区订单量")
    .label(|r| r.0)
    .series("华北", |r| r.1)
    .series("华东", |r| r.2)
    .series("华南", |r| r.3)
    .series("华中", |r| r.4)
    .series("西南", |r| r.5)
    .series_with_fill("待分配", stripe, |r| r.6)
    .y_domain(0, 100)
    .y_ticks(5)"##
    }),
];
