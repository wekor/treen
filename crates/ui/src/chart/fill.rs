//! The same two layers draw a mark, its legend entry and its tooltip key.

use gpui::*;

/// A reusable outline for marks or lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChartStroke {
    pub(super) color: Hsla,
    pub(super) width: Pixels,
    pub(super) dash: Option<[Pixels; 2]>,
}

impl ChartStroke {
    /// The stroke ink.
    pub fn color(self) -> Hsla {
        self.color
    }
    /// Construct a solid outline in logical pixels.
    pub fn new(color: impl Into<Hsla>, width: impl Into<Pixels>) -> Self {
        Self {
            color: color.into(),
            width: super::nonnegative(width.into()),
            dash: None,
        }
    }

    /// Alternate painted and empty lengths along the path.
    pub fn dashed(mut self, on: impl Into<Pixels>, off: impl Into<Pixels>) -> Self {
        let lengths = [on.into(), off.into()];
        self.dash = lengths
            .iter()
            .all(|v| f32::from(*v).is_finite() && *v >= px(0.25))
            .then_some(lengths);
        self
    }

    /// Build a GPUI path using the configured stroke width and dash pattern.
    pub fn path(self) -> PathBuilder {
        let path = PathBuilder::stroke(self.width);
        if let Some(dash) = self.dash {
            path.dash_array(&dash)
        } else {
            path
        }
    }
}

// GPUI exposes equality but keeps gradient stops and pattern fields private.
// The legend key also hashes the row name and the representative color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Native(Background);

impl std::hash::Hash for Native {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_u8(self.0.is_transparent() as u8);
    }
}

// A shared ramp keeps its original stops until the painted edges are known.
// The local positions also let a callback return the fill for use elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Ramp {
    colors: [Hsla; 2],
    // Use exact bit patterns for equality and hashing without raising
    // ChartFill's alignment above that of a native GPUI background.
    values: [[u8; 8]; 2],
    local: [[u8; 8]; 2],
}

// Adjacent bars often share their colors but clip the gradient at different
// positions. Keep just the last pair of sRGB conversions for this paint pass.
#[derive(Default)]
pub(super) struct RampColors(Option<([Hsla; 2], [Rgba; 2])>);

impl RampColors {
    fn get(&mut self, colors: [Hsla; 2]) -> [Rgba; 2] {
        if let Some((key, rgba)) = &self.0
            && *key == colors
        {
            return *rgba;
        }
        let rgba = colors.map(Rgba::from);
        self.0 = Some((colors, rgba));
        rgba
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Decoration {
    Native(Native),
    Solid,
    Stripes(Hsla, u16, u16),
    Checker(Hsla, u16),
    Gradient(Hsla, u16),
    SharedVertical(Ramp),
    SharedHorizontal(Ramp),
    Vertical(Hsla, u16, u16),
    Horizontal(Hsla, u16, u16),
}

fn units(value: f32) -> u16 {
    (value * 16.).round().clamp(1., 4080.) as u16
}

/// A solid color, a two-stop gradient or a pattern over a solid background.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChartFill {
    pub(super) background: Hsla,
    decoration: Decoration,
}

impl ChartFill {
    /// Preserve a GPUI background unchanged. The representative color is
    /// used where a single color is needed, such as the outline of an area.
    pub fn native(background: Background, representative: impl Into<Hsla>) -> Self {
        Self {
            background: representative.into(),
            decoration: Decoration::Native(Native(background)),
        }
    }

    /// Fill the entire mark with one color.
    pub fn solid(color: impl Into<Hsla>) -> Self {
        Self {
            background: color.into(),
            decoration: Decoration::Solid,
        }
    }

    /// Draw diagonal stripes over a solid base, including in legends and tooltips.
    pub fn striped(background: impl Into<Hsla>, stripe: impl Into<Hsla>) -> Self {
        Self::stripes(background, stripe, 2., 4.)
    }

    /// Diagonal stripes with adjustable width and interval in logical pixels.
    pub fn stripes(background: impl Into<Hsla>, stripe: impl Into<Hsla>, width: f32, interval: f32) -> Self {
        Self {
            background: background.into(),
            decoration: Decoration::Stripes(stripe.into(), units(width), units(interval)),
        }
    }

    /// Alternating squares with a cell size in logical pixels.
    pub fn checkerboard(background: impl Into<Hsla>, ink: impl Into<Hsla>, size: f32) -> Self {
        Self {
            background: background.into(),
            decoration: Decoration::Checker(ink.into(), units(size)),
        }
    }

