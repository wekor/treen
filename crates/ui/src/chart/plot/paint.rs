//! Paint one laid-out frame. Only line and area charts need a path cache.

use gpui::*;
use std::rc::Rc;
use treen_base::chart::{CategoryAxis, monotone_controls};

use super::{
    BarSeries, Bars, Candle, Cartesian, CartesianLayout, Curve, LayerMark, Line, Lines, Marks, SecondaryBars,
    SeriesKey, Spans, TrendColors,
};
use crate::ActiveTheme as _;
use crate::chart::ChartFill;
use crate::chart::parts::{CURSOR_DOT_RADIUS, DOT_RADIUS, PathCache, paint_dot};

const MAX_CANDLE_WIDTH: Pixels = px(16.);

struct PaintedBar {
    index: usize,
    slot: usize,
    bounds: Bounds<Pixels>,
    label: Option<f64>,
    secondary: bool,
    positive: bool,
}

// Clamping to the chart edges can bring even evenly spaced labels together.
fn label_left(center: Pixels, width: Pixels, bounds: Bounds<Pixels>, next: Pixels) -> Option<Pixels> {
    let left = (center - width / 2.).min(bounds.right() - width).max(bounds.left());
    (width <= bounds.size.width && left >= next).then_some(left)
}

// Reusing a device-pixel origin reduces GPUI glyph atlas variants. Move only
// into spare space on the left so the next label still fits at the same gap.
fn label_origin(left: Pixels, limit: Pixels, scale: f32) -> Pixels {
    ((left * scale).floor() / scale).max(limit)
}

// Compare counts directly so a band exactly one device pixel wide stays
// one band, even when the reciprocal of the category count is inexact.
fn subpixel_spacing(axis: CategoryAxis, width: Pixels, scale: f32) -> bool {
    let intervals = if axis.banded {
        axis.len
    } else {
        axis.len.saturating_sub(1)
    };
    width > px(0.) && width * scale < px(intervals as f32)
}

/// Only the paint pass groups categories. Hit testing, keyboard navigation and
/// tooltips continue to use the original row indices.
#[derive(Clone, Copy)]
struct PixelColumns {
    origin: Pixels,
    length: Pixels,
    spacing: f32,
    scale: f32,
    first: Pixels,
    last: Pixels,
}

impl PixelColumns {
    fn new(plot: Bounds<Pixels>, axis: Axis, slots: CategoryAxis, window: &Window) -> Self {
        let scale = window.scale_factor();
        let origin = plot.origin.along(axis);
        let first = window.pixel_snap(origin);
        let last = (window.pixel_snap(plot.bottom_right().along(axis)) - px(1.) / scale).max(first);
        Self {
            origin,
            length: plot.size.along(axis),
            spacing: slots.spacing(),
            scale,
            first,
            last,
        }
    }

    fn width(self) -> Pixels {
        px(1.) / self.scale
    }

    fn start(self, center: Pixels) -> Pixels {
        ((center * self.scale).floor() / self.scale).clamp(self.first, self.last)
    }

    // Only evenly spaced bands reach this path. Keep the same operation order
    // as category_position so a center on a pixel boundary stays in its column.
    fn ranges(self, len: usize) -> impl Iterator<Item = (Pixels, std::ops::Range<usize>)> {
        let center = move |i| self.origin + self.length * ((i as f32 + 0.5) * self.spacing);
        let mut start = 0;
        let mut next = (len > 0).then(|| self.start(center(0)));
        std::iter::from_fn(move || {
            let left = next.take()?;
            let first = start;
            start += 1;
            while start < len {
                let column = self.start(center(start));
                if column != left {
                    next = Some(column);
                    break;
                }
                start += 1;
            }
            Some((left, first..start))
        })
    }
}

impl crate::chart::element::Plot for Cartesian {
    type Layout = CartesianLayout;

    fn cursor_marks(&self) -> Option<crate::chart::element::ChartHitTest> {
        self.activation.as_ref().filter(|_| self.track_marks)?.test()
    }

    fn actionable(&self) -> bool {
        self.activation.is_some()
    }

