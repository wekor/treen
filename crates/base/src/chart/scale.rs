//! Reusable mappings. Domain values stay in their source representation
//! until a normalized fraction is available.
use gpui::{Pixels, px};
use std::{collections::HashMap, hash::Hash};

/// A mapping from domain values to coordinates, colors or any other range.
/// Unknown keys and invalid numeric inputs have no output.
pub trait ChartScale<T: ?Sized> {
    /// Value produced by the scale.
    type Output;
    /// Project an input, returning None for missing values.
    fn project(&self, value: &T) -> Option<Self::Output>;
}

/// A continuous domain whose relative distances can be calculated before
/// narrowing to screen coordinates.
pub trait ScaleValue: Copy {
    /// Fraction of the distance from start to end. A constant domain maps to its midpoint.
    fn fraction(self, start: Self, end: Self) -> Option<f64>;
}
impl ScaleValue for f64 {
    fn fraction(self, a: f64, b: f64) -> Option<f64> {
        if !self.is_finite() || !a.is_finite() || !b.is_finite() {
            return None;
        }
        let t = if a == b {
            0.5
        } else if (b - a).is_finite() {
            (self - a) / (b - a)
        } else {
            (self / 2. - a / 2.) / (b / 2. - a / 2.)
        };
        t.is_finite().then_some(t)
    }
}
impl ScaleValue for f32 {
    fn fraction(self, a: Self, b: Self) -> Option<f64> {
        f64::from(self).fraction(a.into(), b.into())
    }
}

macro_rules! integral {
    ($($ty:ty),*) => {
        $(
            impl ScaleValue for $ty {
                fn fraction(self, a: Self, b: Self) -> Option<f64> {
                    if a == b {
                        return Some(0.5);
                    }
                    // Subtract before narrowing so adjacent large integers remain distinct.
                    let t = self.abs_diff(a) as f64 / b.abs_diff(a) as f64;
                    Some(if (self < a) == (b < a) { t } else { -t })
                }
            }
        )*
    };
}
integral!(u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize);

#[cfg(feature = "decimal")]
pub use rust_decimal::Decimal;
#[cfg(feature = "decimal")]
impl ScaleValue for Decimal {
    fn fraction(self, a: Self, b: Self) -> Option<f64> {
        use rust_decimal::prelude::ToPrimitive as _;
        if a == b {
            return Some(0.5);
        }
        self.checked_sub(a)?.checked_div(b.checked_sub(a)?)?.to_f64()
    }
}

/// Linear projection, with reversible pixel endpoints and exact domain subtraction.
#[derive(Clone, Copy, Debug)]
pub struct LinearScale<T> {
    domain: (T, T),
    range: (Pixels, Pixels),
}
impl<T: ScaleValue> LinearScale<T> {
    /// Define two domain and two pixel endpoints.
    pub fn new(domain: (T, T), range: (Pixels, Pixels)) -> Self {
        Self { domain, range }
    }
    /// Normalize in the input domain before passing a value to a chart builder.
    pub fn normalize(&self, value: T) -> Option<f64> {
        value.fraction(self.domain.0, self.domain.1)
    }
}
impl<T: ScaleValue> ChartScale<T> for LinearScale<T> {
    type Output = Pixels;
    fn project(&self, value: &T) -> Option<Pixels> {
        let p = self.range.0 + (self.range.1 - self.range.0) * self.normalize(*value)? as f32;
        f32::from(p).is_finite().then_some(p)
    }
}

fn indices<K: Eq + Hash>(keys: impl IntoIterator<Item = K>) -> HashMap<K, usize> {
    let mut ids = HashMap::new();
    for key in keys {
        let i = ids.len();
        ids.entry(key).or_insert(i);
    }
    ids
}

