//! Series compared across spokes that share one scale.

use std::{rc::Rc, sync::Arc};

use gpui::*;
use treen_base::chart::{ValueAxis, extent, from_circle, on_circle};

use super::parts::{
    CURSOR_DOT_RADIUS, ChartTooltipRow, DOT_RADIUS, Format, Labels, PathCache, Shaper, Swatch, TooltipAnchor,
    active_details, coordinates, legend, paint_dot, palette, place_tooltip, plain,
};
use crate::ActiveTheme as _;

const FILL_OPACITY: f32 = 0.6;
pub(super) const MAX_LEVELS: usize = 256;

pub(super) struct Series {
    id: Option<Box<ElementId>>,
    stroke: Option<super::ChartStroke>,
    fill: Option<super::ChartFill>,
    name: SharedString,
    color: Option<Hsla>,
    values: Vec<f64>,
}

impl Series {
    fn swatch(&self, index: usize, cx: &App) -> Swatch {
        Swatch::Fill(self.fill.unwrap_or_else(|| self.color(index, cx).into()))
    }
    fn color(&self, index: usize, cx: &App) -> Hsla {
        self.color.unwrap_or_else(|| palette(index, cx))
    }
}

pub(super) struct Radar {
    pub(super) elements: Vec<AnyElement>,
    pub(super) label_gap: Option<Pixels>,
    pub(super) label_color: Option<Hsla>,
    pub(super) radius: Option<Pixels>,
    pub(super) id: Option<ElementId>,
    pub(super) activate: Option<super::Activate>,
    pub(super) name: Option<SharedString>,
    pub(super) labels: Vec<SharedString>,
    pub(super) row_ids: Vec<ElementId>,
    pub(super) series: Vec<Series>,
    pub(super) max: Option<f64>,
    pub(super) levels: usize,
    pub(super) grid: bool,
    pub(super) dots: bool,
    pub(super) legend: Option<bool>,
    pub(super) controls: super::legend::Controls,
    pub(super) legend_layout: super::parts::LegendLayout,
    pub(super) options: super::common::Features,
    pub(super) tooltip_position: super::ChartTooltipPosition,
    pub(super) interaction: super::common::Interaction,
    pub(super) appear: bool,
    pub(super) format: Option<Format>,
    pub(super) tooltip: Option<super::parts::TooltipContent>,
    pub(super) style: StyleRefinement,
}

impl Radar {
    pub(super) fn push(&mut self, name: SharedString, color: Option<Hsla>, values: Vec<f64>) {
        self.series.push(Series {
            id: None,
            name,
            color,
            values,
            stroke: None,
            fill: None,
        });
    }

    pub(super) fn styled(&mut self, style: super::ChartSeries, values: Vec<f64>) {
        let color = style.stroke.map(|s| s.color).or(style.fill.map(|fill| fill.background));
        self.series.push(Series {
            id: style.id,
            name: style.name,
            color,
            values,
            stroke: style.stroke,
            fill: style.fill,
        });
    }