    fn prepaint(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> Self::Layout {
        self.layout(bounds, window, cx)
    }

    fn paint(
        &mut self,
        layout: &mut Self::Layout,
        paths: crate::chart::parts::PathScope<'_>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl Fn(Point<Pixels>) -> Option<usize> + 'static {
        let plot = layout.plot;
        let look = self.look;
        let active = self.active.filter(|&index| index < self.categories.len);

        let axis = self.category_axis;
        let length = plot.size.along(axis);
        let reverse = self.reversed();
        let slots = self.slots();
        let dense = self.coords().is_none() && subpixel_spacing(slots, length, window.scale_factor());
        if let Some(link) = self.extras.as_mut().and_then(|e| e.link.as_mut()) {
            link.paint(plot, axis, active.is_none(), reverse, window, cx);
        }
        let columns = (self.categories.banded && dense).then(|| PixelColumns::new(plot, axis, slots, window));
        if let (true, Some(index)) = (self.categories.banded, active) {
            let center = self.category_position(plot, index);
            let (start, width) = match columns {
                Some(columns) => (columns.start(center), columns.width()),
                None => {
                    let band = length * self.spacing();
                    (center - band / 2., band)
                }
            };
            let bounds = self.band_bounds(
                start,
                start + width,
                plot.origin.along(axis.invert()),
                plot.bottom_right().along(axis.invert()),
            );
            window.paint_quad(fill(bounds, look.band));
        }
        for rule in self.rules() {
            let Some(high) = rule.high else {
                continue;
            };
            let a = rule.low.max(self.axis.min);
            let b = high.min(self.axis.max);
            if a < b {
                let bounds = self.band_bounds(
                    plot.origin.along(axis),
                    plot.bottom_right().along(axis),
                    self.value_position(plot, a),
                    self.value_position(plot, b),
                );
                window.paint_quad(fill(bounds, rule.color));
            }
        }
        if self.grid {
            let dashed = self.extras.as_ref().is_some_and(|e| e.grid_dashed);
            let mut grid = |bounds: Bounds<Pixels>, direction: Axis| {
                if dashed {
                    let mut edge = Edges::default();
                    if direction == Axis::Horizontal {
                        edge.top = px(1.);
                    } else {
                        edge.left = px(1.);
                    }
                    window.paint_quad(quad(
                        bounds,
                        px(0.),
                        transparent_black(),
                        edge,
                        look.grid,
                        BorderStyle::Dashed,
                    ));
                } else {
                    window.paint_quad(fill(bounds, look.grid));
                }
            };
            let count = self.extras.as_ref().map_or(0, |e| e.grid_columns);
            if count > 0 && length > px(0.) {
                for i in 0..=count {
                    let a = plot.origin.along(axis) + (length - px(1.)).max(px(0.)) * (i as f32 / count as f32);
                    grid(
                        self.band_bounds(
                            a,
                            a + px(1.),
                            plot.origin.along(axis.invert()),
                            plot.bottom_right().along(axis.invert()),
                        ),
                        axis.invert(),
                    );
                }
            }
            for value in self.ticks() {
                let position = self.value_position(plot, value).floor();
                let bounds = self.band_bounds(
                    plot.origin.along(axis),
                    plot.bottom_right().along(axis),
                    position,
                    position + px(1.),
                );
                grid(bounds, axis);
            }
        }

        // Only marks move. Keep the axes, hit testing and label layout in
        // their final coordinates for the entire entrance.
        let mut painted = Vec::new();
        let mut layer_points = Vec::new();
        let mut regions = Vec::new();
        let mut children = layout.children.iter_mut();
        match &self.marks {
            Marks::Layers(layers) if self.progress > 0. && !plot.is_empty() => {
                if let Some(index) = active {
                    let a = self.category_position(plot, index).floor();
                    window.paint_quad(fill(
                        self.band_bounds(
                            a,
                            a + px(1.),
                            plot.origin.along(axis.invert()),
                            plot.bottom_right().along(axis.invert()),
                        ),
                        look.rule,
                    ));
                }
                let mut clip = plot;
                clip.size = clip.size.apply_along(axis, |v| v * self.progress);
                window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
                    paths.with(window, |cache, window| {
                        if self.interactive {
                            cache.retain_outlines();
                        }
                        for layer in layers {
                            match layer {
                                LayerMark::Candles { prices, trend, slot } => {
                                    self.paint_candles(plot, prices, *trend, None, window);
                                    if self.interactive {
                                        let half = self.candle_width(plot) / 2.;
                                        for (index, c) in prices.iter().enumerate().filter(|(_, c)| c.is_complete()) {
                                            let x = self.x(plot, index);
                                            let top = self.y(plot, c.high);
                                            let bottom = self.y(plot, c.low).max(top + px(1.));
                                            painted.push(PaintedBar {
                                                index,
                                                slot: *slot,
                                                bounds: Bounds::from_corners(
                                                    point(x - half, top),
                                                    point(x + half, bottom),
                                                ),
                                                label: None,
                                                secondary: false,
                                                positive: true,
                                            });
                                        }
                                    }
                                }
                                LayerMark::Target {
                                    spans,
                                    slot,
                                    color,
                                    spacing,
                                } => {
                                    let band = length * *spacing;
                                    let width = (band * look.bar_ratio + px(4.))
                                        .min(look.max_bar_width + px(4.))
                                        .min(band);
                                    let along = axis.invert();
                                    let thickness = px(2.).min(plot.size.along(along));
                                    for (local, (_, value)) in spans.iter().enumerate() {
                                        if !self.in_domain(value) {
                                            continue;
                                        }
                                        let index = spans.row(local);
                                        let center = self.category_position(plot, index);
                                        let start = (self.value_position(plot, value) - thickness / 2.)
                                            .max(plot.origin.along(along))
                                            .min(plot.bottom_right().along(along) - thickness);
                                        let bounds = self.band_bounds(
                                            center - width / 2.,
                                            center + width / 2.,
                                            start,
                                            start + thickness,
                                        );
                                        window.paint_quad(fill(bounds, *color).corner_radii(thickness / 2.));
                                        if self.interactive {
                                            painted.push(PaintedBar {
                                                index,
                                                slot: *slot,
                                                bounds,
                                                label: None,
                                                secondary: false,
                                                positive: true,
                                            });
                                        }
                                    }
                                }
                                LayerMark::Custom(layer) => {
                                    let info = children.next().unwrap();
                                    layer.paint(self, plot, cache, info, window, cx);
                                    layer_points.append(&mut info.points);
                                    regions.append(&mut info.regions);
                                }
                                LayerMark::Bars {
                                    bars,
                                    offset,
                                    slots,
                                    spacing,
                                } => {
                                    let band = length * *spacing;
                                    let group = (band * look.bar_ratio).min(look.max_bar_width * *slots as f32);
                                    let start = painted.len();
                                    self.paint_bar_series(
                                        plot,
                                        bars,
                                        (band, group, *slots, *offset),
                                        &mut painted,
                                        window,
                                    );
                                    for mark in &mut painted[start..] {
                                        mark.slot = bars.series[mark.slot].slot;
                                    }
                                }
                                LayerMark::Lines(lines) => {
                                    lines.paint(self, plot, cache, window);
                                    if self.interactive && (lines.scatter || self.activation.is_some()) {
                                        for line in &lines.series {
                                            for (i, (_, value)) in line.spans.iter().enumerate() {
                                                if line.in_domain(self, value) {
                                                    layer_points.push((
                                                        line.point(self, plot, i),
                                                        line.spans.row(i),
                                                        line.slot,
                                                    ));
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    });
                });
            }
            Marks::Layers(_) => {}
            _ if self.progress == 0. => {}
            Marks::Bars(bars) => {
                let mut bounds = plot;
                if self.progress < 1. {
                    let value_axis = axis.invert();
                    let zero = self.value_position(plot, self.baseline());
                    bounds.origin = plot
                        .origin
                        .apply_along(value_axis, |p| zero + (p - zero) * self.progress);
                    bounds.size = plot.size.apply_along(value_axis, |length| length * self.progress);
                }
                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                    self.paint_bars(bounds, bars, columns, &mut painted, window)
                });
                if let Some(lines) = &bars.overlays {
                    let mut clip = plot;
                    clip.size = clip.size.apply_along(axis, |length| length * self.progress);
                    window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
                        paths.with(window, |cache, window| {
                            if self.interactive {
                                cache.retain_outlines();
                            }
                            lines.paint(self, plot, cache, window);
                        })
                    });
                }
            }
            Marks::Candles { prices, trend } => {
                let mut bounds = plot;
                bounds.size.width *= self.progress;
                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                    self.paint_candles(plot, prices, *trend, columns, window)
                })
            }
            Marks::Lines(lines) => paths.with(window, |cache, window| {
                // Reuse the stroke on the first hover. Areas also retain a fill,
                // so keep both outlines up front only for dense area charts.
                if self.interactive && (!lines.area || dense) {
                    cache.retain_outlines();
                }
                // Reveal the existing paths without rebuilding their outlines.
                let clip = (self.progress < 1.).then(|| {
                    let mut mask = window.content_mask();
                    let right = plot.left() - DOT_RADIUS + (plot.size.width + DOT_RADIUS * 2.) * self.progress;
                    mask.bounds.size.width = (right - mask.bounds.left()).max(px(0.));
                    mask
                });
                window.with_content_mask(clip, |window| lines.paint(self, plot, cache, window));
            }),
        }

        if let Some(color) = self.bar_label_color
            && self.progress == 1.
            && !painted.is_empty()
        {
            self.paint_values(layout, &painted, color, window, cx);
        }
        if let (Some(index), Some(slot)) = (active, self.active_series)
            && let Some(mark) = painted.iter().find(|bar| {
                let id = if let Marks::Bars(b) = &self.marks {
                    b.series[bar.slot].slot
                } else {
                    bar.slot
                };
                bar.index == index && slot == id
            })
        {
            window.paint_quad(quad(
                mark.bounds,
                px(0.),
                transparent_black(),
                px(1.),
                cx.theme().foreground,
                BorderStyle::Solid,
            ));
        }
        if (!self.references.is_empty() || !self.rules().is_empty()) && !plot.is_empty() {
            self.paint_references(plot, window);
        }
        match axis {
            Axis::Horizontal => self.paint_vertical_labels(layout, bounds, window, cx),
            Axis::Vertical => self.paint_horizontal_labels(layout, bounds, window, cx),
        }

        if let Some(captions) = &layout.captions {
            let shaper = &layout.shaper;
            for (origin, line) in &captions.titles {
                shaper.paint(line, *origin, window, cx);
            }
            let mut next = bounds.left();
            let mut upper = plot.bottom() + shaper.line_height;
            for (fraction, line) in &captions.ticks {
                let origin = match axis {
                    Axis::Horizontal => {
                        let y = plot.bottom() - plot.size.height * *fraction - shaper.line_height / 2.;
                        if y + shaper.line_height > upper {
                            continue;
                        }
                        upper = y;
                        point(plot.right() + look.gap, y)
                    }
                    Axis::Vertical => {
                        let center = plot.left() + plot.size.width * *fraction;
                        let Some(left) = label_left(center, line.width, bounds, next) else {
                            continue;
                        };
                        next = left + line.width + look.gap;
                        point(left, layout.value_top - shaper.line_height - look.gap)
                    }
                };
                shaper.paint(line, origin, window, cx);
            }
        }
        if let Some(legend) = &mut layout.legend {
            legend.paint(window, cx);
        }

        let categories = self.categories;
        let bottom = match axis {
            Axis::Horizontal => layout.hit_bottom,
            Axis::Vertical => plot.bottom(),
        };
        let start = plot.origin.along(axis);
        let coords = self.coords().cloned();
        let layered = matches!(self.marks, Marks::Layers(_));
        let scatter = match &self.marks {
            Marks::Layers(_) if !layer_points.is_empty() => {
                Some(Rc::new(super::spatial::SpatialIndex::new(layer_points, plot)))
            }
            Marks::Lines(lines) if (lines.scatter || self.track_marks) && self.interactive => {
                let mut markers = Vec::new();
                for line in lines.series.iter().filter(|s| !s.overlay) {
                    for (i, (_, value)) in line.spans.iter().enumerate().take(categories.len) {
                        if self.in_domain(value) {
                            markers.push((point(self.x(plot, i), self.y(plot, value)), i, line.slot));
                        }
                    }
                }
                Some(Rc::new(super::spatial::SpatialIndex::new(markers, plot)))
            }
            _ => None,
        };
        let nearest = move |at: Point<Pixels>| scatter.as_ref()?.nearest(at);
        let scatter = match &self.marks {
            Marks::Lines(lines) => lines.scatter,
            Marks::Layers(layers) => layers
                .iter()
                .all(|l| matches!(l, LayerMark::Custom(_)) || matches!(l,LayerMark::Lines(lines) if lines.scatter)),
            _ => false,
        };
        let hit = nearest.clone();
        let layer_bars = if layered && !painted.is_empty() {
            Some(Rc::new(std::mem::take(&mut painted)))
        } else {
            None
        };
        let regions = (!regions.is_empty()).then(|| Rc::new(regions));
        let layer_hit = move |at: Point<Pixels>, marker: Option<(usize, Option<usize>)>| {
            let region = regions
                .as_ref()
                .and_then(|regions| regions.iter().rev().find_map(|r| r.hit(at)));
            let marker = match (marker, region) {
                (Some(a), Some(b)) if a.1 > b.1 => Some(a),
                _ => region.or(marker),
            };
            let bar = layer_bars
                .as_ref()
                .and_then(|bars| bars.iter().rev().find(|b| b.bounds.contains(&at)));
            match bar {
                Some(b) if marker.is_none_or(|(_, slot)| slot.is_none_or(|s| b.slot > s)) => {
                    Some((b.index, Some(b.slot)))
                }
                _ => marker,
            }
        };
        let hover = layer_hit.clone();
        let index_at = move |at: Point<Pixels>| {
            if layered
                && plot.contains(&at)
                && let Some((i, _)) = hover(at, nearest(at))
            {
                return Some(i);
            }
            if scatter {
                return nearest(at).map(|(i, _)| i);
            }
            if at.y >= bottom || length <= px(0.) {
                return None;
            }
            let fraction = (at.along(axis) - start) / length;
            coords.as_ref().map_or_else(
                || slots.index_at(fraction).filter(|&i| i < categories.len),
                |c| c.nearest(fraction),
            )
        };
        if let Some(activation) = &self.activation {
            if let Marks::Bars(bars) = &self.marks {
                for bar in &mut painted {
                    bar.slot = bars.series[bar.slot].slot;
                }
                activation.hit_test(move |at| {
                    if !plot.contains(&at) {
                        return None;
                    }
                    painted
                        .iter()
                        .rev()
                        .find(|bar| bar.bounds.contains(&at))
                        .map(|bar| (bar.index, Some(bar.slot)))
                });
            } else if layered {
                let fallback = index_at.clone();
                let has_lines = matches!(&self.marks, Marks::Layers(items) if items.iter().any(|l|matches!(l,LayerMark::Lines(lines) if !lines.scatter)));
                activation.hit_test(move |at| {
                    if !plot.contains(&at) {
                        return None;
                    }
                    layer_hit(at, hit(at)).or_else(|| {
                        if has_lines {
                            fallback(at).map(|i| (i, None))
                        } else {
                            None
                        }
                    })
                });
            } else if scatter {
                activation.hit_test(hit);
            } else {
                let index_at = index_at.clone();
                activation.hit_test(move |at| {
                    hit(at).or_else(|| index_at(at).filter(|_| plot.contains(&at)).map(|i| (i, None)))
                });
            }
        }
        index_at
    }
}

// Intersect the ranges of permissible slopes from the start of this
// segment. Never discard an extremum or a repeated x coordinate, and
// bound deviation at every omitted vertex to 1/2048 of a logical pixel.
fn linear_segments(points: &[Point<Pixels>], mut emit: impl FnMut(Point<Pixels>)) {
    let mut start = 0;
    while start + 1 < points.len() {
        let origin = points[start];
        let mut end = start + 1;
        let dir = points[end].y.cmp(&origin.y);
        let sign = points[end].x.cmp(&origin.x);
        let mut lower = f32::NEG_INFINITY;
        let mut upper = f32::INFINITY;
        if !sign.is_eq() {
            for j in start + 1..points.len() {
                let p = points[j];
                if p.y.cmp(&points[j - 1].y) != dir || p.x.cmp(&points[j - 1].x) != sign {
                    break;
                }
                let dx = (p.x - origin.x).abs();
                let slope = (p.y - origin.y) / dx;
                if !(lower..=upper).contains(&slope) {
                    break;
                }
                let tolerance = px(1. / 2048.) / dx;
                lower = lower.max(slope - tolerance);
                upper = upper.min(slope + tolerance);
                end = j;
            }
        }
        emit(points[end]);
        start = end;
    }
}

/// Continue a path from `points[0]`. `reversed` walks a step curve back along the same corners.
pub(in crate::chart) fn trace(path: &mut PathBuilder, points: &[Point<Pixels>], curve: Curve, reversed: bool) {
    match curve {
        Curve::Linear => linear_segments(points, |p| path.line_to(p)),
        Curve::Step => {
            for pair in points.windows(2) {
                let corner = if reversed {
                    point(pair[0].x, pair[1].y)
                } else {
                    point(pair[1].x, pair[0].y)
                };
                path.line_to(corner);
                path.line_to(pair[1]);
            }
        }
        Curve::Smooth => {
            let controls = monotone_controls(points);
            let mut i = 0;
            while i < controls.len() {
                let count = straight_run(&points[i..], &controls[i..]);
                if count > 1 {
                    i += count;
                    path.line_to(points[i]);
                } else {
                    let [first, second] = controls[i];
                    i += 1;
                    path.cubic_bezier_to(points[i], first, second);
                }
            }
        }
    }
}

/// A smooth stroke with more turns than device columns cannot resolve all
/// its peaks. Keep the exact curve for monotone runs, even at high density.
fn unresolved_turns(points: &[Point<Pixels>], scale: f32) -> bool {
    let columns = ((points[points.len() - 1].x - points[0].x) * scale).ceil().as_f32() as usize;
    points.len().saturating_sub(2) > columns
        && points
            .windows(3)
            .filter(|p| (p[1].y > p[0].y && p[1].y > p[2].y) || (p[1].y < p[0].y && p[1].y < p[2].y))
            .nth(columns)
            .is_some()
}

/// Round joins extend one stroke radius on either side of a turn. Once
/// turns outnumber device columns, group by at least that radius. Keep
/// both extremes in source order. The caller also draws both endpoints.
fn stroke_extrema(points: &[Point<Pixels>], scale: f32, stroke: Pixels, mut emit: impl FnMut(Point<Pixels>)) {
    let width = (px(1.) / scale).max(stroke / 2.);
    let column = |p: &Point<Pixels>| (p.x / width).floor();
    for group in points.chunk_by(|a, b| column(a) == column(b)) {
        let (mut low, mut high) = (group[0], group[0]);
        for &p in &group[1..] {
            if p.y < low.y {
                low = p;
            } else if p.y > high.y {
                high = p;
            }
        }
        if low.x > high.x {
            std::mem::swap(&mut low, &mut high);
        }
        emit(low);
        if high != low {
            emit(high);
        }
    }
}

/// GPUI bins every segment on every paint, even when the outline is cached.
/// Merge consecutive straight cubics only in the drawn path. A cubic stays
/// inside its control hull, so bounding all controls and endpoints against
/// the first chord bounds the error against the final chord to twice this.
fn straight_run(points: &[Point<Pixels>], controls: &[[Point<Pixels>; 2]]) -> usize {
    const TOLERANCE: Pixels = px(1. / 2048.);
    let origin = points[0];
    let dx = points[1].x - origin.x;
    if dx == px(0.) {
        return 0;
    }
    let direction = points[1].y.cmp(&origin.y);
    let slope = (points[1].y - origin.y) / dx;
    let aligned = |p: Point<Pixels>| (p.y - origin.y - (p.x - origin.x) * slope).abs() <= TOLERANCE;
    for (i, &[a, b]) in controls.iter().enumerate() {
        let end = points[i + 1];
        if end.y.cmp(&points[i].y) != direction || !aligned(a) || !aligned(b) || !aligned(end) {
            return i;
        }
    }
    controls.len()
}

impl Cartesian {
    fn paint_references(&self, plot: Bounds<Pixels>, window: &mut Window) {
        let axis = self.category_axis;
        let mut border = Edges::default();
        match axis {
            Axis::Horizontal => border.top = px(1.),
            Axis::Vertical => border.left = px(1.),
        }
        let named = self
            .rules()
            .iter()
            .filter(|r| r.high.is_none())
            .map(|r| (r.low, r.color));
        for (value, color) in self
            .references
            .iter()
            .map(|v| (*v, self.look.muted_foreground))
            .chain(named)
        {
            if !self.in_domain(value) {
                continue;
            }
            // Keep the whole stroke inside the plot at either end of the domain.
            let thickness = plot.size.along(axis.invert()).min(px(1.));
            let pos = self
                .value_position(plot, value)
                .min(plot.bottom_right().along(axis.invert()) - thickness);
            let bounds = self.band_bounds(
                plot.origin.along(axis),
                plot.bottom_right().along(axis),
                pos,
                pos + thickness,
            );
            window.paint_quad(quad(
                bounds,
                px(0.),
                transparent_black(),
                border,
                color,
                BorderStyle::Dashed,
            ));
        }
    }

