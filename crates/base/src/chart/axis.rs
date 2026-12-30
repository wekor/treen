use gpui::{Pixels, Point, point};

const MAX_INTERVALS: usize = 1_000;

/// A numeric axis whose ends fall on evenly spaced ticks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ValueAxis {
    /// The value at the start of the axis.
    pub min: f64,
    /// The value at the end of the axis.
    pub max: f64,
    /// The distance between ticks.
    pub step: f64,
}

impl ValueAxis {
    /// Enclose `low..=high` between round ticks, aiming for about `ticks` intervals.
    /// Non-finite or reversed bounds fall back to `0..=1`.
    pub fn fit(low: f64, high: f64, ticks: usize) -> Self {
        let (mut low, mut high) = if low.is_finite() && high.is_finite() && low <= high {
            (low, high)
        } else {
            (0., 1.)
        };
        if low == high {
            // A flat series still needs a visible range, measured from zero.
            (low, high) = if low > 0. {
                (0., high)
            } else if low < 0. {
                (low, 0.)
            } else {
                (0., 1.)
            };
        }
        let rough = (high - low) / ticks.clamp(1, MAX_INTERVALS) as f64;
        let magnitude = 10f64.powf(rough.log10().floor());
        let unit = rough / magnitude;
        // Round to the nearest of 1, 2, 5 and 10 on a logarithmic scale.
        let step = magnitude
            * if unit >= 7.07 {
                10.
            } else if unit >= 3.16 {
                5.
            } else if unit >= 1.41 {
                2.
            } else {
                1.
            };
        if !step.is_finite() || step <= 0. {
            return Self::exact(low, high, ticks);
        }
        let min = (low / step).floor() * step;
        let max = (high / step).ceil() * step;
        // Rounding the outermost finite values can overflow or collapse the range.
        if !min.is_finite() || !max.is_finite() || min >= max {
            return Self::exact(low, high, ticks);
        }
        if ((max - min) / step).round() > MAX_INTERVALS as f64 {
            return Self::exact(min, max, MAX_INTERVALS);
        }
        Self { min, max, step }
    }

    /// Keep the given ends and divide them into `ticks` equal intervals.
    pub fn exact(min: f64, max: f64, ticks: usize) -> Self {
        let (min, max) = if min.is_finite() && max.is_finite() && min < max {
            (min, max)
        } else {
            (0., 1.)
        };
        let ticks = ticks.clamp(1, MAX_INTERVALS);
        let span = max - min;
        let step = if span.is_finite() {
            (span / ticks as f64).max(f64::from_bits(1))
        } else {
            // Two finite endpoints can be more than f64::MAX apart.
            let count = ticks.max(2) as f64;
            max / count - min / count
        };
        Self { min, max, step }
    }

    /// The position of `value` from the start of the axis, not clamped to `0..=1`.
    pub fn fraction(self, value: f64) -> f32 {
        let span = self.max - self.min;
        let offset = value - self.min;
        let fraction = if span.is_finite() && offset.is_finite() {
            offset / span
        } else {
            (value * 0.5 - self.min * 0.5) / (self.max * 0.5 - self.min * 0.5)
        };
        fraction.clamp(f32::MIN as f64, f32::MAX as f64) as f32
    }

    /// Tick values from `min` to `max` inclusive.
    pub fn ticks(self) -> impl Iterator<Item = f64> {
        let span = self.max - self.min;
        let intervals = if span.is_finite() {
            span / self.step
        } else {
            self.max / self.step - self.min / self.step
        };
        let count = intervals.round().clamp(1., MAX_INTERVALS as f64) as usize;
        // Public fields also allow manually constructed axes. If capped, distribute
        // the ticks over the whole domain instead of skipping straight to the end.
        let step = if intervals.round() > MAX_INTERVALS as f64 {
            Self::exact(self.min, self.max, count).step
        } else {
            self.step
        };
        let mut previous = f64::NEG_INFINITY;
        (0..=count).filter_map(move |i| {
            if i == count {
                return Some(self.max);
            }
            let mut value = step.mul_add(i as f64, self.min);
            // Cancel the rounding residue of a tick at zero on a decimal axis.
            if self.min < 0. && self.max > 0. && value.abs() <= step * (i as f64 * f64::EPSILON) {
                value = 0.;
            }
            // At large offsets a whole step can be smaller than one representable increment.
            if value <= previous || value >= self.max {
                return None;
            }
            previous = value;
            Some(value)
        })
    }

