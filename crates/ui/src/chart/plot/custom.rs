//! Data-space extensions using the chart's axes and interaction.
use super::{Cartesian, Spans, spatial::Marker};
use crate::chart::{ChartFill, data::Origin, parts::PathCache};
use gpui::*;
use std::{hash::Hash, rc::Rc};
use treen_base::chart::ChartScale as _;

/// A continuous mapping between data coordinates and logical window pixels.
/// Pixel endpoints may be reversed, for example on an upward value axis.
#[derive(Clone, Copy, Debug)]
pub struct Scale {
    domain: (f64, f64),
    range: (Pixels, Pixels),
    log: bool,
}
impl treen_base::chart::ChartScale<f64> for Scale {
    type Output = Pixels;
    fn project(&self, value: &f64) -> Option<Pixels> {
        if !value.is_finite() || (self.log && *value <= 0.) {
            return None;
        }
        let p = self.map(*value);
        f32::from(p).is_finite().then_some(p)
    }
}
impl Scale {
    /// Construct a linear scale. A single-value domain maps to the center.
    pub fn linear(domain: (f64, f64), range: (Pixels, Pixels)) -> Self {
        Self {
            domain,
            range,
            log: false,
        }
    }
    /// Construct a logarithmic scale for finite positive values.
    pub fn logarithmic(domain: (f64, f64), range: (Pixels, Pixels)) -> Option<Self> {
        (domain.0 > 0. && domain.1 > 0. && domain.0.is_finite() && domain.1.is_finite()).then_some(Self {
            domain,
            range,
            log: true,
        })
    }
    /// Data endpoints before projection.
    pub fn domain(self) -> (f64, f64) {
        self.domain
    }
    /// Pixel endpoints in domain order.
    pub fn range(self) -> (Pixels, Pixels) {
        self.range
    }
    /// Project a value. Nonpositive inputs on logarithmic scales are undefined.
    pub fn map(self, value: f64) -> Pixels {
        let (a, b) = self.domain;
        let f = if a == b {
            0.5
        } else if self.log {
            (value.ln() - a.ln()) / (b.ln() - a.ln())
        } else if (b - a).is_finite() {
            (value - a) / (b - a)
        } else {
            (value / 2. - a / 2.) / (b / 2. - a / 2.)
        };
        self.range.0 + (self.range.1 - self.range.0) * f as f32
    }
    /// Convert a window pixel to a data coordinate without snapping.
    pub fn invert(self, pixel: Pixels) -> f64 {
        let (a, b) = self.domain;
        if self.range.0 == self.range.1 || a == b {
            return a;
        }
        let f = f64::from((pixel - self.range.0) / (self.range.1 - self.range.0));
        if self.log {
            ((1. - f) * a.ln() + f * b.ln()).exp()
        } else {
            (1. - f) * a + f * b
        }
    }
}