    fn paint_vertical_labels(
        &self,
        layout: &CartesianLayout,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let plot = layout.plot;
        let look = self.look;
        let shaper = &layout.shaper;
        for (value, line) in &layout.ticks {
            let y = self.y(plot, *value) - shaper.line_height / 2.;
            let x = if self.extras.as_ref().is_some_and(|e| e.inside) {
                plot.left() + look.gap
            } else {
                plot.left() - look.gap - line.width
            };
            shaper.paint(line, point(x, y), window, cx);
        }
        if let Some(stride) = layout.label_stride {
            let reserved = self.last_tick().and_then(|index| {
                let text = self.category_label(index).filter(|text| !text.is_empty())?;
                let line = shaper.measure(text, window.text_system());
                label_left(self.x(plot, index), line.width, bounds, bounds.left()).map(|x| (index, x))
            });
            let mut next = bounds.left();
            for (index, text) in self.category_labels(stride) {
                let center = self.x(plot, index);
                if text.is_empty() || center < next {
                    continue;
                }
                let line = shaper.measure(text, window.text_system());
                let Some(left) = label_left(center, line.width, bounds, next) else {
                    continue;
                };
                if reserved.is_some_and(|(last, x)| index != last && left + line.width + look.gap > x) {
                    continue;
                }
                let origin = label_origin(left, next, window.scale_factor());
                next = left + line.width + look.gap;
                shaper.paint(&line, point(origin, layout.label_top), window, cx);
            }
        }
    }

