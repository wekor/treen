//! Bar chart workloads shared by the timing and allocation benchmarks.

use gpui::*;
use treen_theme::ActiveTheme as _;
use treen_ui::{BarChart, ChartFill, SegmentedBar};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    Solid,
    Mixed,
    ByRow,
    Striped,
    Targets,
    Grouped,
    GroupedOneStripe,
    Stacked,
    StackedStripes,
    StackedStripesAndTargets,
    ColorRamp,
    KeyedTracks,
    StaticTracks,
}

use self::Scene::*;
pub const SCENES: [Scene; 13] = [
    Solid,
    Mixed,
    ByRow,
    Striped,
    Targets,
    Grouped,
    GroupedOneStripe,
    Stacked,
    StackedStripes,
    StackedStripesAndTargets,
    ColorRamp,
    KeyedTracks,
    StaticTracks,
];

// Keep the row scope, values, fills and plot size identical for both constructors.
fn tracks(scene: Scene, frame: usize, cx: &App) -> Div {
    let t = cx.theme();
    div()
        .size_full()
        .flex()
        .flex_wrap()
        .content_start()
        .children((0..100usize).map(|i| {
            let parts = [
                ("A", 33 + (i + frame) % 8, ChartFill::solid(t.chart_1)),
                ("B", 12, ChartFill::solid(t.chart_2)),
                ("C", 16, ChartFill::striped(t.muted, t.chart_3)),
                ("D", 10, ChartFill::striped(t.muted, t.chart_5)),
            ];
            let chart = match scene {
                StaticTracks => SegmentedBar::new_static(parts),
                _ => SegmentedBar::new("usage", parts).interactive(false),
            };
            div().id(("row", i)).flex_none().w(px(300.)).h(px(16.)).child(
                chart
                    .label(|row| row.0)
                    .value(|row| row.1)
                    .fill(|row| row.2)
                    .capacity(100)
                    .w(px(240.))
                    .h(px(10.)),
            )
        }))
}

pub fn bars(scene: Scene, frame: usize, cx: &App) -> Div {
    if matches!(scene, KeyedTracks | StaticTracks) {
        return tracks(scene, frame, cx);
    }
    let theme = cx.theme();
    let solid = [theme.chart_1, theme.chart_2, theme.chart_3];
    let striped = |ink: Hsla| ChartFill::striped(theme.background.blend(ink.opacity(0.18)), ink);
    let (count, points) = match scene {
        Scene::ColorRamp => (1, 256),
        Scene::Grouped | Scene::GroupedOneStripe => (12, 5),
        _ => (12, 48),
    };
    div()
        .size_full()
        .p_4()
        .flex()
        .flex_wrap()
        .content_start()
        .gap_4()
        .children((0..count).map(|i: usize| {
            let value = |k: usize| ((k * 7 + i * 13 + frame) % 101 + 1) as f64;
            let chart = BarChart::new(("bars", i), 0..points)
                .w(px(360.))
                .h(px(200.))
                .label(|k| format!("P{k}"))
                .y_domain(0, 120);
            let chart = match scene {
                Scene::KeyedTracks | Scene::StaticTracks => unreachable!(),
                Scene::Solid | Scene::Targets => chart.series("Value", |&k| value(k)),
                Scene::Mixed => chart
                    .x_value(|&k| k + k / 7)
                    .series("Value", |&k| value(k))
                    .moving_average("Mean", 7, |&k| value(k))
                    .secondary_series("Rate", |&k| value(k) / 102.)
                    .secondary_domain(0, 1)
                    .reference_band("Range", 55, 75, theme.chart_2.opacity(0.12))
                    .named_reference_line("Goal", 80, theme.chart_3),
                Scene::Striped => chart.series_with_fill("Value", striped(theme.chart_1), |&k| value(k)),
                Scene::ByRow => chart.series_by_row(|&k| ("Value", value(k), solid[k % solid.len()])),
                Scene::ColorRamp => {
                    chart.series_by_row(|&k| ("Value", value(k), hsla(k as f32 / points as f32, 0.8, 0.5, 1.)))
                }
                Scene::Grouped | Scene::GroupedOneStripe => {
                    let last = if scene == Scene::Grouped {
                        ChartFill::solid(theme.warning)
                    } else {
                        ChartFill::striped(theme.background, theme.warning)
                    };
                    chart
                        .series("A", |&k| value(k))
                        .series("B", |&k| value(k + 1))
                        .series("C", |&k| value(k + 2))
                        .series("D", |&k| value(k + 3))
                        .series("E", |&k| value(k + 4))
                        .series_with_fill("F", last, |&k| value(k + 5))
                }
                Scene::Stacked | Scene::StackedStripes | Scene::StackedStripesAndTargets => {
                    let part = |ink| {
                        if scene == Scene::Stacked {
                            ChartFill::solid(ink)
                        } else {
                            striped(ink)
                        }
                    };
                    chart
                        .stacked()
                        .y_domain(0, 180)
                        .series("Done", |&k| value(k))
                        .series("Sent", |&k| value(k + 1) * 0.35)
                        .series_with_fill("Pending", part(theme.chart_3), |&k| value(k + 2) * 0.25)
                        .series_with_fill("Other", part(theme.chart_5), |&k| value(k + 3) * 0.15)
                }
            };
            let chart = match scene {
                Scene::Targets => chart.target("Goal", |&k| 65. + (k % 24) as f64),
                Scene::StackedStripesAndTargets => chart.target("Goal", |&k| 115. + (k % 24) as f64),
                _ => chart,
            };
            match scene {
                Scene::ColorRamp | Scene::Grouped | Scene::GroupedOneStripe => chart,
                _ => chart.legend(false),
            }
        }))
}
