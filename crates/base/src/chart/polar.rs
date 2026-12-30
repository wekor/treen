use std::f32::consts::TAU;

use gpui::{Pixels, Point, point};

/// Geometry and the unrounded fraction used to describe one slice.
pub struct PieSlice {
    /// Fractional start and end, clockwise from twelve o'clock for a pie.
    pub turns: (f32, f32),
    /// Fraction of the entire scale, including any unused capacity.
    pub share: f64,
}

/// Divide a turn without overflowing the sum of large weights. Nonpositive and
/// non-finite values keep their input position with an empty slice and zero share.
pub fn pie_layout(values: &[f64]) -> impl Iterator<Item = PieSlice> + '_ {
    segment_layout(values, 0., None).0
}

/// Partition a track and place an optional target tick on the same scale.
/// The larger of capacity, target and the positive total fills the track.
/// Divide by the largest input first so even overflowing totals stay usable.
pub fn segment_layout(
    values: &[f64],
    capacity: f64,
    target: Option<f64>,
) -> (impl Iterator<Item = PieSlice> + '_, Option<f32>) {
    let target = target.filter(|v| v.is_finite() && *v >= 0.);
    let capacity = if capacity.is_finite() { capacity } else { 0. };
    let reserved = capacity.max(target.unwrap_or(0.));
    let largest = values
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .fold(reserved, f64::max);
    let unit = if largest > 0. { largest } else { 1. };
    let weight = move |&v: &f64| if v.is_finite() && v > 0. { v / unit } else { 0. };
    let total = values.iter().map(weight).sum::<f64>().max(1.);
    let tick = target.map(|v| (v / unit / total) as f32);
    let mut passed = 0.;
    let slices = values.iter().map(move |value| {
        let start = passed;
        let amount = weight(value);
        passed += amount;
        PieSlice {
            turns: ((start / total) as f32, (passed / total) as f32),
            share: amount / total,
        }
    });
    (slices, tick)
}

/// Find the half-open segment containing a fractional position using painted
/// end points. Empty segments and the unfilled part of a track have no hit.
pub fn slice_at(ends: &[f32], position: f32) -> Option<usize> {
    let index = ends.partition_point(|&end| end <= position);
    (position >= 0. && index < ends.len()).then_some(index)
}

/// The point at `turn` on a circle, clockwise from twelve o'clock.
pub fn on_circle(center: Point<Pixels>, radius: Pixels, turn: f32) -> Point<Pixels> {
    let (sin, cos) = (turn * TAU).sin_cos();
    point(center.x + radius * sin, center.y - radius * cos)
}

/// The inverse of [`on_circle`]: the turn in `0..1` and the distance of `at` from `center`.
pub fn from_circle(center: Point<Pixels>, at: Point<Pixels>) -> (f32, Pixels) {
    let (dx, dy) = (f32::from(at.x - center.x), f32::from(at.y - center.y));
    let distance = dx.hypot(dy);
    let turn = if distance == 0. { 0. } else { dx.atan2(-dy) / TAU };
    (turn.rem_euclid(1.), gpui::px(distance))
}