    fn paint_horizontal_labels(
        &self,
        layout: &CartesianLayout,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let plot = layout.plot;
        let gap = self.look.gap;
        let shaper = &layout.shaper;
        let mut next = bounds.left();
        for (value, line) in &layout.ticks {
            let center = self.value_position(plot, *value);
            let Some(left) = label_left(center, line.width, bounds, next) else {
                continue;
            };
            let y = if self.extras.as_ref().is_some_and(|e| e.inside) {
                plot.bottom() - gap - shaper.line_height
            } else {
                plot.bottom() + gap
            };
            shaper.paint(line, point(left, y), window, cx);
            next = left + line.width + gap;
        }
        if let Some(stride) = layout.label_stride {
            let mut next = plot.top();
            for (index, text) in self.category_labels(stride) {
                let center = self.category_position(plot, index);
                let top = (center - shaper.line_height / 2.)
                    .min(plot.bottom() - shaper.line_height)
                    .max(plot.top());
                if text.is_empty() || top < next || top + shaper.line_height > plot.bottom() {
                    continue;
                }
                if let Some(last) = self.last_tick()
                    && last != index
                {
                    let last_top = (self.category_position(plot, last) - shaper.line_height / 2.)
                        .min(plot.bottom() - shaper.line_height);
                    if top + shaper.line_height > last_top {
                        continue;
                    }
                }
                let available = plot.left() - gap - bounds.left();
                if let Some(line) = shaper.fit(text, available, window, cx) {
                    shaper.paint(&line, point(plot.left() - gap - line.width, top), window, cx);
                    next = top + shaper.line_height;
                }
            }
        }
    }

    fn paint_values(
        &self,
        layout: &CartesianLayout,
        bars: &[PaintedBar],
        color: Hsla,
        window: &mut Window,
        cx: &mut App,
    ) {
        let plot = layout.plot;
        let shaper = &layout.shaper;
        let gap = self.look.gap / 2.;
        let format = self.value_format.as_deref().unwrap_or(&super::plain);
        let bottom = if layout.label_stride.is_some() {
            layout.label_top
        } else {
            layout.hit_bottom
        };
        let mask = (self.category_axis == Axis::Horizontal).then(|| ContentMask {
            bounds: Bounds::from_corners(point(plot.left(), layout.value_top), point(plot.right(), bottom)),
        });
        window.with_content_mask(mask, |window| {
            for bar in bars {
                let Some(value) = bar.label else {
                    continue;
                };
                let (axis, format) = if bar.secondary {
                    let Some(extra) = self.extras.as_ref() else { continue };
                    (
                        extra.secondary.unwrap_or(self.axis),
                        extra.secondary_format.as_deref().unwrap_or(&super::plain),
                    )
                } else {
                    (self.axis, format)
                };
                if !(axis.min..=axis.max).contains(&value) {
                    continue;
                };
                let b = bar.bounds;
                if !b.intersects(&plot) {
                    continue;
                }
                let text = if let Some(extra) = self.extras.as_ref()
                    && let Some(label) = &extra.bar_label
                {
                    let series = match &self.marks {
                        Marks::Bars(bars) => bars.series[bar.slot].slot,
                        _ => bar.slot,
                    };
                    let index = extra.order.get(bar.index).copied().unwrap_or(bar.index);
                    let origin = extra.source.as_ref().and_then(|s| {
                        if bar.secondary {
                            s.origins.secondary
                        } else {
                            s.origins.y
                        }
                    });
                    label(index, series, crate::ChartNumber::restore(origin, value))
                } else {
                    format(value)
                };
                if text.is_empty() {
                    continue;
                }
                let line = shaper.measure(&text, window.text_system());
                let mut inside = false;
                let origin = match self.category_axis {
                    Axis::Horizontal => {
                        let y = if bar.positive {
                            b.top() - gap - shaper.line_height
                        } else {
                            b.bottom() + gap
                        };
                        // Anchor each label to its own bar. Only the outer edges
                        // constrain it, even when neighboring labels overlap.
                        let x = b.center().x - line.width / 2.;
                        point(
                            x.min(plot.right() - line.width).max(plot.left()),
                            y.min(bottom - shaper.line_height).max(layout.value_top),
                        )
                    }
                    Axis::Vertical => {
                        if shaper.line_height > b.size.height {
                            continue;
                        }
                        let outside = if bar.positive {
                            b.right() + gap
                        } else {
                            b.left() - gap - line.width
                        };
                        let x = if outside >= plot.left() && outside + line.width <= plot.right() {
                            outside
                        } else if b.size.width >= line.width + gap * 2. {
                            inside = true;
                            if bar.positive {
                                b.right() - gap - line.width
                            } else {
                                b.left() + gap
                            }
                        } else {
                            continue;
                        };
                        point(x, b.center().y - shaper.line_height / 2.)
                    }
                };
                let ink =
                    if let Some(&override_color) = self.extras.as_ref().and_then(|e| e.label_colors.get(bar.index)) {
                        override_color
                    } else if inside && let Marks::Bars(bars) = &self.marks {
                        let fill = bars.series[bar.slot].key.at(bar.index).1;
                        cx.theme().foreground_on(fill.background)
                    } else {
                        color
                    };
                shaper.paint_colored(&line, origin, ink, window, cx);
            }
        });
    }

    #[inline]
    fn bar_end(&self, plot: Bounds<Pixels>, from: f64, to: f64, start: Pixels) -> Pixels {
        let end = self.value_position(plot, to);
        let min = self.look.min_length;
        if min <= px(0.) || (end - start).abs() >= min || !self.in_domain(to) || from == to || to == 0. {
            return end;
        }
        if ((to > from) != self.reversed()) == (self.category_axis == Axis::Vertical) {
            (start + min).min(plot.bottom_right().along(self.category_axis.invert()))
        } else {
            (start - min).max(plot.origin.along(self.category_axis.invert()))
        }
    }

    fn paint_bars(
        &self,
        plot: Bounds<Pixels>,
        bars: &Bars,
        columns: Option<PixelColumns>,
        painted: &mut Vec<PaintedBar>,
        window: &mut Window,
    ) {
        if self.categories.len == 0 || plot.size.width <= px(0.) || plot.size.height <= px(0.) {
            return;
        }
        // A single uniform series can share one fill across both extremes.
        let aggregate = !self.extras.as_ref().is_some_and(|e| e.exact_bars);
        let columns = columns.filter(|_| aggregate);
        let geometry = self.extras.as_ref().is_some_and(|e| e.bar_fill.is_some());
        if let Some(columns) = columns
            && !geometry
            && let [bar] = bars.series.as_slice()
            && let Spans::Plain { baseline, values } = &bar.spans
            && let SeriesKey::Uniform(_, fill) = &bar.key
            && bar.stroke.is_none()
            && bars.targets.is_none()
            && self.activation.is_none()
        {
            let zero = self.value_position(plot, *baseline);
            let marks = columns.ranges(values.len()).filter_map(|(start, rows)| {
                let (mut low, mut high) = (*baseline, *baseline);
                for &value in &values[rows] {
                    if value.is_finite() {
                        low = low.min(value);
                        high = high.max(value);
                    }
                }
                let a = if high > *baseline {
                    self.bar_end(plot, *baseline, high, zero)
                } else {
                    zero
                };
                let b = if low < *baseline {
                    self.bar_end(plot, *baseline, low, zero)
                } else {
                    zero
                };
                (a != b).then(|| self.band_bounds(start, start + columns.width(), a, b))
            });
            if fill.is_solid() {
                self.paint_columns(marks.map(|bounds| (bounds, fill.background)), window);
            } else if fill.joins_along(self.category_axis) {
                let ink = fill.base();
                self.paint_columns(marks.map(|bounds| (bounds, ink)), window);
            } else {
                ChartFill::paint_disjoint(marks.map(|bounds| (*fill, bounds, Corners::default())), window);
            }
            return;
        }
        let slots = if bars.stacked { 1 } else { bars.series.len().max(1) };
        let band = plot.size.along(self.category_axis) * self.spacing();
        let group = (band * self.look.bar_ratio).min(self.look.max_bar_width * slots as f32);
        // Resolve callbacks on the same positive and negative representatives
        // that receive clicks. Stacks and outlined marks need their full spans.
        let crowded = slots > 1 && group * window.scale_factor() < px(slots as f32);
        if aggregate
            && !bars.stacked
            && !bars.series.is_empty()
            && self.coords().is_none()
            && (crowded || (columns.is_some() && (geometry || self.activation.is_some())))
            && (!geometry || bars.series.iter().all(|s| s.stroke.is_none()))
        {
            self.paint_dense_groups(plot, &bars.series, painted, window);
        } else {
            self.paint_bar_series(plot, bars, (band, group, slots, 0), painted, window);
        }

        // Draw ticks last, above all segments. Keep the whole stroke inside the plot at either limit.
        if let Some(targets) = &bars.targets {
            let width = (group + px(4.)).min(band);
            let along = self.category_axis.invert();
            let thickness = px(2.).min(plot.size.along(along));
            window.paint_layer(|window| {
                for (index, &value) in targets.values.iter().enumerate() {
                    if !self.in_domain(value) {
                        continue;
                    }
                    let center = self.category_position(plot, index);
                    let start = (self.value_position(plot, value) - thickness / 2.)
                        .max(plot.origin.along(along))
                        .min(plot.bottom_right().along(along) - thickness);
                    let bounds = self.band_bounds(center - width / 2., center + width / 2., start, start + thickness);
                    window.paint_quad(fill(bounds, targets.color).corner_radii(thickness / 2.));
                }
            });
        }
    }

