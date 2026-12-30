//! Neighbours are geometry, never rows in the navigable data set.
use super::{AxisOptions, Curve, Kind, SeriesSet};
use smallvec::SmallVec;
use std::ops::Range;

#[derive(Clone, Copy)]
pub(super) struct Edge {
    pub(super) fraction: f64,
    pub(super) value: f64,
    pub(super) base: f64,
}

impl Edge {
    // Bound tessellation without changing the slope. Interpolate in the
    // projected value space, including the underside of a stacked area.
    pub(super) fn trim(self, other: Edge, log: bool) -> Edge {
        let fraction = self.fraction.clamp(-1., 2.);
        if fraction == self.fraction {
            return self;
        }
        let weight = (fraction - other.fraction) / (self.fraction - other.fraction);
        let mix = |a: f64, b: f64| a * weight + b * (1. - weight);
        Edge {
            fraction,
            value: if log {
                mix(self.value.ln(), other.value.ln()).exp()
            } else {
                mix(self.value, other.value)
            },
            base: mix(self.base, other.base),
        }
    }
}

type End = SmallVec<[Edge; 2]>;
pub(super) struct Edges {
    left: End,
    right: End,
}

impl Edges {
    pub(super) fn new(
        (lo, hi): (f64, f64),
        points: [Option<(f64, f64)>; 4],
        inside: bool,
        log: bool,
        curve: Curve,
    ) -> Option<Box<Self>> {
        let make = |point: Option<(f64, f64)>| {
            let (x, value) = point?;
            if !value.is_finite() || (log && value <= 0.) {
                return None;
            }
            let fraction = if (hi - lo).is_finite() {
                (x - lo) / (hi - lo)
            } else {
                (x / 2. - lo / 2.) / (hi / 2. - lo / 2.)
            };
            Some(Edge {
                fraction: fraction.clamp(-1e300, 1e300),
                value,
                base: 0.,
            })
        };
        let [a, b, c, d] = points.map(make);
        if (b.is_none() && c.is_none()) || (!inside && (b.is_none() || c.is_none())) {
            return None;
        }
        let mut ends = Self {
            left: End::new(),
            right: End::new(),
        };
        if let Some(b) = b {
            if curve == Curve::Smooth
                && let Some(a) = a
            {
                ends.left.push(a);
            }
            ends.left.push(b);
        }
        if let Some(c) = c {
            ends.right.push(c);
            if curve == Curve::Smooth
                && let Some(d) = d
            {
                ends.right.push(d);
            }
        }
        Some(Box::new(ends))
    }

    pub(super) fn values(edges: &Option<Box<Self>>) -> impl Iterator<Item = f64> + '_ {
        edges
            .iter()
            .flat_map(|e| e.left.last().into_iter().chain(e.right.first()))
            .map(|p| p.value)
    }

    pub(super) fn ends(&self, run: &Range<usize>, len: usize) -> (&[Edge], &[Edge]) {
        (
            if run.start == 0 { &self.left } else { &[] },
            if run.end == len { &self.right } else { &[] },
        )
    }

    pub(super) fn stack<'a>(edges: impl Iterator<Item = &'a mut Self>) {
        let mut totals = SmallVec::<[(f64, [f64; 2]); 4]>::new();
        for ends in edges {
            for edge in ends.left.iter_mut().chain(&mut ends.right) {
                let pos = totals.iter().position(|v| v.0 == edge.fraction).unwrap_or_else(|| {
                    totals.push((edge.fraction, [0.; 2]));
                    totals.len() - 1
                });
                let value = &mut totals[pos].1[usize::from(edge.value < 0.)];
                edge.base = *value;
                *value += edge.value;
                edge.value = *value;
            }
        }
    }
}

impl SeriesSet {
    pub(super) fn collect_edges(&mut self, plot: &AxisOptions) {
        let Some(extra) = plot.extras.as_ref() else { return };
        let Some(domain @ (lo, hi)) = extra.x_domain.filter(|(a, b)| a < b) else {
            return;
        };
        let Some(xs) = extra.x.as_ref() else { return };
        if !matches!(self.kind, Kind::Line | Kind::Area) && self.overlays.is_empty() {
            return;
        }
        let mut indices = [None; 4];
        let mut inside = false;
        for (i, &x) in xs.iter().enumerate().filter(|(_, v)| v.is_finite()) {
            if x < lo {
                if indices[1].is_none_or(|j: usize| xs[j] <= x) {
                    indices[0] = indices[1];
                    indices[1] = Some(i);
                } else if indices[0].is_none_or(|j| xs[j] <= x) {
                    indices[0] = Some(i);
                }
            } else if x > hi {
                if indices[2].is_none_or(|j| xs[j] > x) {
                    indices[3] = indices[2];
                    indices[2] = Some(i);
                } else if indices[3].is_none_or(|j| xs[j] > x) {
                    indices[3] = Some(i);
                }
            } else {
                inside = true;
            }
        }
        let read = |values: &[f64], secondary: bool| {
            Edges::new(
                domain,
                indices.map(|index| index.map(|i| (xs[i], values[i]))),
                inside,
                plot.log() && !secondary,
                self.curve,
            )
        };
        if matches!(self.kind, Kind::Line | Kind::Area) {
            for s in &mut self.series {
                s.edges = read(&s.values, false);
            }
        }
        for s in &mut self.overlays {
            if s.periods.is_none() {
                s.edges = read(&s.values, s.secondary);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Edge;
    #[test]
    fn asymmetric_zoom_keeps_the_projected_intercept() {
        let a = Edge {
            fraction: -9e8,
            value: 0.,
            base: 2.,
        };
        let b = Edge {
            fraction: 1e8,
            value: 100.,
            base: 12.,
        };
        let first = a.trim(b, false);
        let last = b.trim(a, false);
        assert!((first.value - 89.9999999).abs() < 1e-9);
        assert!((last.value - 90.0000002).abs() < 1e-9);
        assert!((first.base - 10.99999999).abs() < 1e-9);
        let left = Edge { value: 1., ..a };
        let right = Edge { value: 10., ..b };
        assert!((left.trim(right, true).value.log10() - 0.899999999).abs() < 1e-9);
    }
}
