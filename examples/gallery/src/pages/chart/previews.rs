//! Live counterparts of the Chart snippets. Labels follow the Gallery locale.

use std::{cell::RefCell, collections::HashMap};

use treen::gpui::*;
use treen::theme::ActiveTheme as _;
use treen::{
    AreaChart, BarChart, CandlestickChart, ChartFill, ChartSeries, ChartStroke, ChartView, LineChart, PieChart,
    RadarChart, SankeyChart, ScatterChart, SegmentedBar,
};

use crate::{Gallery, pages::Preview, tr};

pub(crate) type Views = RefCell<HashMap<&'static str, ChartView<&'static str>>>;

pub(super) fn render(
    title: &'static str,
    preview: Preview,
    draw: fn(&'static str, &App) -> AnyElement,
    cx: &mut Context<Gallery>,
) -> AnyElement {
    if preview.compact {
        return BarChart::new_static(months())
            .accessibility_label(tr("chart.visits"))
            .series(tr("chart.visits"), |m| m.desktop)
            .h(px(96.))
            .into_any_element();
    }

    let mut views = preview.examples.chart_views.borrow_mut();
    let view = views.entry(title).or_insert_with(|| {
        ChartView::new(
            preview.id,
            move |&id, cx| {
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(draw(id, cx))
                    .into_any_element()
            },
            cx,
        )
    });
    view.clone().size_full().into_any_element()
}

fn panel(chart: impl IntoElement) -> AnyElement {
    div().w_full().max_w(px(520.)).child(chart).into_any_element()
}

struct Month {
    number: usize,
    name: SharedString,
    desktop: usize,
    mobile: u64,
    rate: f64,
}

fn months() -> Vec<Month> {
    [
        (186, 80, 0.32),
        (305, 200, 0.41),
        (237, 120, 0.38),
        (73, 190, 0.52),
        (209, 130, 0.47),
        (214, 140, 0.61),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (desktop, mobile, rate))| Month {
        number: index + 1,
        name: tr(&format!("chart.month_{}", index + 1)),
        desktop,
        mobile,
        rate,
    })
    .collect()
}

pub(super) fn mixed(id: &'static str, cx: &App) -> AnyElement {
    let t = cx.theme();
    let ink = t.chart_1;
    let mean = ChartSeries::new(tr("chart.mean")).stroke(ChartStroke::new(t.chart_4, px(2.)).dashed(px(5.), px(3.)));
    panel(
        BarChart::new(id, months())
            .accessibility_label(tr("chart.visits"))
            .row_id(|m| m.number)
            .label(|m| m.name.clone())
            .series_with_color(tr("chart.desktop"), ink, |m| m.desktop)
            .bar_fill_by_row(
                |m| m.desktop >= 250,
                move |met, bar| {
                    let tip = if *met { ink } else { ink.opacity(0.8) };
                    bar.gradient_between((0., ink.opacity(0.3)), (bar.data_range.1, tip))
                },
            )
            .bar_label_by_row(
                |m| m.desktop >= 250,
                |met, _, value| if *met { value.to_string() } else { String::new() },
            )
            .moving_average(mean, 3, |m| m.desktop)
            .secondary_series(
                ChartSeries::new(tr("chart.rate")).stroke(ChartStroke::new(t.chart_5, px(2.))),
                |m| m.rate,
            )
            .y_axis_title(tr("chart.visits"))
            .secondary_title(tr("chart.rate"))
            .secondary_domain(0, 1)
            .secondary_format(|v| format!("{:.0}%", 100. * v))
            .reference_band(tr("chart.range"), 140, 200, t.chart_2.opacity(0.12))
            .named_reference_line(tr("chart.target"), 250, t.chart_3)
            .interactive_legend(true)
            .legend_height(px(44.)),
    )
}