    // Join only adjacent rectangles with identical painted edges. Keep
    // the original categories for input and never bridge a missing column.
    fn paint_columns<C: PartialEq + Into<Background>>(
        &self,
        mut marks: impl Iterator<Item = (Bounds<Pixels>, C)>,
        window: &mut Window,
    ) {
        let Some((mut run, mut color)) = marks.next() else {
            return;
        };
        window.paint_layer(|window| {
            for (bounds, next_color) in marks {
                if color != next_color || !self.join_column(&mut run, bounds, window) {
                    window.paint_quad(fill(run, color));
                    run = bounds;
                    color = next_color;
                }
            }
            window.paint_quad(fill(run, color));
        });
    }

    #[inline]
    fn join_column(&self, run: &mut Bounds<Pixels>, bounds: Bounds<Pixels>, window: &Window) -> bool {
        let along = self.category_axis;
        let across = along.invert();
        let same = |a, b| a == b || window.pixel_snap(a) == window.pixel_snap(b);
        if same(run.origin.along(across), bounds.origin.along(across))
            && same(run.bottom_right().along(across), bounds.bottom_right().along(across))
            && same(run.bottom_right().along(along), bounds.origin.along(along))
        {
            run.size = run
                .size
                .apply_along(along, |_| bounds.bottom_right().along(along) - run.origin.along(along));
            true
        } else {
            false
        }
    }

    // Give up the space between groups before combining adjacent categories.
    // Adjacent bars share the same edge before GPUI snaps it to a device pixel.
    fn paint_dense_groups(
        &self,
        plot: Bounds<Pixels>,
        series: &[BarSeries],
        painted: &mut Vec<PaintedBar>,
        window: &mut Window,
    ) {
        let slots = self.slots();
        let pixels = PixelColumns::new(plot, self.category_axis, slots, window);
        let first = pixels.first;
        let width = window.pixel_snap(plot.bottom_right().along(self.category_axis)) - first;
        let rows = self.categories.len;
        let width = width * (rows as f32 / slots.len as f32);
        let available = f32::from(width * pixels.scale).round() as usize;
        let groups = (available / series.len()).clamp(1, rows);
        let step = width / (groups * series.len()) as f32;
        let edge = |i: usize| first + step * i as f32;
        // Round to the nearest row boundary so uneven groups stay centered.
        let split = |i: usize| (i * rows + groups / 2) / groups;
        let baseline = self.baseline();
        let zero = self.value_position(plot, baseline);

        for (slot, BarSeries { spans, .. }) in series.iter().enumerate() {
            // A callback or click handler must not change which observations
            // belong to a single-series pixel column, even at fractional zoom.
            let single = series.len() == 1;
            let columns = pixels
                .ranges(if single { rows } else { 0 })
                .map(|(start, range)| (start, start + pixels.width(), range))
                .chain((0..if single { 0 } else { groups }).map(|group| {
                    let column = group * series.len() + slot;
                    (edge(column), edge(column + 1), split(group)..split(group + 1))
                }));
            let marks = columns
                .flat_map(|(left, right, range)| {
                    let mut low = (baseline, None);
                    let mut high = (baseline, None);
                    // Keep the original fill of the farthest bar on each side.
                    for row in range {
                        let value = spans.at(row).1;
                        if !value.is_finite() {
                            continue;
                        }
                        if value < low.0 {
                            low = (value, Some(row));
                        } else if value > high.0 {
                            high = (value, Some(row));
                        }
                    }
                    [low, high].into_iter().filter_map(move |(value, row)| {
                        let index = row?;
                        let end = self.bar_end(plot, baseline, value, zero);
                        if zero == end {
                            return None;
                        }
                        let bounds = self.band_bounds(left, right, zero, end);
                        let fill = self.bar_fill(&series[slot], (index, index), (baseline, value), plot, bounds);
                        Some((index, fill, bounds))
                    })
                })
                .map(|(index, fill, bounds)| {
                    if self.activation.is_some() {
                        painted.push(PaintedBar {
                            index,
                            slot,
                            bounds,
                            label: None,
                            secondary: false,
                            positive: false,
                        });
                    }
                    (fill, bounds, Corners::default())
                });
            // Keep every hit region. Joining equal painted runs only changes
            // how many rectangles GPUI needs to store and replay.
            let mut marks = marks.peekable();
            ChartFill::paint_next(
                |w, colors| {
                    let (ink, mut bounds, corners) = marks.next()?;
                    let fill = if self.look.min_length <= px(0.) {
                        ink.on_column(self.category_axis.invert(), bounds, w, colors, |v| {
                            self.in_domain(v).then(|| self.value_position(plot, v))
                        })
                    } else {
                        ink
                    };
                    if fill.joins_along(self.category_axis) {
                        while marks
                            .next_if(|(next, b, _)| ink.same_column_fill(next) && self.join_column(&mut bounds, *b, w))
                            .is_some()
                        {}
                    }
                    Some((fill, bounds, corners))
                },
                window,
            );
        }
    }

    // Redistribute screen space independently on either side of zero. Data values,
    // domain clipping and the outer edge of a sufficiently tall stack stay intact.
    fn stack_positions(&self, plot: Bounds<Pixels>, series: &[BarSeries]) -> Vec<(Pixels, Pixels)> {
        let baseline = self.baseline();
        let origin = self.value_position(plot, baseline);
        let mut positions = vec![(origin, origin); self.categories.len * series.len()];
        let mut slots = Vec::with_capacity(series.len());
        let mut ends = Vec::with_capacity(series.len());
        for (positive, limit) in [(true, self.axis.max), (false, self.axis.min)] {
            let span = self.value_position(plot, limit) - origin;
            if span.abs() == px(0.) {
                continue;
            }
            for index in 0..self.categories.len {
                slots.clear();
                ends.clear();
                for (slot, bar) in series.iter().enumerate() {
                    let (from, to) = bar.spans.at(index);
                    if !to.is_finite()
                        || to == from
                        || (to > from) != positive
                        || to.max(from) <= self.axis.min
                        || to.min(from) >= self.axis.max
                    {
                        continue;
                    }
                    slots.push(slot);
                    ends.push(((self.value_position(plot, to) - origin) / span).clamp(0., 1.));
                }
                crate::chart::segments::space_segments(&mut ends, span.abs(), self.look.min_length, px(0.));
                let mut start = origin;
                for (&slot, &end) in slots.iter().zip(&ends) {
                    let end = origin + span * end;
                    positions[slot * self.categories.len + index] = (start, end);
                    start = end;
                }
            }
        }
        positions
    }

    fn bar_fill(
        &self,
        series: &BarSeries,
        (index, local): (usize, usize),
        (from, to): (f64, f64),
        plot: Bounds<Pixels>,
        bounds: Bounds<Pixels>,
    ) -> ChartFill {
        let positive = to > from;
        let mut fill = series.key.at(index).1;
        if let Some(extra) = &self.extras
            && let Some(resolve) = &extra.bar_fill
        {
            use crate::BarDirection::*;
            let direction = match (self.category_axis, extra.reverse) {
                (Axis::Horizontal, false) => Up,
                (Axis::Horizontal, true) => Down,
                (Axis::Vertical, false) => Right,
                (Axis::Vertical, true) => Left,
            };
            let (axis, span, secondary) = match &series.secondary {
                SecondaryBars::Geometry(s) => (extra.secondary.unwrap_or(self.axis), s[local], true),
                _ => (self.axis, (from, to), false),
            };
            fill = resolve(crate::BarGeometry {
                index: extra.order.get(index).copied().unwrap_or(index),
                plot_bounds: plot,
                origin: extra
                    .source
                    .as_ref()
                    .and_then(|s| if secondary { s.origins.secondary } else { s.origins.y }),
                domain: (axis.min, axis.max),
                data_range: extra.bar_ranges[usize::from(secondary)],
                span,
                logarithmic: self.log && !secondary,
                series: series.slot,
                bounds,
                direction,
                fill,
                positive,
            });
        }
        fill
    }