/// Equal-width bands in insertion order. Repeated keys share the first band.
pub struct BandScale<K> {
    ids: HashMap<K, usize>,
    first: Pixels,
    step: Pixels,
    width: Pixels,
}
impl<K: Eq + Hash> BandScale<K> {
    /// Place the centers half a band from either edge.
    pub fn new(keys: impl IntoIterator<Item = K>, range: (Pixels, Pixels)) -> Self {
        let ids = indices(keys);
        let step = (range.1 - range.0) / ids.len().max(1) as f32;
        Self {
            ids,
            first: range.0 + step / 2.,
            step,
            width: step.abs(),
        }
    }
    /// Leave this fraction of a band empty, centered on its boundaries.
    pub fn padding(mut self, gap: f32) -> Self {
        if gap.is_finite() {
            self.width = self.step.abs() * (1. - gap.clamp(0., 1.));
        }
        self
    }
    /// Usable band width after padding.
    pub fn bandwidth(&self) -> Pixels {
        self.width
    }
    /// Index nearest a pixel, clamped to the available domain.
    pub fn nearest_index(&self, pixel: Pixels) -> Option<usize> {
        let last = self.ids.len().checked_sub(1)?;
        Some(if self.step == px(0.) {
            0
        } else {
            (((pixel - self.first) / self.step).round() as usize).min(last)
        })
    }
}
impl<K: Eq + Hash> ChartScale<K> for BandScale<K> {
    type Output = Pixels;
    fn project(&self, value: &K) -> Option<Pixels> {
        Some(self.first + self.step * *self.ids.get(value)? as f32)
    }
}

/// Evenly spaced categorical positions including the two endpoints.
pub struct PointScale<K>(BandScale<K>);
impl<K: Eq + Hash> PointScale<K> {
    /// A single key is centered in the range.
    pub fn new(keys: impl IntoIterator<Item = K>, range: (Pixels, Pixels)) -> Self {
        let mut scale = BandScale::new(keys, range);
        if scale.ids.len() > 1 {
            scale.first = range.0;
            scale.step = (range.1 - range.0) / (scale.ids.len() - 1) as f32;
        }
        Self(scale)
    }
    /// Index of the closest domain point.
    pub fn nearest_index(&self, pixel: Pixels) -> Option<usize> {
        self.0.nearest_index(pixel)
    }
}
impl<K: Eq + Hash> ChartScale<K> for PointScale<K> {
    type Output = Pixels;
    fn project(&self, value: &K) -> Option<Pixels> {
        self.0.project(value)
    }
}

/// Discrete mapping such as series ID to color. Values cycle over the domain.
pub struct OrdinalScale<K, V> {
    ids: HashMap<K, usize>,
    range: Vec<V>,
}
impl<K: Eq + Hash, V> OrdinalScale<K, V> {
    /// Empty ranges and unknown keys return None.
    pub fn new(keys: impl IntoIterator<Item = K>, range: impl IntoIterator<Item = V>) -> Self {
        Self {
            ids: indices(keys),
            range: range.into_iter().collect(),
        }
    }
}
impl<K: Eq + Hash, V: Clone> ChartScale<K> for OrdinalScale<K, V> {
    type Output = V;
    fn project(&self, value: &K) -> Option<V> {
        let i = self.ids.get(value)?.checked_rem(self.range.len())?;
        Some(self.range[i].clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn discrete_and_precision_domains() {
        let keys = ["a", "b", "b", "c"];
        let band = BandScale::new(keys, (px(90.), px(0.))).padding(0.2);
        assert_eq!(band.bandwidth(), px(24.));
        assert_eq!(band.project(&"a"), Some(px(75.)));
        assert_eq!(band.nearest_index(px(-10.)), Some(2));
        let points = PointScale::new(keys, (px(90.), px(0.)));
        assert_eq!(points.project(&"c"), Some(px(0.)));
        assert_eq!(points.project(&"d"), None);
        assert_eq!(
            PointScale::<usize>::new([], (px(0.), px(2.))).nearest_index(px(1.)),
            None
        );
        assert_eq!(OrdinalScale::new(keys, [2, 3]).project(&"c"), Some(2));
        let m = u128::MAX;
        assert_eq!(
            LinearScale::new((m - 2, m), (px(0.), px(40.))).project(&(m - 1)),
            Some(px(20.))
        );
        assert_eq!(i128::MIN.fraction(i128::MAX, i128::MIN), Some(1.));
    }
    #[cfg(feature = "decimal")]
    #[test]
    fn decimals_normalize_before_narrowing() {
        let a: Decimal = "9007199254740992.01".parse().unwrap();
        let c: Decimal = "9007199254740992.03".parse().unwrap();
        let b: Decimal = "9007199254740992.02".parse().unwrap();
        assert_eq!(LinearScale::new((a, c), (px(10.), px(30.))).project(&b), Some(px(20.)));
    }
}