    /// Two color stops along a GPUI gradient angle in degrees.
    pub fn gradient(from: impl Into<Hsla>, to: impl Into<Hsla>, degrees: f32) -> Self {
        Self {
            background: from.into(),
            decoration: Decoration::Gradient(to.into(), (degrees.rem_euclid(360.) * 16.).round() as u16),
        }
    }

    pub(super) fn is_solid(self) -> bool {
        self.decoration == Decoration::Solid
    }

    // GPUI paints a snapped frame. Sample the shared color scale at those
    // edges, leaving the original data, hit regions and callback untouched.
    pub(super) fn on_column(
        self,
        axis: Axis,
        bounds: Bounds<Pixels>,
        window: &Window,
        colors: &mut RampColors,
        position: impl Fn(f64) -> Option<Pixels>,
    ) -> Self {
        let Some((direction, ramp)) = self.ramp() else {
            return self;
        };
        if direction != axis {
            return self;
        }
        let [Some(a), Some(b)] = ramp.values.map(|v| position(f64::from_ne_bytes(v))) else {
            return self;
        };
        let (start, end) = if axis == Axis::Vertical {
            (bounds.bottom(), bounds.top())
        } else {
            (bounds.left(), bounds.right())
        };
        let start = window.pixel_snap(start);
        let span = window.pixel_snap(end) - start;
        if span == px(0.) || a == b {
            return self;
        }
        ramp.sample(axis, [a, b].map(|p| f64::from((p - start) / span)), colors)
    }

    // Only a gradient perpendicular to the join keeps the same colors.
    pub(super) fn joins_along(&self, axis: Axis) -> bool {
        match self.decoration {
            Decoration::Solid => true,
            Decoration::Vertical(..) => axis == Axis::Horizontal,
            Decoration::Horizontal(..) => axis == Axis::Vertical,
            Decoration::Gradient(_, angle) => match axis {
                Axis::Horizontal => angle.is_multiple_of(180 * 16),
                Axis::Vertical => angle % (180 * 16) == 90 * 16,
            },
            _ => false,
        }
    }

    fn ramp(&self) -> Option<(Axis, &Ramp)> {
        match &self.decoration {
            Decoration::SharedVertical(ramp) => Some((Axis::Vertical, ramp)),
            Decoration::SharedHorizontal(ramp) => Some((Axis::Horizontal, ramp)),
            _ => None,
        }
    }

    // Once aligned, equal edges of the same ramp share a sample even when
    // the underlying observations have different subpixel heights.
    pub(super) fn same_column_fill(&self, other: &Self) -> bool {
        match (self.ramp(), other.ramp()) {
            (Some((a, ramp)), Some((b, next))) => a == b && ramp.values == next.values && ramp.colors == next.colors,
            _ => self == other,
        }
    }

    fn local(self, colors: &mut RampColors) -> Self {
        match self.ramp() {
            Some((axis, ramp)) => ramp.sample(axis, ramp.local.map(f64::from_ne_bytes), colors),
            None => self,
        }
    }

    pub(super) fn base(self) -> Background {
        self.base_with(&mut RampColors::default())
    }

    fn base_with(self, colors: &mut RampColors) -> Background {
        let fill = self.local(colors);
        match fill.decoration {
            Decoration::Native(native) => native.0,
            Decoration::Gradient(to, angle) => linear_gradient(
                angle as f32 / 16.,
                linear_color_stop(fill.background, 0.),
                linear_color_stop(to, 1.),
            ),
            Decoration::Vertical(to, a, b) | Decoration::Horizontal(to, a, b) => linear_gradient(
                if matches!(fill.decoration, Decoration::Vertical(..)) {
                    0.
                } else {
                    90.
                },
                linear_color_stop(fill.background, f32::from(a) / f32::from(u16::MAX)),
                linear_color_stop(to, f32::from(b) / f32::from(u16::MAX)),
            ),
            _ => fill.background.into(),
        }
    }

    pub(super) fn pattern(self) -> Option<Background> {
        match self.decoration {
            Decoration::Stripes(ink, width, gap) => Some(pattern_slash(ink, width as f32 / 16., gap as f32 / 16.)),
            Decoration::Checker(ink, size) => Some(checkerboard(ink, size as f32 / 16.)),
            _ => None,
        }
    }

