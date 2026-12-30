//! Coordinate subtraction happens in the source representation. Wide values
//! are only needed while building a plot. GPUI retains the projected columns.
#[cfg(feature = "decimal")]
use super::Decimal;
use super::{ChartValue, SharedString, parts::plain};

/// Input to a linear coordinate transform. Domain types such as money and
/// counters can preserve their representation through `ChartValue::into_chart_number`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ChartNumber {
    /// Floating point input.
    Float(f64),
    /// A signed counter.
    Signed(i128),
    /// An unsigned counter.
    Unsigned(u128),
    /// A derived value whose fractional part would be lost if added to a
    /// large integer in floating point. The sign applies to the entire value.
    Fractional {
        /// Whether the value is below zero.
        negative: bool,
        /// Absolute integer part.
        whole: u128,
        /// Nonnegative remainder smaller than one.
        fraction: f64,
    },
    /// A fixed point input.
    #[cfg(feature = "decimal")]
    Decimal(Decimal),
}

impl std::fmt::Display for ChartNumber {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            Self::Float(v) => v.fmt(f),
            Self::Signed(v) => v.fmt(f),
            Self::Unsigned(v) => v.fmt(f),
            #[cfg(feature = "decimal")]
            Self::Decimal(v) => v.fmt(f),
            Self::Fractional {
                negative,
                whole,
                fraction,
            } => {
                let sign = if negative { "-" } else { "" };
                let remainder = fraction.to_string();
                write!(f, "{sign}{whole}{}", remainder.trim_start_matches('0'))
            }
        }
    }
}

impl ChartValue for ChartNumber {
    fn into_chart_number(self) -> Self {
        self
    }
    fn into_chart_value(self) -> f64 {
        match self {
            Self::Float(v) => v,
            Self::Signed(v) => v as f64,
            Self::Unsigned(v) => v as f64,
            Self::Fractional {
                negative,
                whole,
                fraction,
            } => {
                let v = whole as f64 + fraction;
                if negative { -v } else { v }
            }
            #[cfg(feature = "decimal")]
            Self::Decimal(v) => v.into_chart_value(),
        }
    }
}

impl ChartNumber {
    pub(super) fn wide(self) -> bool {
        match self {
            Self::Float(_) => false,
            Self::Fractional { .. } => true,
            Self::Signed(v) => v.unsigned_abs() >= 1 << 53,
            Self::Unsigned(v) => v >= 1 << 53,
            #[cfg(feature = "decimal")]
            Self::Decimal(_) => true,
        }
    }

    fn split(self) -> (Self, f64) {
        match self {
            Self::Fractional {
                negative: true,
                whole,
                fraction,
            } => (Self::Signed((whole as i128).wrapping_neg()), -fraction),
            Self::Fractional { whole, fraction, .. } => (Self::Unsigned(whole), fraction),
            n => (n, 0.),
        }
    }

    /// Compute a signed displacement before converting to layout units.
    #[inline]
    pub fn offset(self, origin: Self) -> f64 {
        use ChartNumber::*;
        match (self, origin) {
            (Fractional { .. }, _) | (_, Fractional { .. }) => {
                let (a, b) = self.split();
                let (x, y) = origin.split();
                a.offset(x) + (b - y)
            }
            (Unsigned(v), Unsigned(a)) => {
                if v >= a {
                    (v - a) as f64
                } else {
                    -((a - v) as f64)
                }
            }
            (Signed(v), Signed(a)) => {
                if v >= a {
                    v.abs_diff(a) as f64
                } else {
                    -(v.abs_diff(a) as f64)
                }
            }
            (Float(v), Signed(_) | Unsigned(_)) if v.fract() == 0. && v.abs() <= (1u64 << 53) as f64 => {
                Signed(v as i128).offset(origin)
            }
            (Signed(_) | Unsigned(_), Float(v)) if v.fract() == 0. && v.abs() <= (1u64 << 53) as f64 => {
                self.offset(Signed(v as i128))
            }
            (Unsigned(v), Signed(a)) if a >= 0 => Unsigned(v).offset(Unsigned(a as u128)),
            (Signed(v), Unsigned(a)) if v >= 0 => Unsigned(v as u128).offset(Unsigned(a)),
            #[cfg(feature = "decimal")]
            (Float(v), Decimal(a)) => {
                super::Decimal::try_from(v).map_or_else(|_| v - a.into_chart_value(), |v| Decimal(v).offset(origin))
            }
            #[cfg(feature = "decimal")]
            (Decimal(_), Float(_)) => -origin.offset(self),
            #[cfg(feature = "decimal")]
            (Decimal(v), Decimal(a)) => v.checked_sub(a).map_or_else(
                || v.into_chart_value() - a.into_chart_value(),
                ChartValue::into_chart_value,
            ),
            _ => self.into_chart_value() - origin.into_chart_value(),
        }
    }

    // A narrow signed displacement fits in an i64 and converts exactly to f64.
    // Check the full distance before subtracting the low bits to avoid wraparound.
    #[inline]
    pub(super) fn compact_offset(self, base: Self) -> Option<f64> {
        match (self, base) {
            (Self::Unsigned(v), Self::Unsigned(a)) if v.abs_diff(a) < 1 << 53 => {
                Some((v as i64).wrapping_sub(a as i64) as f64)
            }
            (Self::Signed(v), Self::Signed(a)) if v.abs_diff(a) < 1 << 53 => {
                Some((v as i64).wrapping_sub(a as i64) as f64)
            }
            #[cfg(feature = "decimal")]
            (Self::Decimal(v), Self::Decimal(a)) if v.scale() == a.scale() => {
                let diff = v.mantissa() - a.mantissa();
                (diff.unsigned_abs() < 1 << 53).then_some(diff as i64 as f64)
            }
            (Self::Float(v), _) if !v.is_finite() => Some(v),
            _ => None,
        }
    }