    pub(super) fn render(mut self, window: &mut Window, cx: &mut App) -> AnyElement {
        if let Some(state) = self.options.placeholder(self.id.as_ref(), false, &self.style, cx) {
            return state;
        }
        let keyed = self.series.iter().any(|s| s.id.is_some());
        if (keyed || self.options.animated() || self.controls.enabled())
            && let Some(id) = &mut self.id
        {
            self.options.reserve(id, self.interaction, window, cx);
        }
        if keyed && let Some(id) = &self.id {
            super::legend::assign_colors(
                id,
                self.series.iter_mut().map(|s| (s.id.as_deref(), Some(&mut s.fill))),
                window,
                cx,
            );
            for s in &mut self.series {
                s.color = s.color.or_else(|| s.fill.map(|f| f.background));
            }
        }
        if self.options.animated()
            && let Some(id) = &self.id
        {
            for (i, s) in self.series.iter_mut().enumerate() {
                super::update::animate(
                    id,
                    super::update::channel("radar", i, s.id.as_deref()),
                    &mut s.values,
                    &self.row_ids,
                    window,
                    cx,
                );
            }
        }
        let mut had_data = false;
        let prepared = self.controls.enabled().then(|| {
            let entries = self
                .series
                .iter_mut()
                .enumerate()
                .map(|(i, s)| {
                    let color = s.color(i, cx);
                    s.color = Some(color);
                    had_data |= s.values.iter().any(|v| v.is_finite());
                    (s.id.as_deref().cloned(), s.name.clone(), s.swatch(i, cx))
                })
                .collect::<Vec<_>>();
            let prepared = self.controls.prepare(
                self.id.as_ref(),
                self.legend_layout,
                self.legend != Some(false),
                entries,
                window,
                cx,
            );
            let mut index = 0;
            self.series.retain(|_| {
                index += 1;
                prepared.visible(index - 1)
            });
            prepared
        });
        let reach = extent(self.series.iter().flat_map(|s| s.values.iter().copied()));
        let len = if reach.is_some() { self.labels.len() } else { 0 };
        // Every spoke starts at zero in the center and ends at the same round maximum.
        let max = self
            .max
            .filter(|max| max.is_finite() && *max > 0.)
            .unwrap_or_else(|| ValueAxis::fit(0., reach.map_or(1., |(_, high)| high.max(0.)), self.levels).max);

        let labels = Labels::shared(self.labels, cx);
        if let Some(state) = self
            .options
            .placeholder(self.id.as_ref(), len == 0 && !had_data, &self.style, cx)
        {
            return state;
        }
        let mut chart = self.id.map(|id| {
            self.options.root(
                (id, self.name.take()),
                Axis::Horizontal,
                super::common::Rows {
                    interaction: self.interaction,
                    len,
                    labels: &labels,
                    keys: &self.row_ids,
                    indices: &[],
                },
                window,
                cx,
            )
        });
        let active = chart.as_ref().and_then(|c| c.active);
        let rows = active.map(|index| {
            let format = self.format.as_deref().unwrap_or(&plain);
            let row = |(i, series): (usize, &Series)| {
                let value = series.values.get(index).copied().filter(|v| v.is_finite())?;
                let mut row = ChartTooltipRow {
                    point_id: self.row_ids.get(index).cloned(),
                    series_id: series.id.as_deref().cloned(),
                    value_color: None,
                    mark: Some(series.swatch(i, cx)),
                    name: series.name.clone(),
                    value,
                    formatted: format(value),
                };
                self.options.edit_value(index, &mut row);
                Some(row)
            };
            self.series.iter().enumerate().filter_map(row).collect::<Vec<_>>()
        });
        let title = active.and_then(|index| labels.get(index).cloned());
        let (datum, tooltip) = active_details(active, title, rows, self.tooltip, window, cx);
        let legend = prepared.map_or_else(
            || {
                self.legend.unwrap_or(self.series.len() > 1).then(|| {
                    let entries = self
                        .series
                        .iter()
                        .enumerate()
                        .map(|(i, series)| (series.name.clone(), series.swatch(i, cx)));
                    legend(entries, self.legend_layout, cx)
                })
            },
            |p| p.legend,
        );

        let progress = chart.as_ref().map_or(1., |c| {
            super::element::entrance(c, self.appear && len > 0, self.options.appear_key(), window, cx)
        });
        let theme = cx.theme();
        let interactive = chart.is_some() && self.interaction.enabled && len > 0;
        let activation = super::element::Activation::bind(
            chart.as_mut().filter(|_| interactive),
            self.activate,
            self.row_ids,
            Vec::new(),
        );
        let plot = RadarPlot {
            elements: self.elements,
            activation,
            tooltip_position: self.tooltip_position,
            progress,
            labels,
            series: self.series,
            max,
            levels: self.levels,
            grid: self.grid,
            dots: self.dots,
            rule: theme.border,
            surface: theme.background,
            gap: self.label_gap.unwrap_or(theme.space().s8),
            label_color: self.label_color,
            radius: self.radius,
            stroke: theme.metrics().chart_line_width,
            active,
            tooltip,
        };
        let Some(chart) = chart else {
            return super::element::render_static(self.name, &self.style, plot, legend, cx);
        };
        super::element::render(chart, &self.style, plot, interactive, legend, datum, cx)
    }
}

