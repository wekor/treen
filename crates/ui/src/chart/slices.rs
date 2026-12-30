//! Positive parts of a whole, shared by pies and horizontal segmented bars.

use gpui::*;
use smallvec::SmallVec;
use treen_base::chart::{segment_layout, slice_at};

use super::parts::{ChartTooltipRow, Format, Swatch, Tooltip, legend, palette_colors, plain};
use super::{ChartFill, ChartTooltip};
use crate::{ActiveTheme as _, tr};

fn visible(value: &f64) -> bool {
    value.is_finite() && *value > 0.
}

// Keep the two common columns inline for small charts. Fill them in place
// so a setter doesn't return another copy of the inline buffer.
type Column<T> = SmallVec<[T; 8]>;

pub(super) fn set_column<T, V>(column: &mut Column<V>, rows: &[T], read: impl Fn(&T) -> V) {
    column.clear();
    column.reserve_exact(rows.len());
    column.extend(rows.iter().map(read));
}

fn keep_visible<T>(values: &[f64]) -> impl FnMut(&mut T) -> bool {
    let mut values = values.iter();
    move |_| values.next().is_some_and(visible)
}

pub(super) struct Slices {
    pub(super) pie: Option<Box<super::pie::PieStyle>>,
    id: Option<ElementId>,
    pub(super) name: Option<SharedString>,
    pub(super) value_labels: bool,
    pub(super) center: Option<SharedString>,
    pub(super) activate: Option<super::Activate>,
    pub(super) values: Column<f64>,
    pub(super) labels: Column<SharedString>,
    pub(super) fills: Vec<ChartFill>,
    pub(super) row_ids: Vec<ElementId>,
    pub(super) min_angle: f32,
    pub(super) legend: bool,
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

pub(super) enum Shape {
    Pie(f32),
    Bar(Track),
}

#[derive(Default)]
pub(super) struct Track {
    pub(super) capacity: f64,
    pub(super) min_length: Pixels,
    pub(super) gap: Pixels,
    pub(super) target: Option<(SharedString, f64)>,
    pub(super) target_color: Option<Hsla>,
}

struct Target {
    name: SharedString,
    value: f64,
    color: Hsla,
    at: f32,
}

// Keep the theme palette once. Per-row storage is only needed for
// custom fills or when filtering breaks the original palette order.
pub(super) enum Fills {
    Palette([Hsla; 5]),
    Rows(Vec<ChartFill>),
}

impl Fills {
    fn retain_visible(&mut self, values: &[f64]) {
        match self {
            Self::Rows(fills) => fills.retain_mut(keep_visible(values)),
            Self::Palette(_) => {
                let fills = values
                    .iter()
                    .enumerate()
                    .filter(|(_, value)| visible(value))
                    .map(|(i, _)| self.at(i))
                    .collect();
                *self = Self::Rows(fills);
            }
        }
    }

    pub(super) fn at(&self, index: usize) -> ChartFill {
        match self {
            Self::Palette(colors) => colors[index % colors.len()].into(),
            Self::Rows(fills) => fills[index],
        }
    }

    pub(super) fn all_solid(&self) -> bool {
        match self {
            Self::Palette(_) => true,
            Self::Rows(fills) => fills.iter().all(|fill| fill.is_solid()),
        }
    }
}

enum Geometry {
    Pie {
        hole: f32,
    },
    Bar {
        track: Hsla,
        tick: Option<(f32, Hsla)>,
        min_length: Pixels,
        gap: Pixels,
    },
}

pub(super) struct SlicePlot {
    pub(super) pie: Option<Box<super::pie::PieStyle>>,
    pub(super) progress: f32,
    geometry: Geometry,
    activation: Option<super::element::Activation>,
    pub(super) tooltip_position: super::ChartTooltipPosition,
    gap: f32,
    pub(super) texts: Vec<SharedString>,
    pub(super) center: Option<SharedString>,
    pub(super) ends: Vec<f32>,
    pub(super) fills: Fills,
    pub(super) active: Option<usize>,
    pub(super) tooltip: Option<Tooltip>,
}

impl SlicePlot {
    // Gaps are excluded from the painted segment and its hit area.
    pub(super) fn turns(&self, index: usize) -> (f32, f32) {
        let start = if index == 0 {
            0.
        } else {
            self.ends[index - 1] + self.gap
        };
        let end = self.ends[index];
        self.pie.as_ref().map_or((start, end), |style| style.angles(start, end))
    }