    // A compact decimal column stores differences in integer mantissa units.
    pub(super) fn unpack(self, units: f64) -> Option<Self> {
        #[cfg(feature = "decimal")]
        if let Self::Decimal(a) = self {
            if !units.is_finite() {
                return None;
            }
            return Decimal::try_from_i128_with_scale(a.mantissa() + units as i128, a.scale())
                .ok()
                .map(Self::Decimal);
        }
        self.at(units)
    }

    pub(super) fn project_column(self, values: &mut [f64], origin: Option<Self>) {
        #[cfg(feature = "decimal")]
        if let Self::Decimal(a) = self {
            // Translate before dividing. This keeps the zero of a narrow
            // domain exact even when the first observation is near its end.
            if let Some(delta) = origin.and_then(|o| self.compact_offset(o)) {
                let divisor = 10f64.powi(a.scale() as i32);
                for v in values {
                    *v = (*v + delta) / divisor;
                }
            } else {
                for v in values {
                    if let Some(n) = self.unpack(*v) {
                        *v = origin.map_or_else(|| n.into_chart_value(), |o| n.offset(o));
                    }
                }
            }
            return;
        }
        let delta = origin.map_or_else(|| self.into_chart_value(), |a| self.offset(a));
        if delta != 0. {
            for v in values {
                *v += delta;
            }
        }
    }

    /// Restore a coordinate for presentation, preserving fractions in derived
    /// readings such as moving averages even beyond the exact range of f64.
    pub fn at(self, offset: f64) -> Option<Self> {
        if !offset.is_finite() {
            return None;
        }
        if let Self::Fractional { .. } = self {
            let (base, fraction) = self.split();
            return base.at(offset + fraction);
        }
        if matches!(self, Self::Signed(_) | Self::Unsigned(_)) && offset.fract() != 0. {
            let base = self.into_chart_value();
            let value = base + offset;
            if !self.wide() && value - base == offset {
                return Some(Self::Float(value));
            }
            let negative = value < 0.;
            let integral = if negative { offset.ceil() } else { offset.floor() };
            let whole = match self.at(integral)? {
                Self::Signed(v) => v.unsigned_abs(),
                Self::Unsigned(v) => v,
                _ => unreachable!(),
            };
            return Some(Self::Fractional {
                negative,
                whole,
                fraction: (offset - integral).abs(),
            });
        }
        let n = offset;
        if matches!(self, Self::Signed(_) | Self::Unsigned(_)) && n.abs() >= u128::MAX as f64 {
            return None;
        }
        Some(match self {
            Self::Unsigned(v) => Self::Unsigned(if n >= 0. {
                v.checked_add(n as u128)?
            } else {
                v.checked_sub((-n) as u128)?
            }),
            Self::Signed(v) => Self::Signed(if n >= 0. {
                v.checked_add_unsigned(n as u128)?
            } else {
                v.checked_sub_unsigned((-n) as u128)?
            }),
            #[cfg(feature = "decimal")]
            Self::Decimal(v) => Self::Decimal(v.checked_add(Decimal::try_from(offset).ok()?)?),
            Self::Float(v) if (v + offset).is_finite() => Self::Float(v + offset),
            Self::Float(_) | Self::Fractional { .. } => return None,
        })
    }

    pub(super) fn restore(origin: Option<Self>, value: f64) -> Self {
        let Some(origin) = origin else {
            return Self::Float(value);
        };
        origin
            .at(value)
            .unwrap_or_else(|| Self::Float(origin.into_chart_value() + value))
    }

    pub(super) fn plus(self, other: Self) -> Self {
        match (self, other) {
            (Self::Float(0.), n) | (n, Self::Float(0.)) => Some(n),
            (Self::Signed(a), Self::Signed(b)) => a.checked_add(b).map(Self::Signed),
            (Self::Unsigned(a), Self::Unsigned(b)) => a.checked_add(b).map(Self::Unsigned),
            #[cfg(feature = "decimal")]
            (Self::Decimal(a), Self::Decimal(b)) => a.checked_add(b).map(Self::Decimal),
            _ => None,
        }
        .unwrap_or_else(|| Self::Float(self.into_chart_value() + other.into_chart_value()))
    }

    pub(super) fn label(self) -> SharedString {
        match self {
            Self::Float(v) => plain(v),
            _ => self.to_string().into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ChartNumber;

    #[test]
    fn wide_fractional_readings_preserve_the_sign_and_integer_part() {
        let base = 1u128 << 80;
        for (origin, step, label) in [
            (ChartNumber::Unsigned(base), 1.5, format!("{}.5", base + 1)),
            (ChartNumber::Unsigned(base), -0.25, format!("{}.75", base - 1)),
            (ChartNumber::Signed(-(base as i128)), 0.25, format!("-{}.75", base - 1)),
            (ChartNumber::Signed(-(base as i128)), -1.5, format!("-{}.5", base + 1)),
        ] {
            let n = origin.at(step).unwrap();
            assert_eq!(n.offset(origin), step);
            assert_eq!(origin.offset(n), -step);
            assert_eq!(n.to_string(), label);
            assert_eq!(n.at(-step).unwrap().offset(origin), 0.);
        }
    }
}