struct RadarPlot {
    elements: Vec<AnyElement>,
    label_color: Option<Hsla>,
    radius: Option<Pixels>,
    activation: Option<super::element::Activation>,
    tooltip_position: super::ChartTooltipPosition,
    progress: f32,
    labels: Rc<Labels>,
    series: Vec<Series>,
    max: f64,
    levels: usize,
    grid: bool,
    dots: bool,
    rule: Hsla,
    surface: Hsla,
    gap: Pixels,
    stroke: Pixels,
    active: Option<usize>,
    tooltip: Option<super::parts::Tooltip>,
}

struct RadarLayout {
    labels: Vec<Arc<LineLayout>>,
    shaper: Shaper,
    radius: Pixels,
}

impl RadarPlot {
    fn turn(&self, spoke: usize) -> f32 {
        spoke as f32 / self.labels.len().max(1) as f32
    }
}

fn label_origin(center: Point<Pixels>, radius: Pixels, turn: f32, size: Size<Pixels>) -> Point<Pixels> {
    let anchor = on_circle(center, radius, turn);
    let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
    let align = |v: f32, len: Pixels| {
        if v > 0.1 {
            px(0.)
        } else if v < -0.1 {
            len
        } else {
            len / 2.
        }
    };
    anchor - point(align(sin, size.width), align(-cos, size.height))
}

fn outline(points: &[Point<Pixels>], mut path: PathBuilder, closed: bool) -> Option<Path> {
    let (&first, rest) = points.split_first()?;
    path.move_to(first);
    for &point in rest {
        path.line_to(point);
    }
    if closed {
        path.close();
    }
    path.build().ok()
}

fn paint_run(
    corners: &[Point<Pixels>],
    closed: bool,
    stroke: super::ChartStroke,
    dots: bool,
    fill: super::ChartFill,
    cache: &mut PathCache,
    window: &mut Window,
) {
    if closed && corners.len() >= 3 {
        cache.paint(2, coordinates(corners), fill, window, || {
            outline(corners, PathBuilder::fill(), true)
        });
    }
    let color = stroke.color;
    if corners.len() >= 2 && stroke.width > px(0.) {
        cache.paint(
            (if closed { 3 } else { 4 }, stroke),
            coordinates(corners),
            color,
            window,
            || outline(corners, stroke.path(), closed),
        );
    }
    if dots || corners.len() == 1 {
        for &corner in corners {
            paint_dot(corner, DOT_RADIUS, color, None, window);
        }
    }
}

impl super::element::Plot for RadarPlot {
    type Layout = RadarLayout;
    fn actionable(&self) -> bool {
        self.activation.is_some()
    }

