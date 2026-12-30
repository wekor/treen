//! Paint a circle divided by share, optionally with a hole.

use gpui::*;
use treen_base::chart::{from_circle, on_circle};

use super::ChartFill;
use super::parts::{PathCache, Shaper, TooltipAnchor, place_tooltip};
use super::slices::SlicePlot;
use crate::ActiveTheme as _;

/// How far the active slice moves out of the circle.
pub(super) const LIFT: Pixels = px(4.);

#[derive(Clone, Default)]
pub(super) struct PieStyle {
    pub(super) pad: f32,
    pub(super) radii: Vec<(f32, f32)>,
    pub(super) radius: Option<Pixels>,
    pub(super) label_color: Option<Hsla>,
    pub(super) labels: Vec<SharedString>,
    pub(super) line_colors: Vec<Hsla>,
    pub(super) gap: Option<Pixels>,
}

impl PieStyle {
    pub(super) fn limits(&self, i: usize, radius: Pixels, hole: f32) -> (Pixels, Pixels) {
        let r = radius.min(self.radius.unwrap_or(radius));
        let (a, b) = self.radii.get(i).copied().unwrap_or((hole, 1.));
        (r * a, r * b)
    }

    pub(super) fn angles(&self, start: f32, end: f32) -> (f32, f32) {
        let gap = self.pad.min((end - start) * 0.9) / 2.;
        (start + gap, end - gap)
    }
}

pub(super) fn outer(bounds: Bounds<Pixels>) -> Pixels {
    (bounds.size.width.min(bounds.size.height) / 2. - LIFT).max(px(0.))
}

pub(super) fn turn_at(bounds: Bounds<Pixels>, hole: f32, at: Point<Pixels>) -> Option<f32> {
    let outer = outer(bounds);
    let (turn, distance) = from_circle(bounds.center(), at);
    (distance >= outer * hole && distance <= outer + LIFT).then_some(turn)
}

/// Spare horizontal space can hold labels that do not fit the sector.
/// On each side the midpoints arrive in vertical order, so only the
/// previously painted label can collide with the next one.
#[derive(Clone, Default)]
pub(super) struct OutsideLabels {
    previous: [Option<Pixels>; 2],
    pub(super) gap: Option<Pixels>,
    pub(super) color: Option<Hsla>,
    pub(super) radius: Option<Pixels>,
}

impl OutsideLabels {
    pub(super) fn paint(
        &mut self,
        bounds: Bounds<Pixels>,
        turn: f32,
        line: &LineLayout,
        shaper: &Shaper,
        window: &mut Window,
        cx: &mut App,
    ) {
        let radius = self.radius.unwrap_or_else(|| outer(bounds));
        if radius <= px(0.) || shaper.line_height > bounds.size.height || line.width <= px(0.) {
            return;
        }
        let left = turn >= 0.5;
        let side = usize::from(left);
        let center = bounds.center();
        let gap = self.gap.unwrap_or(cx.theme().space().s4);
        let edge = on_circle(center, radius + px(1.), turn);
        let y = (edge.y - shaper.line_height / 2.).clamp(bounds.top(), bounds.bottom() - shaper.line_height);
        if self.previous[side].is_some_and(|last| (last - y).abs() < shaper.line_height + gap) {
            return;
        }
        let offset = radius + LIFT + gap * 2.;
        let (x, end) = if left {
            (center.x - offset - line.width, center.x - offset + gap)
        } else {
            (center.x + offset, center.x + offset - gap)
        };
        if x < bounds.left() || x + line.width > bounds.right() {
            return;
        }
        let mut leader = PathBuilder::stroke(px(1.));
        leader.move_to(edge);
        let line_y = y + shaper.line_height / 2.;
        let elbow = if left { end + gap } else { end - gap };
        leader.line_to(point(elbow, line_y));
        leader.line_to(point(end, line_y));
        if let Ok(path) = leader.build() {
            window.paint_path(path, self.color.unwrap_or(cx.theme().muted_foreground));
        }
        shaper.paint(line, point(x, y), window, cx);
        self.previous[side] = Some(y);
    }
}

impl SlicePlot {
    pub(super) fn place_pie_tooltip(&mut self, bounds: Bounds<Pixels>, hole: f32, window: &mut Window, cx: &mut App) {
        if let (Some(tooltip), Some(index)) = (self.tooltip.take(), self.active) {
            let (start, end) = self.turns(index);
            let (inner, outer) = self.radii(index, outer(bounds), hole);
            let radius = (inner + outer) / 2.;
            let anchor = on_circle(bounds.center(), radius, (start + end) / 2.);
            place_tooltip(
                tooltip,
                TooltipAnchor::Beside(anchor).position(self.tooltip_position, bounds),
                cx.theme().space().s8,
                bounds,
                window,
                cx,
            );
        }
    }