    pub(super) fn radii(&self, i: usize, radius: Pixels, hole: f32) -> (Pixels, Pixels) {
        self.pie
            .as_ref()
            .map_or((radius * hole, radius), |style| style.limits(i, radius, hole))
    }

    fn paint_labels(&self, bounds: Bounds<Pixels>, hole: Option<f32>, window: &mut Window, cx: &mut App) {
        let mut shaper = super::parts::Shaper::new(window);
        let label_color = self.pie.as_ref().and_then(|style| style.label_color);
        if let Some(color) = label_color {
            shaper = shaper.colored(color);
        }
        let height = shaper.line_height;
        let radius = super::pie::outer(bounds);
        let theme = cx.theme();
        let fits = |width: Pixels, room: Pixels| f32::from(width).hypot(f32::from(height)) <= f32::from(room * 2.);
        if let (Some(hole), Some(text)) = (hole, &self.center) {
            let line = shaper.measure(text, window.text_system());
            let inner = if self.pie.is_some() {
                (0..self.ends.len())
                    .map(|i| self.radii(i, radius, hole).0)
                    .reduce(Pixels::min)
                    .unwrap_or_default()
            } else {
                radius * hole
            };
            if fits(line.width, inner) {
                let origin = bounds.center() - point(line.width / 2., height / 2.);
                shaper.paint_colored(&line, origin, theme.foreground, window, cx);
            }
        }
        let mut outside = super::pie::OutsideLabels::default();
        let outside_text = self.pie.as_ref().map_or(&[][..], |style| &style.labels[..]);
        let labels = if outside_text.is_empty() {
            &self.texts[..]
        } else {
            outside_text
        };
        for (i, text) in labels.iter().enumerate() {
            let (from, to) = self.turns(i);
            let mid = (from + to) / 2.;
            let line = shaper.measure(text, window.text_system());
            let center = if let Some(hole) = hole {
                let (inner, outer) = self.radii(i, radius, hole);
                let distance = (inner + outer) / 2.;
                let angle = (to - from).min(0.5) * std::f32::consts::PI;
                let room = (distance * angle.sin()).min(outer - distance);
                if !outside_text.is_empty() || !fits(line.width, room) {
                    if let Some(style) = &self.pie {
                        outside.radius = Some(outer);
                        outside.color = style.line_colors.get(i).copied();
                        outside.gap = style.gap;
                    }
                    outside.paint(bounds, mid, &line, &shaper, window, cx);
                    continue;
                }
                treen_base::chart::on_circle(bounds.center(), distance, mid)
            } else {
                if height > bounds.size.height || line.width + px(4.) > bounds.size.width * (to - from) {
                    continue;
                }
                point(bounds.left() + bounds.size.width * mid, bounds.center().y)
            };
            let origin = center - point(line.width / 2., height / 2.);
            let ink = label_color.unwrap_or_else(|| cx.theme().foreground_on(self.fills.at(i).background));
            shaper.paint_colored(&line, origin, ink, window, cx);
        }
    }
}

impl Slices {
    #[inline]
    pub(super) fn new(id: Option<ElementId>, legend: bool) -> Self {
        Self {
            id,
            name: None,
            value_labels: false,
            pie: None,
            center: None,
            activate: None,
            values: Column::new(),
            labels: Column::new(),
            fills: Vec::new(),
            row_ids: Vec::new(),
            min_angle: 0.,
            legend,
            controls: Default::default(),
            legend_layout: Default::default(),
            options: Default::default(),
            tooltip_position: super::ChartTooltipPosition::Auto,
            interaction: super::common::Interaction::new(true),
            appear: false,
            format: None,
            tooltip: None,
            style: StyleRefinement::default(),
        }
    }