pub(super) fn scatter(id: &'static str, _: &App) -> AnyElement {
    let points = [
        (2, 10),
        (5, 100),
        (5, 20),
        (7, 782),
        (14, 40),
        (15, 20),
        (24, 110),
        (27, 920),
        (32, 90),
    ];
    panel(
        ScatterChart::new_visible(id, &points, (0, 35), |r| r.0)
            .accessibility_label(tr("chart.visits"))
            .x_axis_title(tr("chart.latency"))
            .y_axis_title(tr("chart.visits"))
            .y_log(true)
            .series(tr("chart.visits"), |r| r.1)
            .x_keep_last(true),
    )
}

pub(super) fn usage(id: &'static str, _: &App) -> AnyElement {
    let chart = BarChart::new(id, months().into_iter().take(3))
        .category_count(4)
        .accessibility_label(tr("chart.visits"))
        .row_id(|month| month.number)
        .label(|month| month.name.clone())
        .series(tr("chart.visits"), |month| month.desktop);
    panel(chart)
}

fn visits(id: &'static str) -> BarChart<Month> {
    BarChart::new(id, months())
        .accessibility_label(tr("chart.visits"))
        .row_id(|m| m.number)
        .label(|m| m.name.clone())
        .series(tr("chart.desktop"), |m| m.desktop)
        .series(tr("chart.mobile"), |m| m.mobile)
}

pub(super) fn basic(id: &'static str, _: &App) -> AnyElement {
    BarChart::new(id, months())
        .accessibility_label(tr("chart.visits"))
        .label(|month| month.name.clone())
        .series(tr("chart.visits"), |month| month.desktop)
        .into_any_element()
}

pub(super) fn grouped(id: &'static str, _: &App) -> AnyElement {
    visits(id).appear(true).into_any_element()
}

pub(super) fn stacked(id: &'static str, _: &App) -> AnyElement {
    panel(visits(id).stacked().value_labels(true).tooltip_total(tr("chart.total")))
}

fn desktop_visits(id: &'static str) -> LineChart<Month> {
    LineChart::new(id, months())
        .accessibility_label(tr("chart.visits"))
        .row_id(|m| m.number)
        .label(|m| m.name.clone())
        .series(tr("chart.desktop"), |m| m.desktop)
}

pub(super) fn horizontal(id: &'static str, _: &App) -> AnyElement {
    panel(
        BarChart::new(id, months())
            .accessibility_label(tr("chart.visits"))
            .horizontal()
            .row_id(|m| m.number)
            .label(|m| m.name.clone())
            .series(tr("chart.desktop"), |m| m.desktop)
            .reference_line(225),
    )
}

pub(super) fn line(id: &'static str, _: &App) -> AnyElement {
    panel(
        desktop_visits(id)
            .series(tr("chart.mobile"), |m| m.mobile)
            .tooltip_content(|tip, _, _| {
                let total: f64 = tip.rows.iter().map(|row| row.value).sum();
                div().child(format!("{} · {} {total}", tip.label, tr("chart.total")))
            }),
    )
}

pub(super) fn step(id: &'static str, _: &App) -> AnyElement {
    panel(desktop_visits(id).step().dots())
}

pub(super) fn sparkline(id: &'static str, _: &App) -> AnyElement {
    panel(
        LineChart::new(id, months())
            .accessibility_label(tr("chart.desktop"))
            .series(tr("chart.desktop"), |m| m.desktop)
            .linear()
            .sparkline()
            .h(px(88.)),
    )
}

pub(super) fn area(id: &'static str, _: &App) -> AnyElement {
    panel(
        AreaChart::new(id, months())
            .accessibility_label(tr("chart.visits"))
            .stacked()
            .step()
            .row_id(|m| m.number)
            .label(|m| m.name.clone())
            .series(tr("chart.desktop"), |m| m.desktop)
            .series(tr("chart.mobile"), |m| m.mobile),
    )
}

pub(super) fn formatted(id: &'static str, cx: &App) -> AnyElement {
    let ink = cx.theme().success;
    let ramp = linear_gradient(
        0.,
        linear_color_stop(ink.opacity(0.05), 0.),
        linear_color_stop(ink.opacity(0.6), 1.),
    );
    panel(
        AreaChart::new(id, months())
            .accessibility_label(tr("chart.rate"))
            .linear()
            .y_domain(0, 1)
            .value_format(|share| format!("{:.0}%", share * 100.))
            .row_id(|m| m.number)
            .label(|m| m.name.clone())
            .series_with_fill(tr("chart.rate"), ChartFill::native(ramp, ink), |m| m.rate),
    )
}