    pub(super) fn paint_pie(
        &self,
        paths: crate::chart::parts::PathScope<'_>,
        bounds: Bounds<Pixels>,
        hole: f32,
        window: &mut Window,
    ) {
        let center = bounds.center();
        let outer = outer(bounds);

        let paint = |window: &mut Window| {
            paths.with(window, |cache, window| {
                if matches!(paths, crate::chart::parts::PathScope::Mounted(_)) && self.progress == 1. {
                    // Hover only changes the lifted wedge and the previous one.
                    cache.retain_outlines();
                }
                cache.reserve(self.ends.len());
                for index in 0..self.ends.len() {
                    let (start, end) = self.turns(index);
                    if start >= self.progress {
                        break;
                    }
                    let (inner, outer) = self.radii(index, outer, hole);
                    if start >= end || outer <= inner {
                        continue;
                    }
                    let fill = self.fills.at(index);
                    let lift = if self.active == Some(index) { LIFT } else { px(0.) };
                    paint_sector(
                        center,
                        inner,
                        outer + lift,
                        (start, end.min(self.progress)),
                        fill,
                        cache,
                        window,
                    );
                }
            });
        };
        // Solid sectors have disjoint interiors. A stripe overlaps its base
        // and must keep its own draw order.
        if self.fills.all_solid() {
            window.paint_layer(paint);
        } else {
            paint(window);
        }
    }
}

/// Use the same 45° quadratic segments as GPUI's SVG arcs. We already know
/// the center and sweep, so the control point is on the start tangent.
fn arc(path: &mut PathBuilder, center: Point<Pixels>, radius: Pixels, from: f32, to: f32, steps: usize) {
    let step = (to - from) / steps as f32;
    let tangent = (step * std::f32::consts::PI).tan();
    // Use the exact shared endpoint, including where the last slice meets the first.
    let at = |turn| on_circle(center, radius, if turn == 1. { 0. } else { turn });
    let mut start = at(from);
    for i in 1..=steps {
        let turn = if i == steps { to } else { from + step * i as f32 };
        let end = at(turn);
        let delta = start - center;
        path.curve_to(end, start + point(-delta.y, delta.x) * tangent);
        start = end;
    }
}

pub(super) fn sector(center: Point<Pixels>, inner: Pixels, outer: Pixels, (start, end): (f32, f32)) -> Option<Path> {
    let sweep = end - start;
    let steps = (sweep * 8.).ceil() as usize;
    // Lyon stores two points per quadratic. A partial sector also needs a
    // move, a line and a close. Full circles use a move and close per contour.
    let arcs = if inner > px(0.) { 2 } else { 1 };
    let curves = steps * arcs;
    let other = if sweep == 1. { 2 * arcs } else { 3 };
    let builder = lyon_path::path::BuilderImpl::with_capacity(2 * curves + other, curves + other);
    let mut path = PathBuilder::from(builder.with_svg());
    path.move_to(on_circle(center, outer, start));
    arc(&mut path, center, outer, start, end, steps);
    if sweep == 1. {
        // A full ring has two closed contours and no radial edge.
        if inner > px(0.) {
            path.close();
            path.move_to(on_circle(center, inner, start));
            arc(&mut path, center, inner, end, start, steps);
        }
    } else if inner > px(0.) {
        path.line_to(on_circle(center, inner, end.rem_euclid(1.)));
        arc(&mut path, center, inner, end, start, steps);
    } else {
        path.line_to(center);
    }
    path.close();
    path.build().ok()
}

fn paint_sector(
    center: Point<Pixels>,
    inner: Pixels,
    outer: Pixels,
    (start, end): (f32, f32),
    fill: ChartFill,
    cache: &mut PathCache,
    window: &mut Window,
) {
    if end <= start || outer <= px(0.) {
        return;
    }
    let numbers = [center.x, center.y, inner, outer, px(start), px(end)];
    cache.paint(0, numbers, fill, window, || sector(center, inner, outer, (start, end)));
}

#[cfg(test)]
mod tests {
    use super::sector;
    use gpui::{Bounds, ContentMask, PaintedPath, black, point, px, size};

    #[test]
    fn full_pies_and_rings_close_without_a_radial_edge() {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(200.), px(200.)));
        for hole in [0., 0.6] {
            let path = sector(bounds.center(), px(96. * hole), px(96.), (0., 1.)).unwrap();
            let painted = PaintedPath::new(path, 1., ContentMask { bounds }, black().into());
            let mut curves = Vec::new();
            painted.append_to(&mut Vec::new(), &mut curves, &mut Vec::new());
            let mut inner = false;
            let mut outer = false;
            for curve in curves {
                // A radial join would put its midpoint between the two circles.
                let mid = curve.p0 + curve.b * 0.5 + curve.a * 0.25;
                let radius = (mid.x - 100.).hypot(mid.y - 100.);
                // At radius 96 a 45° quadratic deviates by at most 0.302 px.
                if (radius - 96.).abs() < 0.31 {
                    outer = true;
                } else {
                    assert!(hole > 0. && (radius - 96. * hole).abs() < 0.31, "{radius}");
                    inner = true;
                }
            }
            assert!(outer);
            assert_eq!(inner, hole > 0.);
        }
    }
}