    #[inline]
    pub(super) fn render(mut self, mut shape: Shape, window: &mut Window, cx: &mut App) -> AnyElement {
        if (self.options.animated() || self.controls.enabled())
            && let Some(id) = &mut self.id
        {
            self.options.reserve(id, self.interaction, window, cx);
        }
        if let Some(state) = self.options.placeholder(self.id.as_ref(), false, &self.style, cx) {
            return state;
        }
        let mut values = self.values;
        if let Some(id) = &self.id
            && self.options.animated()
            && !values.is_empty()
        {
            super::update::animate(id, "parts", &mut values, &self.row_ids, window, cx);
        }
        let mut labels = self.labels;
        let mut fills = if self.fills.is_empty() {
            Fills::Palette(palette_colors(cx))
        } else {
            Fills::Rows(self.fills)
        };
        let mut had_data = false;
        let prepared = self.controls.enabled().then(|| {
            let mut items = values
                .iter()
                .enumerate()
                .filter(|(_, v)| visible(v))
                .map(|(i, _)| {
                    (
                        self.row_ids.get(i).cloned(),
                        labels.get(i).cloned().unwrap_or_default(),
                        Swatch::Fill(fills.at(i)),
                    )
                })
                .collect::<Vec<_>>();
            had_data = !items.is_empty();
            let target = items.len();
            if let Shape::Bar(track) = &shape
                && let Some((name, value)) = &track.target
                && !name.is_empty()
                && value.is_finite()
                && *value >= 0.
            {
                items.push((
                    None,
                    name.clone(),
                    Swatch::VerticalTarget(track.target_color.unwrap_or(cx.theme().foreground)),
                ));
            }
            let has_target = items.len() > target;
            let prepared = self
                .controls
                .prepare(self.id.as_ref(), self.legend_layout, self.legend, items, window, cx);
            if let Shape::Bar(track) = &mut shape
                && has_target
                && !prepared.visible(target)
            {
                track.target = None;
            }
            for (i, value) in values.iter_mut().filter(|v| visible(v)).enumerate() {
                if !prepared.visible(i) {
                    *value = f64::NAN;
                }
            }
            prepared
        });
        let mut keys = self.row_ids;
        // Optional accessors may be present even when no values were supplied.
        let len = if values.is_empty() || !values.iter().all(visible) {
            labels.retain_mut(keep_visible(&values));
            fills.retain_visible(&values);
            keys.retain_mut(keep_visible(&values));
            if let Some(style) = &mut self.pie {
                style.radii.retain_mut(keep_visible(&values));
                style.labels.retain_mut(keep_visible(&values));
                style.line_colors.retain_mut(keep_visible(&values));
            }
            values.iter().filter(|value| visible(value)).count()
        } else {
            values.len()
        };
        labels.resize_with(len, SharedString::default);
        if let Some(state) = self
            .options
            .placeholder(self.id.as_ref(), len == 0 && !had_data, &self.style, cx)
        {
            return state;
        }
        let indices = if (self.activate.is_some() || self.options.selection()) && len < values.len() {
            values
                .iter()
                .enumerate()
                .filter_map(|(i, v)| visible(v).then_some(i))
                .collect()
        } else {
            Vec::new()
        };
        let mut chart = self.id.map(|id| {
            self.options.root(
                (id, self.name.take()),
                Axis::Horizontal,
                super::common::Rows {
                    interaction: self.interaction,
                    len,
                    keys: &keys,
                    labels: &labels,
                    indices: &indices,
                },
                window,
                cx,
            )
        });
        let active = chart.as_ref().and_then(|root| root.active);
        let point_id = active.and_then(|i| keys.get(i).cloned());
        let activation = super::element::Activation::bind(
            chart.as_mut().filter(|_| self.interaction.enabled && len > 0),
            self.activate,
            keys,
            indices,
        );
        // Resolve just the selected source row before compacting the value column.
        let source_index = active
            .filter(|_| (self.tooltip.is_some() || self.options.custom_values()) && len < values.len())
            .and_then(|index| {
                values
                    .iter()
                    .enumerate()
                    .filter_map(|(i, value)| visible(value).then_some(i))
                    .nth(index)
            });
        if len < values.len() {
            values.retain(|value| visible(value));
        }
        let track = match &shape {
            Shape::Bar(track) => Some(track),
            Shape::Pie(_) => None,
        };
        let goal = track.and_then(|track| track.target.as_ref());
        let (slices, tick) = segment_layout(
            &values,
            track.map_or(0., |track| track.capacity),
            goal.map(|(_, value)| *value),
        );
        let target = goal.zip(tick).map(|((name, value), at)| Target {
            name: name.clone(),
            value: *value,
            color: track
                .and_then(|track| track.target_color)
                .unwrap_or(cx.theme().foreground),
            at,
        });
        // Only the tooltip needs an unrounded share. Do not derive it from
        // the difference of the two f32 endpoints of a thin sector.
        let mut share = 0.;
        let mut ends: Vec<f32> = slices
            .enumerate()
            .map(|(index, slice)| {
                if active == Some(index) {
                    share = slice.share;
                }
                slice.turns.1
            })
            .collect();
        if self.min_angle > 0. {
            super::segments::space_segments(&mut ends, px(360.), px(self.min_angle), px(0.));
        }
        let tick = target.as_ref().map(|t| (t.at, t.color));
        let target = target.filter(|t| !t.name.is_empty());
        let legend = prepared.map_or_else(
            || {
                self.legend.then(|| {
                    let items = labels
                        .iter()
                        .enumerate()
                        .map(|(i, name)| (name.clone(), Swatch::Fill(fills.at(i))));
                    let marker = target
                        .as_ref()
                        .map(|t| (t.name.clone(), Swatch::VerticalTarget(t.color)));
                    legend(items.chain(marker), self.legend_layout, cx)
                })
            },
            |p| p.legend,
        );
        let mut datum = None;
        let tooltip = active.map(|index| {
            let format = self.format.as_deref().unwrap_or(&plain);
            let percent = ((share * 1000.).round() / 10.).to_string();
            // Insert the caller's text last so it cannot be interpreted as a placeholder.
            let text = tr("chart.share")
                .replace("{percent}", &percent)
                .replace("{value}", &format(values[index]));
            // Only the accessibility tree needs an active descendant. A pointer
            // tooltip is deferred and takes no space in the chart's layout.
            let mut row = ChartTooltipRow {
                point_id,
                series_id: None,
                value_color: None,
                mark: Some(Swatch::Fill(fills.at(index))),
                name: labels[index].clone(),
                value: values[index],
                formatted: text.into(),
            };
            self.options.edit_value(source_index.unwrap_or(index), &mut row);
            datum = window
                .is_a11y_active()
                .then(|| format!("{}: {}", labels[index], row.formatted));
            let total = self.options.total().and_then(|name| {
                let value = values.iter().sum::<f64>();
                if !value.is_finite() {
                    return None;
                }
                let formatted = format(value);
                if let Some(description) = &mut datum {
                    description.push_str(&format!(", {name} {formatted}"));
                }
                Some(ChartTooltipRow {
                    point_id: None,
                    series_id: None,
                    value_color: None,
                    name: name.clone(),
                    value,
                    formatted,
                    mark: None,
                })
            });
            let marker = target.map(|Target { name, value, color, .. }| {
                let formatted = format(value);
                if let Some(description) = &mut datum {
                    description.push_str(&format!(", {name} {formatted}"));
                }
                ChartTooltipRow {
                    point_id: None,
                    series_id: None,
                    value_color: None,
                    mark: Some(Swatch::VerticalTarget(color)),
                    name,
                    value,
                    formatted,
                }
            });
            if let Some(build) = self.tooltip {
                let mut rows = SmallVec::<[_; 2]>::new();
                rows.push(row);
                rows.extend(total);
                rows.extend(marker);
                return ChartTooltip {
                    index: source_index.unwrap_or(index),
                    label: &labels[index],
                    rows: &rows,
                }
                .render(build, window, cx);
            }
            if let Some(total) = total {
                let mut rows = vec![row, total];
                rows.extend(marker);
                return Tooltip::Rows(None, rows);
            }
            match marker {
                Some(marker) => Tooltip::Rows(None, vec![row, marker]),
                None => Tooltip::Single(row),
            }
        });
        let geometry = match shape {
            Shape::Pie(hole) => Geometry::Pie {
                hole: hole.clamp(0., 0.95),
            },
            Shape::Bar(track) => Geometry::Bar {
                min_length: track.min_length,
                gap: track.gap,
                track: cx.theme().muted,
                tick,
            },
        };
        let texts = if self.value_labels && self.pie.as_ref().is_none_or(|s| s.labels.is_empty()) {
            let format = self.format.as_deref().unwrap_or(&plain);
            values.iter().copied().map(format).collect()
        } else {
            Vec::new()
        };
        let plot = SlicePlot {
            pie: self.pie,
            tooltip_position: self.tooltip_position,
            activation,
            gap: 0.,
            texts,
            center: self.center,
            progress: chart.as_ref().map_or(1., |root| {
                super::element::entrance(root, self.appear && len > 0, self.options.appear_key(), window, cx)
            }),
            geometry,
            ends,
            fills,
            active,
            tooltip,
        };
        let Some(chart) = chart else {
            return super::element::render_static(self.name, &self.style, plot, legend, cx);
        };
        super::element::render(
            chart,
            &self.style,
            plot,
            self.interaction.enabled && !values.is_empty(),
            legend,
            datum,
            cx,
        )
    }
}

impl super::element::Plot for SlicePlot {
    type Layout = ();
    fn draws_labels(&self) -> bool {
        self.center.is_some() || !self.texts.is_empty() || self.pie.as_ref().is_some_and(|s| !s.labels.is_empty())
    }