fn sources(id: &'static str) -> PieChart<(&'static str, u32)> {
    let sources = [("search", 420), ("direct", 260), ("social", 180), ("referral", 90)];
    PieChart::new(id, sources)
        .accessibility_label(tr("chart.visits"))
        .row_id(|r| r.0)
        .label(|r| tr(&format!("chart.{}", r.0)))
        .value(|r| r.1)
}

pub(super) fn pie(id: &'static str, _: &App) -> AnyElement {
    panel(sources(id).value_labels(true))
}

pub(super) fn donut(id: &'static str, _: &App) -> AnyElement {
    panel(
        sources(id)
            .donut()
            .center_label("950")
            .value_labels(true)
            .legend_position(treen::ChartLegendPosition::Right),
    )
}

pub(super) fn colors(id: &'static str, cx: &App) -> AnyElement {
    let t = cx.theme();
    let orders = [
        ("chart.delivered", 84, t.success),
        ("chart.returned", 16, t.destructive),
    ];
    panel(
        PieChart::new(id, orders)
            .accessibility_label(tr("chart.orders"))
            .inner_radius(0.76)
            .row_id(|r| r.0)
            .label(|r| tr(r.0))
            .value(|r| r.1)
            .color(|r| r.2),
    )
}

pub(super) fn radar(id: &'static str, _: &App) -> AnyElement {
    let spending = [
        ("rent", 90, 80),
        ("food", 65, 70),
        ("travel", 40, 55),
        ("health", 30, 20),
        ("fun", 50, 35),
    ];
    panel(
        RadarChart::new(id, spending)
            .accessibility_label(tr("chart.spending"))
            .row_id(|category| category.0)
            .label(|category| tr(&format!("chart.{}", category.0)))
            .series(tr("chart.this_year"), |category| category.1)
            .series(tr("chart.last_year"), |category| category.2)
            .max(100)
            .levels(5)
            .dots(),
    )
}

pub(super) fn candlestick(id: &'static str, cx: &App) -> AnyElement {
    let prices = [
        (102., 108., 99., 106.),
        (106., 112., 104., 110.),
        (110., 111., 101., 103.),
        (103., 107., 100., 105.),
        (105., 115., 104., 113.),
        (113., 116., 107., 109.),
    ];
    panel(
        CandlestickChart::new(id, months().into_iter().zip(prices))
            .accessibility_label(tr("chart.price"))
            .row_id(|(month, _)| month.number)
            .label(|(month, _)| month.name.clone())
            .open(|(_, price)| price.0)
            .high(|(_, price)| price.1)
            .low(|(_, price)| price.2)
            .close(|(_, price)| price.3)
            .rising(cx.theme().destructive)
            .falling(cx.theme().success),
    )
}

pub(super) fn sankey(id: &'static str, _: &App) -> AnyElement {
    let links = [
        ("search", "home", 420),
        ("direct", "home", 260),
        ("home", "signup", 310),
        ("home", "leave", 370),
        ("signup", "paid", 120),
        ("signup", "free", 190),
    ];
    panel(
        SankeyChart::new(id, links)
            .accessibility_label(tr("chart.visits"))
            .source(|link| link.0)
            .target(|link| link.1)
            .node_label(|id| tr(&format!("chart.{id}")))
            .value(|link| link.2)
            .node_width(px(16.))
            .node_gap(px(24.)),
    )
}

pub(super) fn targets(id: &'static str, _: &App) -> AnyElement {
    let orders = [
        (42, 16, 9, 5, 80),
        (62, 20, 12, 6, 90),
        (58, 14, 18, 8, 105),
        (76, 19, 13, 7, 100),
        (51, 18, 16, 6, 95),
        (64, 18, 20, 8, 120),
    ];
    let chart = BarChart::new(id, months().into_iter().zip(orders))
        .accessibility_label(tr("chart.orders"))
        .row_id(|(month, _)| month.number)
        .label(|(month, _)| month.name.clone())
        .stacked()
        .series(tr("chart.delivered"), |(_, row)| row.0)
        .series(tr("chart.in_transit"), |(_, row)| row.1)
        .series(tr("chart.pending"), |(_, row)| row.2)
        .series(tr("chart.returned"), |(_, row)| row.3)
        .target(tr("chart.target"), |(_, row)| row.4);
    panel(chart)
}

