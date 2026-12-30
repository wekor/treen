use gpui::prelude::FluentBuilder as _;
use gpui::*;
use harness::hover::{Benchmark, Kind, Series, candle, panel_size};
use treen_ui::{
    AreaChart, BarChart, CandlestickChart, ChartView, LineChart, PieChart, RadarChart, SankeyChart, SegmentedBar,
};

#[cfg(feature = "memory")]
#[global_allocator]
static ALLOCATOR: harness::memory::CountingAllocator<std::alloc::System> =
    harness::memory::CountingAllocator::new(std::alloc::System);

fn chart(series: &Series) -> AnyElement {
    let id = ("plot", series.id);
    let rows = series.rows.iter();
    let format = series.formatter();
    match series.kind {
        Kind::Line | Kind::LineReference | Kind::LineTooltip => LineChart::new(id, rows)
            .when(series.kind == Kind::LineReference, |chart| chart.reference_line(65))
            .when(series.kind == Kind::LineTooltip, |chart| {
                chart.tooltip_content(|tip, _, _| div().child(tip.rows[0].formatted.clone()))
            })
            .label(|row| row.0.clone())
            .series("Value", |row| row.1)
            .y_domain(0, 120)
            .value_format(format)
            .size_full()
            .into_any_element(),
        Kind::Area => AreaChart::new(id, rows)
            .label(|row| row.0.clone())
            .series("Value", |row| row.1)
            .y_domain(0, 120)
            .value_format(format)
            .size_full()
            .into_any_element(),
        #[cfg(feature = "decimal")]
        Kind::WideBar => {
            use treen_ui::{ChartNumber, Decimal};
            // Scale all coefficients equally. The two source representations
            // have identical geometry and tooltip strings.
            let unit = (2 * series.rows.len()) as i128;
            let price = |i| Decimal::from_i128_with_scale(90_071_992_547_409_920_000 + i, 4);
            BarChart::new(id, rows)
                .label(|row| row.0.clone())
                .series("Value", |row| price((row.1 * unit as f64).round() as i128))
                .y_domain(price(0), price(100 * unit))
                .number_format(move |v| {
                    format((v.offset(ChartNumber::Decimal(price(0))) * 10_000.).round() / unit as f64)
                })
                .size_full()
                .into_any_element()
        }
        #[cfg(not(feature = "decimal"))]
        Kind::WideBar => {
            // Keep the same heights and glyphs as the solid case, with source
            // coordinates that collapse to one value if narrowed before scaling.
            let unit = (2 * series.rows.len()) as u128;
            let base = u128::MAX - 100 * unit;
            BarChart::new(id, rows)
                .label(|row| row.0.clone())
                .series("Value", |row| base + (row.1 * unit as f64).round() as u128)
                .y_domain(base, u128::MAX)
                .number_format(move |v| format(v.offset(treen_ui::ChartNumber::Unsigned(base)) / unit as f64))
                .size_full()
                .into_any_element()
        }
        Kind::WindowBar => {
            let x = |row: &(SharedString, f64)| row.0[1..].parse::<usize>().unwrap();
            BarChart::new_visible(id, &series.rows, (3999.5, 4063.5), x)
                .label(|row| row.0.clone())
                .bar_fill_by_row(
                    |row| row.1 >= 60.,
                    |high, bar| if *high { rgb(0x175bae).into() } else { bar.fill },
                )
                .series("Value", |row| row.1)
                .y_domain(0, 100)
                .value_format(format)
                .size_full()
                .into_any_element()
        }
        Kind::Bar | Kind::GradientBar | Kind::IdentityBar | Kind::HorizontalBar => BarChart::new(id, rows)
            .when(series.kind == Kind::IdentityBar, |chart| chart.bar_fill(|m| m.fill))
            .when(series.kind == Kind::GradientBar, |chart| {
                chart.bar_fill_by_row(
                    |row| row.1 >= 60.,
                    |high, bar| {
                        bar.gradient_between(
                            (0., rgb(0xafd9ff)),
                            (100., if *high { rgb(0x175bae) } else { rgb(0x139980) }),
                        )
                    },
                )
            })
            .when(series.kind == Kind::HorizontalBar, |chart| chart.horizontal())
            .label(|row| row.0.clone())
            .series("Value", |row| row.1)
            .y_domain(0, 100)
            .value_format(format)
            .size_full()
            .into_any_element(),
        Kind::Candle => CandlestickChart::new(id, rows)
            .label(|row| row.0.clone())
            .open(|row| candle(row.1).open)
            .high(|row| candle(row.1).high)
            .low(|row| candle(row.1).low)
            .close(|row| candle(row.1).close)
            .y_axis(false)
            .grid(false)
            .value_format(format)
            .size_full()
            .into_any_element(),
        Kind::Pie | Kind::Donut => PieChart::new(id, rows)
            .label(|row| row.0.clone())
            .value(|row| row.1)
            .inner_radius(if series.kind == Kind::Donut { 0.6 } else { 0. })
            .legend(false)
            .value_format(format)
            .size_full()
            .into_any_element(),
        Kind::Radar => RadarChart::new(id, rows)
            .label(|row| row.0.clone())
            .series("Value", |row| row.1)
            .max(100)
            .levels(4)
            .value_format(format)
            .size_full()
            .into_any_element(),
        Kind::Sankey | Kind::SankeyLabels => SankeyChart::new(id, series.links())
            .source(|link| series.rows[link.source].0.clone())
            .target(|link| series.rows[link.target].0.clone())
            .when(series.kind == Kind::SankeyLabels, |chart| chart.node_label(|_| "Node"))
            .value(|link| link.value)
            .node_width(px(12.))
            .node_gap(px(4.))
            .value_format(format)
            .size_full()
            .into_any_element(),
        Kind::Segmented => SegmentedBar::new(id, rows)
            .label(|row| row.0.clone())
            .value(|row| row.1)
            .legend(false)
            .value_format(format)
            .w_full()
            .h(px(16.))
            .into_any_element(),
    }
}

fn main() -> Result<()> {
    Benchmark {
        library: "treen",
        line_paths: 1,
        init: treen_theme::init,
        build: chart,
        panel: |series, cx| panel_size(ChartView::new(series, |s, _| s.chart(), cx)),
    }
    .run()
}
