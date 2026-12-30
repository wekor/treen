//! Screen-space drawing helpers for plots and GPUI canvases.
use super::{ChartCurve, ChartScale, ChartStroke, parts::Shaper};
use crate::ActiveTheme as _;
use gpui::*;

/// Ticks projected once and reused by a grid and its labels.
pub struct ChartAxis {
    direction: Axis,
    ticks: Vec<(Pixels, SharedString)>,
}
impl ChartAxis {
    /// Use any pixel scale. Invalid ticks are omitted, including log-domain gaps.
    pub fn new<T>(
        direction: Axis,
        scale: &impl ChartScale<T, Output = Pixels>,
        values: impl IntoIterator<Item = T>,
        label: impl Fn(&T) -> SharedString,
    ) -> Self {
        let mut ticks: Vec<_> = values
            .into_iter()
            .filter_map(|v| {
                let p = scale.project(&v)?;
                f32::from(p).is_finite().then(|| (p, label(&v)))
            })
            .collect();
        ticks.sort_by_key(|t| t.0);
        Self { direction, ticks }
    }
    /// Projected tick origins and labels in screen order.
    pub fn ticks(&self) -> &[(Pixels, SharedString)] {
        &self.ticks
    }
    /// Draw perpendicular grid lines within the plot bounds, including dashed strokes.
    pub fn paint_grid(&self, bounds: Bounds<Pixels>, stroke: ChartStroke, window: &mut Window) {
        let mut path = stroke.path();
        let axis = self.direction;
        for &(p, _) in &self.ticks {
            if (bounds.origin.along(axis)..=bounds.bottom_right().along(axis)).contains(&p) {
                path.move_to(bounds.origin.apply_along(axis, |_| p));
                path.line_to(bounds.bottom_right().apply_along(axis, |_| p));
            }
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, stroke.color());
        }
    }
    /// Paint non-overlapping labels inside a horizontal or vertical gutter.
    pub fn paint_labels(&self, gutter: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let shaper = Shaper::new(window);
        let axis = self.direction;
        let gap = cx.theme().space().s8;
        let mut next = gutter.origin.along(axis);
        for (center, text) in &self.ticks {
            if *center < next || *center > gutter.bottom_right().along(axis) {
                continue;
            }
            let Some(line) = shaper.fit(text, gutter.size.width, window, cx) else {
                continue;
            };
            let size = size(line.width, shaper.line_height);
            if size.height > gutter.size.height {
                continue;
            }
            let len = size.along(axis);
            let start = (*center - len / 2.)
                .min(gutter.bottom_right().along(axis) - len)
                .max(gutter.origin.along(axis));
            if start < next {
                continue;
            }
            let pos = match axis {
                Axis::Vertical => point(gutter.right() - line.width, start),
                Axis::Horizontal => point(start, gutter.center().y - shaper.line_height / 2.),
            };
            shaper.paint(&line, pos, window, cx);
            next = start + len + gap;
        }
    }
}

/// Path constructors shared by built-in plots and extensions. Supply one
/// contiguous run at a time so missing observations remain gaps.
pub struct ChartPath;
impl ChartPath {
    /// Connect points with the given interpolation and stroke.
    pub fn line(points: &[Point<Pixels>], curve: ChartCurve, stroke: ChartStroke) -> Option<Path> {
        let mut path = stroke.path();
        path.move_to(*points.first()?);
        super::plot::trace(&mut path, points, curve, false);
        path.build().ok()
    }
    /// Close a line at a horizontal baseline.
    pub fn area(points: &[Point<Pixels>], curve: ChartCurve, baseline: Pixels) -> Option<Path> {
        let mut path = PathBuilder::fill();
        path.move_to(*points.first()?);
        super::plot::trace(&mut path, points, curve, false);
        path.line_to(point(points.last()?.x, baseline));
        path.line_to(point(points[0].x, baseline));
        path.close();
        path.build().ok()
    }
    /// Pie or annular sector in clockwise turns from twelve o'clock.
    pub fn sector(center: Point<Pixels>, inner: Pixels, outer: Pixels, turns: (f32, f32)) -> Option<Path> {
        if !(inner >= px(0.)
            && inner < outer
            && f32::from(outer).is_finite()
            && turns.0 >= 0.
            && turns.1 <= 1.
            && turns.0 < turns.1)
        {
            return None;
        }
        super::pie::sector(center, inner, outer, turns)
    }
}