pub(super) fn by_row(id: &'static str, cx: &App) -> AnyElement {
    let t = cx.theme();
    let chart = BarChart::new(id, months())
        .accessibility_label(tr("chart.rate"))
        .row_id(|month| month.number)
        .label(|month| month.name.clone())
        .value_labels(true)
        .max_bar_width(px(30.))
        .bar_radius(px(3.))
        .y_tick_values([0., 0.25, 0.5, 0.75, 1.])
        .x_keep_last(true)
        .tooltip_position(treen::ChartTooltipPosition::Above)
        .series_by_row(|month| match month.number {
            6 => (tr("chart.collecting"), month.rate, t.chart_1),
            _ if month.rate >= 0.4 => (tr("chart.met"), month.rate, t.chart_2),
            _ => (tr("chart.below"), month.rate, t.chart_5),
        })
        .value_format(|v| format!("{:.0}%", v * 100.));
    panel(chart)
}

pub(super) fn segments(id: &'static str, cx: &App) -> AnyElement {
    let t = cx.theme();
    let parts = [
        ("chart.delivered", 52),
        ("chart.in_transit", 23),
        ("chart.pending", 16),
        ("chart.returned", 9),
    ];
    let orders = SegmentedBar::new(id, parts.as_slice())
        .accessibility_label(tr("chart.orders"))
        .row_id(|r| r.0)
        .label(|r| tr(r.0))
        .value(|r| r.1)
        .segment_gap(px(3.))
        .value_labels(true)
        .h(px(64.))
        .legend(true);
    let usage = [
        ("chart.within", 50, ChartFill::solid(t.chart_1)),
        ("chart.over", 18, ChartFill::solid(t.destructive)),
    ];
    let quota = SegmentedBar::new("quota", usage.as_slice())
        .accessibility_label(tr("chart.usage"))
        .row_id(|r| r.0)
        .label(|r| tr(r.0))
        .value(|r| r.1)
        .fill(|r| r.2)
        .capacity(100)
        .target(tr("chart.quota"), 50)
        .target_color(t.chart_5)
        .legend(true);
    let group = |title, bar| div().flex().flex_col().gap(t.space().s16).child(tr(title)).child(bar);
    div()
        .w_full()
        .max_w(px(520.))
        .flex()
        .flex_col()
        .gap(t.space().s32)
        .child(group("chart.orders", orders.into_any_element()))
        .child(group("chart.usage", quota.into_any_element()))
        .into_any_element()
}

pub(super) fn stripes(id: &'static str, cx: &App) -> AnyElement {
    let t = cx.theme();
    let ink = t.color("chart-stripe").unwrap_or(t.warning);
    let stripe = ChartFill::striped(t.background, ink);
    let data = [
        [36, 52, 65, 44, 31, 24],
        [58, 80, 68, 36, 46, 34],
        [56, 42, 48, 78, 54, 38],
        [72, 64, 88, 56, 62, 48],
        [60, 54, 72, 64, 56, 42],
    ];
    let chart = BarChart::new(id, data.into_iter().enumerate())
        .accessibility_label(tr("chart.regions"))
        .row_id(|r| r.0)
        .label(|r| tr(&format!("chart.month_{}", r.0 + 1)))
        .series(tr("chart.north"), |r| r.1[0])
        .series(tr("chart.east"), |r| r.1[1])
        .series(tr("chart.south"), |r| r.1[2])
        .series(tr("chart.central"), |r| r.1[3])
        .series(tr("chart.southwest"), |r| r.1[4])
        .series_with_fill(tr("chart.unassigned"), stripe, |r| r.1[5])
        .y_domain(0, 100)
        .y_ticks(5);
    chart.into_any_element()
}