    fn paint_bar_series(
        &self,
        plot: Bounds<Pixels>,
        bars: &Bars,
        (band, group, slots, first_slot): (Pixels, Pixels, usize, usize),
        painted: &mut Vec<PaintedBar>,
        window: &mut Window,
    ) {
        let series = &bars.series;
        let stacked = bars.stacked;
        let gap = if let Some(gap) = self.extras.as_ref().and_then(|e| e.bar_gap) {
            gap.min(group / slots as f32)
        } else if slots > 1 && group / slots as f32 > self.look.bar_gap * 3. {
            // Leave at least two thirds of each slot for its bar.
            self.look.bar_gap
        } else {
            px(0.)
        };
        let width = if slots == 1 {
            group.max(px(1.))
        } else {
            (group - gap * (slots - 1) as f32) / slots as f32
        };
        // A lone bar is rounded all around. A stack is rounded only at its two ends.
        let adjusted = (stacked && self.look.min_length > px(0.)).then(|| self.stack_positions(plot, series));
        let outermost = stacked.then(|| {
            let mut ends = vec![[None; 2]; self.categories.len];
            for (slot, BarSeries { spans, .. }) in series.iter().enumerate() {
                for ((from, to), end) in spans.iter().zip(&mut ends) {
                    if from.is_finite() && to.is_finite() && from != to {
                        end[usize::from(to > from)] = Some(slot);
                    }
                }
            }
            ends
        });
        let baseline = self.baseline();
        for (slot, BarSeries { spans, .. }) in series.iter().enumerate() {
            // Only stacked segments need a separate start coordinate per row.
            let common_start = match spans {
                Spans::Plain { baseline, .. } => Some(self.value_position(plot, *baseline)),
                Spans::Indexed(s) => Some(self.value_position(plot, s.baseline)),
                Spans::Stacked(_) => None,
            };
            let offset = (first_slot + if stacked { 0 } else { slot }) as f32;
            // Derive both edges from the group origin. Adding the width to
            // the left edge can round differently from the next bar's start.
            let slot_start = (width + gap) * offset;
            let slot_end = (width + gap) * (offset + 1.) - gap;
            let categories = 0..spans.len().min(self.categories.len);
            let marks = categories.filter_map(|local| {
                let (from, to) = spans.at(local);
                if !(from.is_finite() && to.is_finite()) || from == to {
                    return None;
                }
                let index = spans.row(local);
                let origin = self.category_position(plot, index) - group / 2.;
                let (start, end) = if let Some(positions) = &adjusted {
                    positions[slot * self.categories.len + index]
                } else {
                    let start = common_start.unwrap_or_else(|| self.value_position(plot, from));
                    (
                        start,
                        if stacked {
                            self.value_position(plot, to)
                        } else {
                            self.bar_end(plot, from, to, start)
                        },
                    )
                };
                if start == end {
                    return None;
                }
                let bounds = self.band_bounds(origin + slot_start, origin + slot_end, start, end);
                let positive = to > from;
                let radius = (width / 2.).min((end - start).abs() / 2.);
                let outer = outermost
                    .as_ref()
                    .is_none_or(|ends| ends[index][usize::from(positive)] == Some(slot));
                if self.activation.is_some() || self.bar_label_color.is_some() {
                    let secondary_label = match &series[slot].secondary {
                        SecondaryBars::None => None,
                        SecondaryBars::Labels(labels) => Some(labels[local]),
                        SecondaryBars::Geometry(s) => Some(s[local].1),
                    };
                    painted.push(PaintedBar {
                        index,
                        slot,
                        bounds,
                        label: outer.then_some(secondary_label.unwrap_or(to)),
                        secondary: secondary_label.is_some(),
                        positive: positive != self.reversed(),
                    });
                }
                let far = if outer { radius } else { px(0.) };
                let near = if !stacked || from == baseline { radius } else { px(0.) };
                let (high, low) = if positive != self.reversed() {
                    (far, near)
                } else {
                    (near, far)
                };
                let (left, right, top, bottom) = match self.category_axis {
                    Axis::Horizontal => (radius, radius, high, low),
                    Axis::Vertical => (low, high, radius, radius),
                };
                let radii = self.look.bar_corners;
                let corners = Corners {
                    top_left: radii.top_left.min(top.min(left)),
                    top_right: radii.top_right.min(top.min(right)),
                    bottom_left: radii.bottom_left.min(bottom.min(left)),
                    bottom_right: radii.bottom_right.min(bottom.min(right)),
                };
                let fill = self.bar_fill(&series[slot], (index, local), (from, to), plot, bounds);
                Some((fill, bounds, corners))
            });
            // Paint each series separately. Below one pixel per category even
            // bars in the same series overlap, so keep patterns next to their bases.
            if let Some(stroke) = series[slot].stroke.filter(|s| s.width > px(0.)) {
                for (mark, bounds, corners) in marks {
                    mark.paint(bounds, corners, window);
                    let style = if stroke.dash.is_some() {
                        BorderStyle::Dashed
                    } else {
                        BorderStyle::Solid
                    };
                    let width = stroke.width.min(bounds.size.width / 2.).min(bounds.size.height / 2.);
                    window.paint_quad(quad(bounds, corners, transparent_black(), width, stroke.color, style));
                }
            } else if width <= band {
                ChartFill::paint_disjoint(marks, window);
            } else {
                for (mark, bounds, corners) in marks {
                    mark.paint(bounds, corners, window);
                }
            }
        }
    }

    fn candle_width(&self, plot: Bounds<Pixels>) -> Pixels {
        let band = plot.size.width * self.spacing();
        let ratio = self.extras.as_ref().and_then(|e| e.body_ratio).unwrap_or(0.6);
        let cap = self
            .extras
            .as_ref()
            .and_then(|e| e.candle_width)
            .unwrap_or(MAX_CANDLE_WIDTH);
        (band * ratio).min(cap).max(px(1.))
    }
    fn paint_candles(
        &self,
        plot: Bounds<Pixels>,
        candles: &[Candle],
        trend: TrendColors<Hsla>,
        columns: Option<PixelColumns>,
        window: &mut Window,
    ) {
        if self.categories.len == 0 || plot.size.width <= px(0.) || plot.size.height <= px(0.) {
            return;
        }
        let width = self.candle_width(plot);
        // A flat candle needs one visible pixel, even on the lower bound.
        let vertical = |a: f64, b: f64| {
            let (low, high) = (a.min(b), a.max(b));
            if high < self.axis.min || low > self.axis.max {
                return None;
            }
            let top = self.y(plot, high).min(plot.bottom() - px(1.));
            Some((top, self.y(plot, low).max(top + px(1.))))
        };
        let color = |candle: &Candle| {
            if candle.close > candle.open {
                trend.rising
            } else if candle.close < candle.open {
                trend.falling
            } else {
                self.look.muted_foreground
            }
        };
        let draw = |window: &mut Window, left, right, low, high, color| {
            if let Some((top, bottom)) = vertical(low, high) {
                let bounds = Bounds::from_corners(point(left, top), point(right, bottom));
                window.paint_quad(fill(bounds, color));
            }
        };
        if let Some(columns) = columns {
            let width = columns.width();
            // Aggregate each column once. The two layers stay separate so
            // translucent bodies still blend with their wicks.
            let capacity = (plot.size.width * columns.scale).ceil().as_f32() as usize;
            let mut bodies = Vec::with_capacity(capacity.min(candles.len()));
            let wicks = columns.ranges(candles.len()).filter_map(|(x, rows)| {
                let candle = Candle::aggregate(&candles[rows])?;
                let color = color(&candle);
                let mark = |a, b| {
                    let (top, bottom) = vertical(a, b)?;
                    let bounds = Bounds::from_corners(point(x, top), point(x + width, bottom));
                    Some((bounds, color))
                };
                if let Some(body) = mark(candle.open, candle.close) {
                    bodies.push(body);
                }
                mark(candle.low, candle.high)
            });
            self.paint_columns(wicks, window);
            self.paint_columns(bodies.into_iter(), window);
            return;
        }
        let wick = |window: &mut Window, index, candle: &Candle| {
            let x = self.x(plot, index).floor();
            draw(window, x, x + px(1.), candle.low, candle.high, color(candle));
        };
        let body = |window: &mut Window, index, candle: &Candle| {
            let x = self.x(plot, index);
            draw(
                window,
                x - width / 2.,
                x + width / 2.,
                candle.open,
                candle.close,
                color(candle),
            );
        };
        let marks = candles
            .iter()
            .take(self.categories.len)
            .enumerate()
            .filter(|(_, c)| c.is_complete());
        // Flooring the next wick can shift it left by almost one pixel. Only
        // move it behind the current body if the two cannot overlap.
        if plot.size.width * self.spacing() >= width / 2. + px(1.) {
            window.paint_layer(|window| {
                for (index, candle) in marks.clone() {
                    wick(window, index, candle);
                }
            });
            window.paint_layer(|window| {
                for (index, candle) in marks {
                    body(window, index, candle);
                }
            });
        } else {
            for (index, candle) in marks {
                wick(window, index, candle);
                body(window, index, candle);
            }
        }
    }
}

impl Line {
    fn axis(&self, chart: &Cartesian) -> treen_base::chart::ValueAxis {
        if self.secondary
            && let Some(axis) = chart.extras.as_ref().and_then(|e| e.secondary)
        {
            axis
        } else {
            chart.axis
        }
    }