    /// The value bars and areas grow from: zero, or the nearest end when zero is off the axis.
    pub fn baseline(self) -> f64 {
        0f64.clamp(self.min, self.max)
    }
}

/// Evenly spaced categories along the plot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CategoryAxis {
    /// The number of categories.
    pub len: usize,
    /// Bands center each category in an equal slot. Points put the first and last at the edges.
    pub banded: bool,
}

impl CategoryAxis {
    /// The distance between neighboring categories as a fraction of the plot.
    pub fn spacing(self) -> f32 {
        match (self.banded, self.len) {
            (_, 0) => 0.,
            (true, len) => 1. / len as f32,
            (false, 1) => 1.,
            (false, len) => 1. / (len - 1) as f32,
        }
    }

    /// The center of a category as a fraction of the plot.
    pub fn center(self, index: usize) -> f32 {
        if self.banded {
            (index as f32 + 0.5) * self.spacing()
        } else if self.len <= 1 {
            0.5
        } else {
            index as f32 * self.spacing()
        }
    }

    /// Show every how-manieth label so that neighbors `room` wide do not touch on a plot
    /// `width` wide. `1` shows them all. Without room to measure, every label is shown.
    pub fn label_stride(self, room: f32, width: f32) -> usize {
        let spacing = width * self.spacing();
        if spacing > 0. && room.is_finite() {
            ((room / spacing).ceil() as usize).max(1)
        } else {
            1
        }
    }

    /// The category nearest to a fraction of the plot. Positions outside the plot clamp to the ends.
    pub fn index_at(self, fraction: f32) -> Option<usize> {
        let last = self.len.checked_sub(1)?;
        if !fraction.is_finite() {
            return None;
        }
        let position = if self.banded {
            (fraction * self.len as f32).floor()
        } else {
            (fraction * last as f32).round()
        };
        Some((position.max(0.) as usize).min(last))
    }
}

/// The smallest and largest finite value, or `None` when there is none.
pub fn extent(values: impl IntoIterator<Item = f64>) -> Option<(f64, f64)> {
    values
        .into_iter()
        .filter(|value| value.is_finite())
        .fold(None, |range, value| match range {
            None => Some((value, value)),
            Some((low, high)) => Some((low.min(value), high.max(value))),
        })
}

/// Accumulate series into `(from, to)` spans per category. Positive values stack upward from
/// zero and negative values downward. A non-finite value takes no room.
pub fn stack(series: &[&[f64]]) -> Vec<Vec<(f64, f64)>> {
    let len = series.iter().map(|values| values.len()).max().unwrap_or(0);
    let (mut above, mut below) = (vec![0f64; len], vec![0f64; len]);
    series
        .iter()
        .map(|values| {
            (0..len)
                .map(|i| {
                    let value = values.get(i).copied().filter(|v| v.is_finite()).unwrap_or(0.);
                    let total = if value < 0. { &mut below[i] } else { &mut above[i] };
                    let from = *total;
                    *total += value;
                    (from, *total)
                })
                .collect()
        })
        .collect()
}

/// Control points for a smooth curve through `points`, one pair per segment.
///
/// The curve is a monotone cubic: between two points it never rises above the higher one
/// or dips below the lower one, so a line through positive values stays positive.
/// Points must be ordered by `x`.
pub fn monotone_controls(points: &[Point<Pixels>]) -> Vec<[Point<Pixels>; 2]> {
    let count = points.len();
    if count < 2 {
        return Vec::new();
    }
    let run = |i: usize| f32::from(points[i + 1].x - points[i].x);
    let slope = |i: usize| {
        let dx = run(i);
        if dx == 0. {
            0.
        } else {
            f32::from(points[i + 1].y - points[i].y) / dx
        }
    };
    let tangent = |i: usize| {
        if i == 0 || i == count - 1 {
            return slope(i.min(count - 2));
        }
        let (before, after) = (slope(i - 1), slope(i));
        // A local extremum keeps a flat tangent. Elsewhere use the weighted harmonic mean.
        if before * after > 0. {
            let (a, b) = (run(i - 1), run(i));
            3. * (a + b) / ((2. * b + a) / before + (b + 2. * a) / after)
        } else {
            0.
        }
    };
    let tangents: Vec<f32> = (0..count).map(tangent).collect();
    (0..count - 1)
        .map(|i| {
            let third = points[i + 1].x - points[i].x;
            let third = third / 3.;
            [
                point(points[i].x + third, points[i].y + third * tangents[i]),
                point(points[i + 1].x - third, points[i + 1].y - third * tangents[i + 1]),
            ]
        })
        .collect()
}