    fn actionable(&self) -> bool {
        self.activation.is_some()
    }

    fn intrinsic_height(&self) -> Option<Pixels> {
        matches!(self.geometry, Geometry::Bar { .. }).then_some(px(12.))
    }

    fn prepaint(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        match self.geometry {
            Geometry::Pie { hole } => self.place_pie_tooltip(bounds, hole, window, cx),
            Geometry::Bar { gap, min_length, .. } => {
                self.gap = super::segments::space_segments(&mut self.ends, bounds.size.width, min_length, gap);
                self.place_segment_tooltip(bounds, window, cx);
            }
        }
    }

    fn paint(
        &mut self,
        _: &mut (),
        paths: crate::chart::parts::PathScope<'_>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl Fn(Point<Pixels>) -> Option<usize> + 'static {
        let hole = match self.geometry {
            Geometry::Pie { hole } => {
                self.paint_pie(paths, bounds, hole, window);
                Some(hole)
            }
            Geometry::Bar { track, tick, .. } => {
                self.paint_segments(bounds, track, tick, window);
                None
            }
        };
        if self.draws_labels() && self.progress == 1. {
            self.paint_labels(bounds, hole, window, cx);
        }
        let ends = std::mem::take(&mut self.ends);
        let gap = self.gap;
        let pie = self.pie.take();
        let active = self.active;
        let index_at = move |at: Point<Pixels>| {
            let fraction = match hole {
                Some(hole) if pie.is_none() => super::pie::turn_at(bounds, hole, at)?,
                Some(_) => treen_base::chart::from_circle(bounds.center(), at).0,
                None => (at.x - bounds.left()) / bounds.size.width,
            };
            let index = slice_at(&ends, fraction)?;
            if let (Some(style), Some(hole)) = (&pie, hole) {
                let start = if index == 0 { 0. } else { ends[index - 1] };
                let (start, end) = style.angles(start, ends[index]);
                let (inner, outer) = style.limits(index, super::pie::outer(bounds), hole);
                let distance = treen_base::chart::from_circle(bounds.center(), at).1;
                let lift = if active == Some(index) {
                    super::pie::LIFT
                } else {
                    px(0.)
                };
                return (outer > inner
                    && (start..=end).contains(&fraction)
                    && (inner..=outer + lift).contains(&distance))
                .then_some(index);
            }
            (index == 0 || fraction >= ends[index - 1] + gap).then_some(index)
        };
        if let Some(activation) = &self.activation {
            // Only actionable charts need a second copy of the compact boundaries.
            let clicked = index_at.clone();
            activation.hit_test(move |at| clicked(at).filter(|_| bounds.contains(&at)).map(|i| (i, None)));
        }
        index_at
    }
}

#[cfg(test)]
mod tests {
    use super::{Column, keep_visible, set_column};

    #[test]
    fn slice_columns_replace_existing_values_and_keep_order_when_they_spill() {
        let values = [0., 1., -1., f64::NAN, 2., 3., 4., 5., 6.];
        let mut rows = Column::new();
        for count in [8, 9] {
            set_column(&mut rows, &values[..count], |v| *v);
            assert_eq!(rows.spilled(), count > 8);
            rows.retain_mut(keep_visible(&values[..count]));
            assert_eq!(&rows[..], &[1., 2., 3., 4., 5., 6.][..count - 3]);
        }
        set_column(&mut rows, &[3, 1], |v| f64::from(*v));
        assert_eq!(&rows[..], &[3., 1.]);
        set_column(&mut rows, &[] as &[f64], |v| *v);
        assert!(rows.is_empty());
    }
}