    fn in_domain(&self, chart: &Cartesian, value: f64) -> bool {
        let axis = self.axis(chart);
        (axis.min..=axis.max).contains(&value)
    }

    fn baseline(&self, chart: &Cartesian, plot: Bounds<Pixels>, v: f64) -> Pixels {
        if self.secondary {
            let f = self.axis(chart).fraction(v);
            let f = if chart.reversed() { 1. - f } else { f };
            match chart.category_axis {
                Axis::Horizontal => plot.bottom() - plot.size.height * f,
                Axis::Vertical => plot.left() + plot.size.width * f,
            }
        } else {
            chart.value_position(plot, v)
        }
    }

    fn point(&self, chart: &Cartesian, plot: Bounds<Pixels>, index: usize) -> Point<Pixels> {
        let value = self.spans.at(index).1;
        let category = chart.category_position(plot, self.spans.row(index));
        self.position(chart, plot, category, value)
    }

    fn position(&self, chart: &Cartesian, plot: Bounds<Pixels>, category: Pixels, value: f64) -> Point<Pixels> {
        let position = if self.secondary {
            let f = self.axis(chart).fraction(value).clamp(-4096., 4097.);
            let f = if chart.reversed() { 1. - f } else { f };
            match chart.category_axis {
                Axis::Horizontal => plot.bottom() - plot.size.height * f,
                Axis::Vertical => plot.left() + plot.size.width * f,
            }
        } else {
            chart.value_position(plot, value)
        };
        match chart.category_axis {
            Axis::Horizontal => point(category, position),
            Axis::Vertical => point(position, category),
        }
    }
}

impl Lines {
    fn paint(&self, chart: &Cartesian, plot: Bounds<Pixels>, cache: &mut PathCache, window: &mut Window) {
        let active = chart.active;
        if let Some(index) = active
            && !chart.categories.banded
            && !matches!(chart.marks, Marks::Layers(_))
        {
            let origin = point(chart.x(plot, index).floor(), plot.top());
            window.paint_quad(fill(
                Bounds::new(origin, size(px(1.), plot.size.height)),
                chart.look.rule,
            ));
        }
        for line in &self.series {
            let spans = &line.spans;
            let len = spans.len().min(chart.categories.len);
            if len == 0 && line.edges.is_some() {
                self.paint_run(chart, plot, line, 0..0, cache, window);
            }
            // Flush a run at each gap and once more at the end of the series.
            let mut start = 0;
            for end in 0..=len {
                if end < len && spans.at(end).1.is_finite() {
                    continue;
                }
                if end > start {
                    self.paint_run(chart, plot, line, start..end, cache, window);
                }
                start = end + 1;
            }
        }
        // Paint the cursor's dots above every line.
        let Some(index) = active else { return };
        for line in &self.series {
            if chart.active_series.is_some_and(|s| s != line.slot) {
                continue;
            }
            let spans = &line.spans;
            if let Some(index) = spans.local(index)
                && line.in_domain(chart, spans.at(index).1)
            {
                let center = line.point(chart, plot, index);
                paint_dot(center, CURSOR_DOT_RADIUS, line.color, Some(chart.look.surface), window);
            }
        }
    }