    /// Paint a custom rectangle using this fill, including any gradient or pattern.
    pub fn paint(self, bounds: Bounds<Pixels>, corners: Corners<Pixels>, window: &mut Window) {
        window.paint_quad(fill(bounds, self.base()).corner_radii(corners));
        if let Some(pattern) = self.pattern() {
            window.paint_quad(fill(bounds, pattern).corner_radii(corners));
        }
    }

    /// Keep disjoint bases below their patterns. Batch the overlays on the
    /// stack so a long series never allocates a second list of rectangles.
    pub(super) fn paint_disjoint(
        mut marks: impl Iterator<Item = (Self, Bounds<Pixels>, Corners<Pixels>)>,
        window: &mut Window,
    ) {
        Self::paint_next(|_, _| marks.next(), window);
    }

    pub(super) fn paint_next(
        mut next: impl FnMut(&Window, &mut RampColors) -> Option<(Self, Bounds<Pixels>, Corners<Pixels>)>,
        window: &mut Window,
    ) {
        let mut colors = RampColors::default();
        let mut overlays = [None; 64];
        loop {
            let mut count = 0;
            window.paint_layer(|window| {
                while let Some((mark, bounds, corners)) = next(window, &mut colors) {
                    window.paint_quad(fill(bounds, mark.base_with(&mut colors)).corner_radii(corners));
                    if let Some(pattern) = mark.pattern() {
                        overlays[count] = Some((pattern, bounds, corners));
                        count += 1;
                        if count == overlays.len() {
                            break;
                        }
                    }
                }
            });
            if count > 0 {
                window.paint_layer(|window| {
                    for &(pattern, bounds, corners) in overlays[..count].iter().flatten() {
                        window.paint_quad(fill(bounds, pattern).corner_radii(corners));
                    }
                });
            }
            if count < overlays.len() {
                break;
            }
        }
    }
}

impl From<Background> for ChartFill {
    fn from(background: Background) -> Self {
        background
            .as_solid()
            .map_or_else(|| Self::native(background, transparent_black()), Self::solid)
    }
}

impl From<Hsla> for ChartFill {
    fn from(color: Hsla) -> Self {
        Self::solid(color)
    }
}

impl From<Rgba> for ChartFill {
    fn from(color: Rgba) -> Self {
        Self::solid(color)
    }
}

impl super::BarGeometry {
    /// Convert a source value to the same units as the span and gradient stops.
    pub fn coordinate(&self, value: impl super::ChartValue) -> f64 {
        match self.origin {
            Some(origin) => value.into_chart_number().offset(origin),
            None => value.into_chart_value(),
        }
    }

    /// Map a value to a position along this segment, from base (0) to tip (1).
    /// Positions outside the segment are intentionally left unclamped.
    pub fn gradient_position(&self, value: f64) -> Option<f64> {
        use super::ScaleValue as _;
        let (a, b) = self.span;
        if self.logarithmic {
            value.ln().fraction(a.ln(), b.ln())
        } else {
            value.fraction(a, b)
        }
    }

    fn angle(&self) -> f32 {
        use super::BarDirection::*;
        let degrees: f32 = match self.direction {
            Up => 0.,
            Right => 90.,
            Down => 180.,
            Left => 270.,
        };
        if self.positive {
            degrees
        } else {
            (degrees + 180.) % 360.
        }
    }

    /// Orient a local gradient from the segment's base to its tip.
    pub fn gradient(&self, base: impl Into<Hsla>, tip: impl Into<Hsla>) -> ChartFill {
        ChartFill::gradient(base, tip, self.angle())
    }