/// A custom mark sharing the chart's clipping, legend, keyboard cursor and tooltip.
pub trait Shape: 'static {
    /// Lay out GPUI children with [`Plot::child_at`] before painting.
    fn prepaint(&self, _plot: &mut Plot<'_>, _window: &mut Window, _cx: &mut App) {}
    /// Paint the active mark above the regular geometry and children.
    fn hover(&self, _plot: &mut Plot<'_>, _window: &mut Window, _cx: &mut App) {}
    /// Draw the visible observations and register pointer anchors with [`Plot::hit`].
    fn paint(&self, plot: &mut Plot<'_>, window: &mut Window, cx: &mut App);
}

/// A single custom layer during paint. Indices are local to [`Self::samples`].
pub struct Plot<'a> {
    /// Data rectangle in window coordinates.
    pub bounds: Bounds<Pixels>,
    /// Screen direction of the data's first coordinate.
    pub category_axis: Axis,
    /// Category scale, including the padding reserved for bars.
    pub x: Scale,
    /// Value scale for this layer's axis.
    pub y: Scale,
    /// Active observation, or None for a sparse gap.
    pub active: Option<usize>,
    /// Current entrance progress after applying motion preferences.
    pub progress: f32,
    /// The same identity used by the legend and activation callback.
    pub series_id: &'a ElementId,
    /// Optional series outline, including any dash pattern.
    pub stroke: Option<crate::ChartStroke>,
    /// Resolved series fill including automatic palette assignment.
    pub fill: ChartFill,
    layer: &'a Custom,
    markers: Option<&'a mut Vec<Marker>>,
    cache: Option<&'a mut PathCache>,
    regions: Option<&'a mut Vec<Region>>,
    children: Option<&'a mut Vec<AnyElement>>,
}
impl Plot<'_> {
    /// Visible samples in drawing order, including explicit gaps.
    pub fn samples(&self) -> &[(f64, f64)] {
        &self.layer.samples
    }
    /// Position in the original sorted source, before clipping or sampling.
    pub fn source_index(&self, i: usize) -> Option<usize> {
        (i < self.samples().len()).then(|| self.layer.origin.at(i))
    }
    /// Read the source key of this projected observation, if provided.
    pub fn point_id<'a>(&self, i: usize, cx: &'a App) -> Option<&'a ElementId> {
        self.layer.data.point_id(self.source_index(i)?, cx)
    }
    /// Project one finite observation using the current scales.
    pub fn point(&self, i: usize) -> Option<Point<Pixels>> {
        let &(x, y) = self.samples().get(i)?;
        let (a, b) = (self.x.project(&x)?, self.y.project(&y)?);
        Some(match self.category_axis {
            Axis::Horizontal => point(a, b),
            Axis::Vertical => point(b, a),
        })
    }
    /// Register a pointer anchor. Keyboard navigation always uses the data coordinates.
    pub fn hit(&mut self, i: usize, at: Point<Pixels>) {
        if i < self.samples().len()
            && self.bounds.contains(&at)
            && let Some(points) = &mut self.markers
        {
            points.push((at, self.layer.spans.row(i), self.layer.slot));
        }
    }
    /// Prepaint an element at a window position. Call only from [`Shape::prepaint`].
    /// Its actual bounds can also be used as a hit region.
    pub fn child_at(
        &mut self,
        position: Point<Pixels>,
        child: impl IntoElement,
        window: &mut Window,
        cx: &mut App,
    ) -> Bounds<Pixels> {
        let children = self.children.as_deref_mut().expect("child_at requires prepaint");
        let mut element = child.into_any_element();
        let size = element.layout_as_root(AvailableSpace::min_size(), window, cx);
        element.prepaint_at(position, window, cx);
        children.push(element);
        Bounds::new(position, size)
    }
    /// Register a rectangular mark during prepaint or paint.
    pub fn hit_rect(&mut self, i: usize, bounds: Bounds<Pixels>) {
        self.region(i, bounds, None)
    }
    /// Test a path or other shape in window coordinates inside its bounding box.
    pub fn hit_test(&mut self, i: usize, bounds: Bounds<Pixels>, contains: impl Fn(Point<Pixels>) -> bool + 'static) {
        if self.regions.is_some() {
            self.region(i, bounds, Some(Box::new(contains)))
        }
    }
    /// Register a polygon using the even-odd fill rule.
    pub fn hit_polygon(&mut self, i: usize, points: impl Into<Vec<Point<Pixels>>>) {
        if self.regions.is_none() {
            return;
        }
        let points = points.into();
        if points.len() < 3 {
            return;
        }
        let (mut min, mut max) = (points[0], points[0]);
        for p in &points {
            min = point(min.x.min(p.x), min.y.min(p.y));
            max = point(max.x.max(p.x), max.y.max(p.y));
        }
        self.hit_test(i, Bounds::from_corners(min, max), move |p| {
            let mut inside = false;
            let mut a = points[points.len() - 1];
            for &b in &points {
                if (b.y > p.y) != (a.y > p.y) && p.x < a.x + (b.x - a.x) * ((p.y - a.y) / (b.y - a.y)) {
                    inside = !inside;
                }
                a = b;
            }
            inside
        })
    }
    fn region(&mut self, i: usize, bounds: Bounds<Pixels>, contains: Option<Predicate>) {
        if i < self.samples().len()
            && let Some(regions) = self.regions.as_deref_mut()
        {
            regions.push(Region {
                bounds,
                contains,
                row: self.layer.spans.row(i),
                slot: self.layer.slot,
            });
        }
    }
    /// Cache an outline in draw order. Include all data and style inputs affecting
    /// its geometry in the key. Bounds and scale changes invalidate it automatically.
    pub fn paint_path(
        &mut self,
        key: impl Hash,
        fill: impl Into<ChartFill>,
        window: &mut Window,
        build: impl FnOnce() -> Option<Path>,
    ) {
        let scale = |s: Scale| (s.domain.0.to_bits(), s.domain.1.to_bits(), s.range, s.log);
        self.cache
            .as_deref_mut()
            .expect("paint_path requires paint or hover")
            .paint(
                (
                    "custom",
                    self.layer.slot,
                    self.bounds,
                    scale(self.x),
                    scale(self.y),
                    key,
                ),
                std::iter::empty::<u8>(),
                fill,
                window,
                build,
            );
    }
}
type Predicate = Box<dyn Fn(Point<Pixels>) -> bool>;
pub(super) struct Region {
    bounds: Bounds<Pixels>,
    contains: Option<Predicate>,
    row: usize,
    slot: usize,
}
impl Region {
    pub(super) fn hit(&self, p: Point<Pixels>) -> Option<(usize, Option<usize>)> {
        (self.bounds.contains(&p) && self.contains.as_ref().is_none_or(|test| test(p)))
            .then_some((self.row, Some(self.slot)))
    }
}
#[derive(Default)]
pub(super) struct Children {
    elements: Vec<AnyElement>,
    pub(super) points: Vec<Marker>,
    pub(super) regions: Vec<Region>,
}
pub(super) struct Custom {
    pub(super) shape: Rc<dyn Shape>,
    pub(super) data: crate::ChartData,
    pub(super) series_id: ElementId,
    pub(super) stroke: Option<crate::ChartStroke>,
    pub(super) samples: Vec<(f64, f64)>,
    pub(super) origin: Origin,
    pub(super) spans: Spans,
    pub(super) slot: usize,
    pub(super) secondary: bool,
    pub(super) fill: ChartFill,
}
impl Custom {
    fn context<'a>(
        &'a self,
        chart: &Cartesian,
        bounds: Bounds<Pixels>,
        children: &'a mut Children,
    ) -> Option<Plot<'a>> {
        let coords = chart.coords()?;
        let axis = chart
            .extras
            .as_ref()
            .and_then(|e| e.secondary)
            .filter(|_| self.secondary)
            .unwrap_or(chart.axis);
        let along = chart.category_axis;
        let pad = bounds.size.along(along) * coords.pad;
        let x = Scale::linear(
            coords.domain,
            (
                bounds.origin.along(along) + pad,
                bounds.bottom_right().along(along) - pad,
            ),
        );
        let mut range = match along {
            Axis::Horizontal => (bounds.bottom(), bounds.top()),
            Axis::Vertical => (bounds.left(), bounds.right()),
        };
        if chart.reversed() {
            range = (range.1, range.0);
        }
        let y = Scale {
            domain: (axis.min, axis.max),
            range,
            log: chart.log && !self.secondary,
        };
        Some(Plot {
            category_axis: along,
            progress: chart.progress,
            bounds,
            x,
            y,
            active: chart
                .active
                .filter(|_| chart.active_series.is_none_or(|s| s == self.slot))
                .and_then(|i| self.spans.local(i)),
            fill: self.fill,
            layer: self,
            series_id: &self.series_id,
            stroke: self.stroke,
            markers: chart.interactive.then_some(&mut children.points),
            regions: chart.interactive.then_some(&mut children.regions),
            children: Some(&mut children.elements),
            cache: None,
        })
    }
    pub(super) fn prepaint(
        &self,
        chart: &Cartesian,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> Children {
        let mut children = Children::default();
        if let Some(mut plot) = self.context(chart, bounds, &mut children) {
            self.shape.prepaint(&mut plot, window, cx);
        }
        children
    }
    pub(super) fn paint(
        &self,
        chart: &Cartesian,
        bounds: Bounds<Pixels>,
        cache: &mut PathCache,
        children: &mut Children,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(mut plot) = self.context(chart, bounds, children) else {
            return;
        };
        plot.cache = Some(cache);
        let elements = plot.children.take().unwrap();
        self.shape.paint(&mut plot, window, cx);
        for child in elements {
            child.paint(window, cx);
        }
        if plot.active.is_some() {
            self.shape.hover(&mut plot, window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Scale;
    use gpui::px;

    #[test]
    fn scales_invert_reversed_pixel_ranges() {
        for scale in [
            Scale::linear((1., 100.), (px(300.), px(0.))),
            Scale::logarithmic((1., 100.), (px(300.), px(0.))).unwrap(),
        ] {
            for value in [1., 10., 100.] {
                assert!((scale.invert(scale.map(value)) - value).abs() < 1e-5);
            }
        }
        assert!(Scale::logarithmic((0., 1.), (px(0.), px(1.))).is_none());
    }
}