    fn prepaint(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> RadarLayout {
        let mut shaper = Shaper::new(window);
        if let Some(color) = self.label_color {
            shaper = shaper.colored(color);
        }
        // Leave room for a line above and below, and for the widest label on either side.
        let labels: Vec<_> = if self.elements.is_empty() {
            self.labels
                .iter()
                .map(|label| shaper.measure(label, window.text_system()))
                .collect()
        } else {
            Vec::new()
        };
        let sizes: Vec<_> = self
            .elements
            .iter_mut()
            .map(|el| el.layout_as_root(AvailableSpace::min_size(), window, cx))
            .collect();
        let widest = labels
            .iter()
            .map(|line| line.width)
            .chain(sizes.iter().map(|s| s.width))
            .max()
            .unwrap_or_default();
        let tallest = sizes.iter().map(|s| s.height).max().unwrap_or(shaper.line_height);
        let radius = (bounds.size.width / 2. - widest - self.gap)
            .min(bounds.size.height / 2. - tallest - self.gap)
            .max(px(0.));
        let radius = self.radius.map_or(radius, |cap| cap.min(radius));
        let center = bounds.center();
        for (i, size) in sizes.into_iter().enumerate() {
            let origin = label_origin(center, radius + self.gap, self.turn(i), size);
            self.elements[i].prepaint_at(origin, window, cx);
        }
        if let (Some(tooltip), Some(spoke)) = (self.tooltip.take(), self.active) {
            let anchor = on_circle(center, radius, self.turn(spoke));
            place_tooltip(
                tooltip,
                TooltipAnchor::Beside(anchor).position(self.tooltip_position, bounds),
                self.gap + CURSOR_DOT_RADIUS,
                bounds,
                window,
                cx,
            );
        }
        RadarLayout { labels, shaper, radius }
    }

    fn paint(
        &mut self,
        frame: &mut Self::Layout,
        paths: crate::chart::parts::PathScope<'_>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl Fn(Point<Pixels>) -> Option<usize> + 'static {
        let center = bounds.center();
        let radius = frame.radius;
        let shaper = &frame.shaper;
        let spokes = self.labels.len();
        let at = |spoke: usize, share: f32| on_circle(center, radius * share, self.turn(spoke));
        let share = |value: f64| (value / self.max).clamp(0., 1.) as f32 * self.progress;

        paths.with(window, |cache, window| {
            if self.grid && spokes > 0 && radius > px(0.) {
                // A ring per logical pixel already fills the radius.
                let levels = self.levels.min(f32::from(radius) as usize).max(1);
                let paired = spokes.is_multiple_of(2);
                let paths = if paired { spokes / 2 } else { spokes };
                // Concentric contours have the same paint and do not intersect.
                // Submit them together instead of covering every inner tile once
                // per enclosing polygon. Keep the spokes in their own stroke.
                cache.reserve(2 + self.series.len() * 2);
                cache.paint(
                    (0, spokes, levels),
                    [center.x, center.y, radius],
                    self.rule,
                    window,
                    || {
                        let mut ring = PathBuilder::stroke(px(1.));
                        for level in 1..=levels {
                            let share = level as f32 / levels as f32;
                            ring.move_to(at(0, share));
                            for spoke in 1..spokes {
                                ring.line_to(at(spoke, share));
                            }
                            ring.close();
                        }
                        ring.build().ok()
                    },
                );
                cache.paint((1, spokes), [center.x, center.y, radius], self.rule, window, || {
                    let mut line = PathBuilder::stroke(px(1.));
                    for spoke in 0..paths {
                        line.move_to(if paired { at(spoke + paths, 1.) } else { center });
                        line.line_to(at(spoke, 1.));
                    }
                    line.build().ok()
                });
            }
            if self.series.is_empty() || self.progress == 0. {
                return;
            }
            let mut corners = Vec::with_capacity(spokes);
            for (i, series) in self.series.iter().enumerate() {
                let color = series.color(i, cx);
                let stroke = series
                    .stroke
                    .unwrap_or_else(|| super::ChartStroke::new(color, self.stroke));
                let fill = series
                    .fill
                    .filter(|f| !f.is_solid())
                    .unwrap_or_else(|| series.fill.map_or(color, |f| f.background).opacity(FILL_OPACITY).into());
                // Start at a gap so a run through the last and first spokes stays connected.
                let start = series.values.iter().position(|v| !v.is_finite()).unwrap_or(0);
                corners.clear();
                for spoke in (start..spokes).chain(0..start) {
                    let value = series.values[spoke];
                    if value.is_finite() {
                        corners.push(at(spoke, share(value)));
                    } else {
                        paint_run(&corners, false, stroke, self.dots, fill, cache, window);
                        corners.clear();
                    }
                }
                paint_run(
                    &corners,
                    corners.len() == spokes,
                    stroke,
                    self.dots,
                    fill,
                    cache,
                    window,
                );
            }
        });
        if let Some(spoke) = self.active.filter(|&spoke| spoke < spokes) {
            for (i, series) in self.series.iter().enumerate() {
                let value = series.values[spoke];
                if value.is_finite() {
                    paint_dot(
                        at(spoke, share(value)),
                        CURSOR_DOT_RADIUS,
                        series.color(i, cx),
                        Some(self.surface),
                        window,
                    );
                }
            }
        }

        for (spoke, line) in frame.labels.iter().enumerate() {
            let origin = label_origin(
                center,
                radius + self.gap,
                self.turn(spoke),
                size(line.width, shaper.line_height),
            );
            shaper.paint(line, origin, window, cx);
        }
        for label in &mut self.elements {
            label.paint(window, cx);
        }

        let reach = radius + self.gap;
        let hit = move |at: Point<Pixels>| {
            let (turn, distance) = from_circle(center, at);
            (spokes > 0 && distance <= reach).then(|| (turn * spokes as f32).round() as usize % spokes)
        };
        if let Some(activation) = &self.activation {
            activation.hit_test(move |at| hit(at).map(|i| (i, None)));
        }
        hit
    }
}
