//! Numeric stops and clamping shared by single-value and range sliders.

use std::ops::RangeInclusive;

/// A finite scale with stops measured from the lower bound, including both endpoints.
#[derive(Clone, Copy, Debug)]
pub struct SliderScale {
    pub(super) min: f64,
    pub(super) max: f64,
    pub(super) step: f64,
    pub(super) value: f64,
}

impl SliderScale {
    /// Invalid ranges collapse to their finite start or zero. Invalid steps default to one.
    pub fn new(range: RangeInclusive<f64>, step: f64, value: f64) -> Self {
        let (min, max) = range.into_inner();
        let max = if (max - min).is_finite() { max.max(min) } else { min };
        let (min, max) = if min.is_finite() { (min, max) } else { (0., 0.) };
        let step = if step.is_finite() && step > 0. { step } else { 1. };
        // Beyond this many ticks adjacent indices are indistinguishable in f64.
        let step = step.max((max - min) * f64::EPSILON);
        let mut scale = Self {
            min,
            max,
            step,
            value: min,
        };
        scale.value = scale.snap(value);
        scale
    }

    /// Whether the range contains at least two possible values.
    pub fn adjustable(self) -> bool {
        self.min < self.max
    }

    /// Current value after clamping and rounding.
    pub fn value(self) -> f64 {
        self.value
    }

    /// Position from the minimum end of the track, between zero and one.
    pub fn fraction(self) -> f32 {
        if self.adjustable() {
            ((self.value - self.min) / (self.max - self.min)) as f32
        } else {
            0.
        }
    }

    // Compare in value units. Subtracting nearby bounds such as 1.1 and
    // 1.0 can make a single step look like a full step plus a tiny remainder.
    fn last_index(self) -> f64 {
        let span = self.max - self.min;
        let whole = (span / self.step).floor();
        let tolerance = f64::EPSILON * span.max(self.min.abs()).max(self.max.abs());
        if whole > 0. && span - whole * self.step <= tolerance {
            whole
        } else {
            whole + 1.
        }
    }

    fn tick(self, index: f64) -> f64 {
        if index <= 0. {
            self.min
        } else if index >= self.last_index() {
            self.max
        } else {
            self.min + index * self.step
        }
    }

    pub(super) fn snap(self, value: f64) -> f64 {
        if value.is_nan() || value <= self.min {
            return self.min;
        }
        if value >= self.max {
            return self.max;
        }
        // Compare the last partial interval against the actual endpoint.
        let index = ((value - self.min) / self.step).floor();
        let lower = self.tick(index);
        let upper = self.tick(index + 1.);
        if value - lower < upper - value { lower } else { upper }
    }

    pub(super) fn advance(self, steps: i32) -> f64 {
        let index = if self.value == self.max {
            self.last_index()
        } else {
            ((self.value - self.min) / self.step).round()
        };
        self.tick(index + f64::from(steps))
    }
}