    fn paint_run(
        &self,
        chart: &Cartesian,
        plot: Bounds<Pixels>,
        line: &Line,
        run: std::ops::Range<usize>,
        cache: &mut PathCache,
        window: &mut Window,
    ) {
        let Line { ref spans, color, .. } = *line;
        let top = |i| line.point(chart, plot, i);
        let trace = |path: &mut PathBuilder, points: &[Point<Pixels>], curve: Curve, reversed: bool| {
            if chart.category_axis == Axis::Horizontal || curve == Curve::Linear {
                trace(path, points, curve, reversed);
            } else if curve == Curve::Step {
                trace(path, points, curve, !reversed);
            } else {
                let transpose = |p: Point<Pixels>| point(p.y, p.x);
                let swapped: Vec<_> = points.iter().copied().map(transpose).collect();
                for (pair, &end) in monotone_controls(&swapped).into_iter().zip(&points[1..]) {
                    path.cubic_bezier_to(end, transpose(pair[0]), transpose(pair[1]));
                }
            }
        };
        let area = self.area && !line.overlay;
        let scatter = self.scatter && !line.overlay;
        let stroke = line
            .stroke
            .unwrap_or_else(|| crate::chart::ChartStroke::new(color, chart.look.stroke));
        let (before, after) = line
            .edges
            .as_deref()
            .map_or((&[][..], &[][..]), |edges| edges.ends(&run, spans.len()));
        let has_edges = !before.is_empty() || !after.is_empty();
        let count = before.len() + run.len() + after.len();
        if count >= 2 && !scatter {
            let (mut before, mut after) = (before, after);
            let (left, right);
            if has_edges && (self.curve == Curve::Linear || self.curve == Curve::Smooth && count == 2) {
                let log = chart.log && !line.secondary;
                let endpoint = |i| {
                    let (base, value) = spans.at(i);
                    super::edges::Edge {
                        fraction: chart.center(spans.row(i)).into(),
                        base,
                        value,
                    }
                };
                left = before
                    .last()
                    .map(|&e| e.trim(if run.is_empty() { after[0] } else { endpoint(run.start) }, log));
                right = after.first().map(|&e| {
                    e.trim(
                        if run.is_empty() {
                            before[0]
                        } else {
                            endpoint(run.end - 1)
                        },
                        log,
                    )
                });
                before = left.as_slice();
                after = right.as_slice();
            }
            let clip = (has_edges || chart.fixed_domain || line.secondary).then_some(ContentMask { bounds: plot });
            window.with_content_mask(clip, |window| {
                // Hash the inputs to Cartesian::x and Cartesian::y. A cache hit can skip
                // projecting the entire series into screen coordinates.
                let geometry = (
                    plot,
                    chart.slots().len,
                    chart.categories.banded,
                    line.axis(chart).min.to_bits(),
                    line.axis(chart).max.to_bits(),
                    (
                        chart.log,
                        chart.reversed(),
                        chart.coords().map(|c| c.hash),
                        spans.row_hash(),
                        chart.category_axis == Axis::Vertical,
                        line.secondary,
                    ),
                    run.start,
                    run.len(),
                    self.curve,
                );
                let geometry = (geometry, before.len(), after.len());
                let values = || {
                    run.clone().map(|i| spans.at(i).1.to_bits()).chain(
                        before
                            .iter()
                            .chain(after)
                            .flat_map(|p| [p.fraction.to_bits(), p.value.to_bits(), p.base.to_bits()]),
                    )
                };
                let edge = |e: &super::edges::Edge| {
                    let pos = plot.origin.along(chart.category_axis)
                        + plot.size.along(chart.category_axis) * e.fraction.clamp(-4096., 4097.) as f32;
                    line.position(chart, plot, pos, e.value)
                };
                let points = std::cell::LazyCell::new(|| {
                    let mut v = Vec::with_capacity(count);
                    v.extend(before.iter().map(edge));
                    v.extend(run.clone().map(top));
                    v.extend(after.iter().map(edge));
                    v
                });
                if area {
                    // Only a stack has a different lower edge at each point.
                    let (baseline, stack) = match spans {
                        Spans::Plain { baseline, .. } => (Some(line.baseline(chart, plot, *baseline)), &[][..]),
                        Spans::Indexed(s) => (Some(line.baseline(chart, plot, s.baseline)), &[][..]),
                        Spans::Stacked(rows) => (None, &rows[run.clone()]),
                    };
                    let bases = stack.iter().map(|(base, _)| base.to_bits());
                    cache.paint(
                        (geometry, baseline),
                        values().chain(bases),
                        if line.fill.is_solid() {
                            ChartFill::solid(line.fill.background.opacity(chart.look.area_opacity))
                        } else {
                            line.fill
                        },
                        window,
                        || {
                            let mut area = PathBuilder::fill();
                            area.move_to(points[0]);
                            trace(&mut area, &points, self.curve, false);
                            if let Some(y) = baseline {
                                // Close this run, leaving gaps between runs unfilled.
                                let project = |p: Point<Pixels>| p.apply_along(chart.category_axis.invert(), |_| y);
                                area.line_to(project(points[points.len() - 1]));
                                area.line_to(project(points[0]));
                            } else {
                                let floor: Vec<_> = points
                                    .iter()
                                    .rev()
                                    .zip(
                                        before
                                            .iter()
                                            .map(|e| e.base)
                                            .chain(stack.iter().map(|s| s.0))
                                            .chain(after.iter().map(|e| e.base))
                                            .rev(),
                                    )
                                    .map(|(p, base)| line.position(chart, plot, p.along(chart.category_axis), base))
                                    .collect();
                                area.line_to(floor[0]);
                                trace(&mut area, &floor, self.curve, true);
                            }
                            area.close();
                            area.build().ok()
                        },
                    );
                }
                if stroke.width == px(0.) {
                    return;
                }
                let scale = window.scale_factor();
                cache.paint(
                    (geometry, scale.to_bits(), stroke.width, stroke.dash),
                    values(),
                    color,
                    window,
                    || {
                        let mut line = stroke.path();
                        line.move_to(points[0]);
                        if !area
                            && chart.category_axis == Axis::Horizontal
                            && self.curve == Curve::Smooth
                            && unresolved_turns(&points, scale)
                        {
                            // Round joins keep narrow peaks from being bevelled or spiking.
                            if let PathStyle::Stroke(style) = &mut line.style {
                                style.line_join = LineJoin::Round;
                            }
                            let last = points.len() - 1;
                            stroke_extrema(&points[1..last], scale, stroke.width, |p| line.line_to(p));
                            line.line_to(points[last]);
                        } else {
                            trace(&mut line, &points, self.curve, false);
                        }
                        line.build().ok()
                    },
                );
            });
        }
        // Dots on the boundary keep their full radius. Offscreen data has no marker.
        if scatter || self.dots && !line.overlay || count == 1 {
            for i in run {
                if line.in_domain(chart, spans.at(i).1) {
                    if scatter && (line.stroke.is_some() || !line.fill.is_solid()) {
                        let bounds = Bounds::centered_at(top(i), size(DOT_RADIUS * 2., DOT_RADIUS * 2.));
                        line.fill.paint(bounds, Corners::all(DOT_RADIUS), window);
                        if let Some(outline) = line.stroke.filter(|s| s.width > px(0.)) {
                            window.paint_quad(quad(
                                bounds,
                                DOT_RADIUS,
                                transparent_black(),
                                outline.width.min(DOT_RADIUS),
                                outline.color,
                                BorderStyle::Solid,
                            ));
                        }
                    } else {
                        paint_dot(top(i), DOT_RADIUS, color, None, window);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CategoryAxis, label_left, label_origin, monotone_controls, straight_run, stroke_extrema, subpixel_spacing,
        unresolved_turns,
    };
    use gpui::{Bounds, point, px, size};

    #[test]
    fn subpixel_spacing_uses_bands_or_gaps_between_points() {
        let bands = CategoryAxis { len: 41, banded: true };
        let points = CategoryAxis { banded: false, ..bands };
        assert!(!subpixel_spacing(bands, px(20.5), 2.));
        assert!(subpixel_spacing(bands, px(20.), 2.));
        assert!(!subpixel_spacing(points, px(20.), 2.));
        assert!(subpixel_spacing(points, px(20.), 1.5));
        assert!(!subpixel_spacing(points, px(0.), 2.));
    }

    #[test]
    fn dense_columns_match_row_centers_with_reserved_slots_and_fractional_origins() {
        for scale in [1., 1.25, 1.5, 2., 3.] {
            for (len, slots) in [(2048, 2048), (231, 313), (41, 82)] {
                let axis = CategoryAxis {
                    len: slots,
                    banded: true,
                };
                let columns = super::PixelColumns {
                    origin: px(21.375),
                    length: px(12.625),
                    scale,
                    first: px((21.375_f32 * scale).round() / scale),
                    last: px(((34. * scale).round() - 1.) / scale),
                    spacing: axis.spacing(),
                };
                let mut covered = 0;
                let mut previous = None;
                for (left, rows) in columns.ranges(len) {
                    assert_eq!(rows.start, covered);
                    assert_ne!(previous, Some(left));
                    previous = Some(left);
                    covered = rows.end;
                    for i in rows {
                        let center = columns.origin + columns.length * axis.center(i);
                        assert_eq!(columns.start(center), left);
                    }
                }
                assert_eq!(covered, len);
            }
        }
    }

    #[test]
    fn dense_strokes_keep_extrema_in_order_and_respect_device_scale() {
        let samples = [4., 8., 1., 4., 2., 5., 7., 6., 3., 3., 3., 3.];
        for (scale, indices) in [(1., &[1, 2, 4, 6, 8][..]), (1.5, &[1, 2, 6, 8]), (2., &[1, 2, 8])] {
            let points: Vec<_> = samples
                .iter()
                .enumerate()
                .map(|(i, &y)| point(px((i as f32 + 0.5) / (4. * scale)), px(y)))
                .collect();
            let mut kept = Vec::new();
            stroke_extrema(&points, scale, px(2.), |p| kept.push(p));
            assert_eq!(kept, indices.iter().map(|&i| points[i]).collect::<Vec<_>>());
            assert!(unresolved_turns(&points, scale));
            assert!(!unresolved_turns(&points, scale * 2.));
            let monotone: Vec<_> = points.iter().map(|p| point(p.x, p.x)).collect();
            assert!(!unresolved_turns(&monotone, scale));
        }
    }

    #[test]
    fn dense_strokes_keep_isolated_peaks_on_both_sides_of_a_bucket_boundary() {
        let points = [
            point(px(5.25), px(20.)),
            point(px(5.95), px(100.)),
            point(px(6.05), px(-50.)),
            point(px(6.25), px(20.)),
            point(px(6.5), px(20.)),
        ];
        let mut kept = Vec::new();
        stroke_extrema(&points, 2., px(2.), |p| kept.push(p));
        assert_eq!(kept, points[..4]);
    }

    #[test]
    fn labels_fit_after_edge_clamping_and_wide_candidates_can_be_skipped() {
        let bounds = Bounds::new(point(px(10.), px(0.)), size(px(100.), px(40.)));
        let left = |x, width, next| label_left(px(x), px(width), bounds, px(next));
        assert_eq!(left(12., 24., 10.), Some(px(10.)));
        // The first label ends at 34. Leave an 8 px gap before the next one.
        assert_eq!(left(55., 30., 42.), None);
        assert_eq!(left(70., 18., 42.), Some(px(61.)));
        assert_eq!(left(108., 24., 87.), None);
        assert_eq!(left(108., 22., 87.), Some(px(88.)));
        assert_eq!(left(60., 101., 10.), None);
    }

    #[test]
    fn aligning_a_label_preserves_the_plot_edge_and_the_gap_on_both_sides() {
        assert_eq!(label_origin(px(30.8), px(20.), 2.), px(30.5));
        assert_eq!(label_origin(px(30.8), px(30.75), 2.), px(30.75));
        for scale in [1., 1.25, 1.5, 2., 3.] {
            for left in [px(-4.1), px(0.), px(17.7), px(200.4)] {
                let limit = left - px(0.25);
                let at = label_origin(left, limit, scale);
                assert!(at >= limit && at <= left);
            }
        }
    }

    #[test]
    fn straight_runs_follow_the_curve_in_either_direction() {
        let mut points = [0., 1., 2., 3., 4.].map(|x| point(px(x), px(3. * x + 7.)));
        for _ in 0..2 {
            let mut controls = monotone_controls(&points);
            assert_eq!(straight_run(&points, &controls), 4);
            // Even collinear endpoints can form a curve.
            controls[2][1].y += px(0.01);
            assert_eq!(straight_run(&points, &controls), 2);
            points.reverse();
        }
    }

    #[test]
    fn straight_runs_preserve_plateaus_and_small_turning_points() {
        let samples = [1., 1., 1., 1.0001, 1.0002, 1.0001];
        let points: Vec<_> = samples
            .iter()
            .enumerate()
            .map(|(i, &y)| point(px(i as f32), px(y)))
            .collect();
        let controls = monotone_controls(&points);
        assert_eq!(straight_run(&points, &controls), 2);
        assert_eq!(straight_run(&points[2..], &controls[2..]), 2);
        let vertical = [point(px(3.), px(0.)), point(px(3.), px(1.)), point(px(3.), px(2.))];
        assert_eq!(straight_run(&vertical, &monotone_controls(&vertical)), 0);
    }
}