    /// Sample a shared gradient defined in axis units. Values outside the stops
    /// use the nearest color. Invalid inputs fall back to the original fill.
    /// Pass `mark.data_range` or `mark.domain` endpoints for a chart-wide ramp.
    /// Dense columns sample in-domain stops at the painted pixel edges unless
    /// a minimum length is set. The callback always sees the source span.
    pub fn gradient_between(&self, from: (f64, impl Into<Hsla>), to: (f64, impl Into<Hsla>)) -> ChartFill {
        let (Some(mut a), Some(mut b)) = (self.gradient_position(from.0), self.gradient_position(to.0)) else {
            return self.fill;
        };
        let angle = self.angle();
        if angle >= 180. {
            (a, b) = (1. - a, 1. - b);
        }
        let (base, tip) = (from.1.into(), to.1.into());
        if base == tip {
            return base.into();
        }
        let vertical = matches!(self.direction, super::BarDirection::Up | super::BarDirection::Down);
        let ramp = Ramp {
            colors: [base, tip],
            values: [from.0.to_ne_bytes(), to.0.to_ne_bytes()],
            local: [a.to_ne_bytes(), b.to_ne_bytes()],
        };
        let mut fill = ChartFill {
            background: base,
            decoration: if vertical {
                Decoration::SharedVertical(ramp)
            } else {
                Decoration::SharedHorizontal(ramp)
            },
        };
        if a < 0. || b < a || b <= 0. || a >= 1. {
            let local = fill.local(&mut RampColors::default());
            if local.is_solid() {
                return local;
            }
            fill.background = local.background;
        }
        fill
    }
}

impl Ramp {
    fn sample(&self, axis: Axis, [mut a, mut b]: [f64; 2], colors: &mut RampColors) -> ChartFill {
        let [mut base, mut tip] = self.colors;
        if a > b {
            std::mem::swap(&mut a, &mut b);
            std::mem::swap(&mut base, &mut tip);
        }
        if b <= 0. {
            return tip.into();
        }
        if a >= 1. || base == tip {
            return base.into();
        }
        // GPUI interpolates sRGB channels. Sample the intersection before
        // clipping the stop positions so adjacent segments meet at the same color.
        if a < 0. || b > 1. {
            let [c, d] = colors.get([base, tip]);
            let sample = |position: f64| {
                let t = ((position - a) / (b - a)) as f32;
                Hsla::from(Rgba {
                    r: c.r + t * (d.r - c.r),
                    g: c.g + t * (d.g - c.g),
                    b: c.b + t * (d.b - c.b),
                    a: c.a + t * (d.a - c.a),
                })
            };
            if a < 0. {
                base = sample(0.);
            }
            if b > 1. {
                tip = sample(1.);
            }
        }
        let units = |p: f64| (p * f64::from(u16::MAX)).round() as u16;
        ChartFill {
            background: base,
            decoration: if axis == Axis::Vertical {
                Decoration::Vertical(tip, units(a), units(b))
            } else {
                Decoration::Horizontal(tip, units(a), units(b))
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Bounds, ChartFill, Decoration, RampColors, black, white};
    use crate::{BarDirection, BarGeometry};

    #[test]
    fn shared_ramps_fit_in_the_native_fill_storage() {
        assert!(size_of::<ChartFill>() <= size_of::<gpui::Background>() + size_of::<gpui::Hsla>());
    }

    #[test]
    fn clipped_stops_meet_across_a_stack_and_follow_both_directions() {
        let mut bar = BarGeometry {
            index: 0,
            series: 0,
            bounds: Bounds::default(),
            plot_bounds: Bounds::default(),
            origin: None,
            domain: (-100., 100.),
            data_range: (-80., 80.),
            span: (0., 20.),
            direction: BarDirection::Up,
            fill: black().into(),
            positive: true,
            logarithmic: false,
        };
        let gradient = |b: BarGeometry| {
            b.gradient_between((0., black()), (80., white()))
                .local(&mut RampColors::default())
        };
        assert_eq!(
            bar.gradient_between((0., black()), (80., white())).base(),
            gradient(bar).base()
        );
        let Decoration::Vertical(tip, 0, u16::MAX) = gradient(bar).decoration else {
            panic!()
        };
        assert!((tip.l - 0.25).abs() < 0.0001);
        bar.span = (20., 80.);
        assert_eq!(gradient(bar).background, tip);
        bar.direction = BarDirection::Left;
        let reversed = gradient(bar);
        assert_eq!(reversed.background, white());
        assert_eq!(reversed.decoration, Decoration::Horizontal(tip, 0, u16::MAX));
        bar.positive = false;
        bar.span = (0., -100.);
        assert_eq!(
            bar.gradient(black(), white()),
            ChartFill::gradient(black(), white(), 90.)
        );
        let inner = bar
            .gradient_between((-75., white()), (-25., black()))
            .local(&mut RampColors::default());
        assert_eq!(inner.decoration, Decoration::Horizontal(white(), 16384, 49151));
        assert_eq!(gradient(bar), ChartFill::solid(black()));
        bar.logarithmic = true;
        bar.span = (1., 100.);
        assert_eq!(bar.gradient_position(10.), Some(0.5));
        assert_eq!(gradient(bar), bar.fill);
        assert_eq!(bar.gradient_position(f64::NAN), None);
    }
}
