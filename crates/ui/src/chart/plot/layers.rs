//! Independent, sparse series sharing the regular chart axes, legend, paths and cursor.
use super::*;
use crate::chart::{
    ChartActivation, ChartData, ChartLegendChange, ChartLegendItem, ChartLegendPosition, ChartStatus, ChartTooltip,
    ChartValue, ChartViewport, data::watch, legend::Controls, parts::LegendLayout,
};
use crate::chart::{nonnegative, plot};
use std::hash::{DefaultHasher, Hash, Hasher};

/// A data coordinate selected in a layered plot. Keyboard actions address the whole x coordinate.
#[derive(Clone, Debug)]
pub struct ChartPoint {
    /// Numeric coordinate or Unix milliseconds.
    pub x: f64,
    /// Original layer ID for an individual mark, independent of the visible legend order.
    pub series_id: Option<ElementId>,
    /// Ordinal among observations sharing this coordinate.
    pub occurrence: usize,
    /// Explicit source key of this mark, or the selected category key for keyboard activation.
    pub point_id: Option<ElementId>,
}

type PointAction = Box<dyn Fn(&ChartPoint, &mut Window, &mut App)>;

/// Unsupported layer settings. Rendering an invalid configuration shows a
/// localized alert. Hosts can use [`LayerChart::validate`] for precise diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartLayerError {
    /// Stacking requires a bar or area on a linear value axis.
    Stack,
    /// Only lines and areas support interpolation and point dots.
    Curve,
    /// A moving average needs at least one observation.
    Period,
    /// Layers sharing an axis require a common origin. Stacking and logarithms require an absolute value axis.
    Origin,
    /// Candles require an upright plot with an increasing value axis.
    CandleDirection,
}

/// A mark and an independently sampled source. Layers paint in insertion order.
#[derive(Clone)]
pub struct ChartLayer {
    style: ChartSeries,
    data: ChartData,
    kind: Kind,
    secondary: bool,
    buckets: Option<usize>,
    target: bool,
    average: Option<usize>,
    explicit_curve: bool,
    custom: Option<Rc<dyn Shape>>,
    prices: Option<Rc<[ChartData; 3]>>,
    stacked: bool,
    curve: Curve,
    dots: bool,
}

impl ChartLayer {
    fn new(kind: Kind, style: impl Into<ChartSeries>, data: &ChartData) -> Self {
        Self {
            kind,
            style: style.into(),
            data: data.clone(),
            secondary: false,
            buckets: None,
            target: false,
            average: None,
            explicit_curve: false,
            custom: None,
            prices: None,
            stacked: false,
            curve: Curve::Linear,
            dots: false,
        }
    }
    /// Draw a target tick at each supplied coordinate. Targets have their
    /// own data, legend and tooltip entries and do not increase the total.
    pub fn target(style: impl Into<ChartSeries>, data: &ChartData) -> Self {
        Self {
            target: true,
            ..Self::bars(style, data)
        }
    }
    /// Compute a trailing mean from source observations before projection.
    /// A missing value invalidates every window containing it.
    pub fn moving_average(style: impl Into<ChartSeries>, data: &ChartData, periods: usize) -> Self {
        Self {
            average: Some(periods),
            ..Self::line(style, data)
        }
    }
    /// Check options before mounting a dynamically configured layer.
    pub fn validate(&self) -> Result<(), ChartLayerError> {
        if self.stacked && (!matches!(self.kind, Kind::Bar | Kind::Area) || self.target) {
            return Err(ChartLayerError::Stack);
        }
        if (self.explicit_curve || self.dots)
            && (!matches!(self.kind, Kind::Line | Kind::Area) || self.prices.is_some())
        {
            return Err(ChartLayerError::Curve);
        }
        if self.average == Some(0) {
            return Err(ChartLayerError::Period);
        }
        Ok(())
    }
    /// Draw one bar per sample. Multiple bar layers share the available band.
    pub fn bars(style: impl Into<ChartSeries>, data: &ChartData) -> Self {
        Self::new(Kind::Bar, style, data)
    }
    /// Connect consecutive samples with straight lines. Explicit gaps break the line.
    pub fn line(style: impl Into<ChartSeries>, data: &ChartData) -> Self {
        Self::new(Kind::Line, style, data)
    }
    /// Fill to the baseline, leaving explicit gaps open.
    pub fn area(style: impl Into<ChartSeries>, data: &ChartData) -> Self {
        Self::new(Kind::Area, style, data)
    }
    /// Draw individual observations, including duplicate x values.
    pub fn scatter(style: impl Into<ChartSeries>, data: &ChartData) -> Self {
        Self::new(Kind::Scatter, style, data)
    }
    /// Plot candles on the close series timeline. Open, high and low are joined
    /// by coordinate and duplicate ordinal. Missing fields skip the candle.
    /// The fill and stroke override rising and falling colors respectively.
    pub fn candles(
        style: impl Into<ChartSeries>,
        open: &ChartData,
        high: &ChartData,
        low: &ChartData,
        close: &ChartData,
    ) -> Self {
        let mut layer = Self::new(Kind::Line, style, close);
        layer.prices = Some(Rc::new([open.clone(), high.clone(), low.clone()]));
        layer
    }

    /// Stack with other opted-in bars or areas of the same type on the same linear axis.
    pub fn stacked(mut self) -> Self {
        self.stacked = true;
        self
    }

    /// Draw custom marks using the same scales, legend and input as built-in layers.
    pub fn custom(style: impl Into<ChartSeries>, data: &ChartData, shape: impl Shape) -> Self {
        let mut layer = Self::new(Kind::Scatter, style, data);
        layer.custom = Some(Rc::new(shape));
        layer
    }
    /// Use straight segments for a line or area.
    pub fn linear(mut self) -> Self {
        self.explicit_curve = true;
        self.curve = Curve::Linear;
        self
    }
    /// Use a monotone curve for a line or area.
    pub fn smooth(mut self) -> Self {
        self.explicit_curve = true;
        self.curve = Curve::Smooth;
        self
    }
    /// Use horizontal steps for a line or area.
    pub fn step(mut self) -> Self {
        self.explicit_curve = true;
        self.curve = Curve::Step;
        self
    }
    /// Mark each observation on the line.
    pub fn dots(mut self) -> Self {
        self.dots = true;
        self
    }

    /// Use the independent, linear right axis.
    pub fn secondary(mut self) -> Self {
        self.secondary = true;
        self
    }
    /// For dense overviews keep extrema per bucket, endpoints and gap separators.
    /// By default the budget follows the physical length of the category axis.
    /// Candles keep the first open, maximum high, minimum low and final close of
    /// each group, keyed to its last complete observation. Zero disables sampling.
    pub fn sample_buckets(mut self, count: usize) -> Self {
        self.buckets = Some(count);
        self
    }

    fn id(&self) -> ElementId {
        self.style
            .id
            .as_deref()
            .cloned()
            .unwrap_or_else(|| self.style.name.clone().into())
    }

    fn fill(&self, i: usize, cx: &App) -> ChartFill {
        self.style.fill.unwrap_or_else(|| {
            self.style
                .stroke
                .filter(|_| self.kind != Kind::Bar)
                .map_or_else(|| palette(i, cx), |s| s.color)
                .into()
        })
    }
}

#[derive(Default)]
struct Layers {
    list: Vec<ChartLayer>,
    controls: Controls,
    legend: Option<bool>,
    legend_layout: LegendLayout,
    point: Option<PointAction>,
}

/// A Cartesian chart whose layers can use different sampling rates, x values and data sources.
/// All inputs share the same x units. An absent observation is distinct from a gap in a source.
#[derive(IntoElement)]
#[must_use]
pub struct LayerChart {
    plot: AxisOptions,
    marks: Layers,
}

impl Styled for LayerChart {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.plot.style
    }
}
impl LayerChart {
    /// Create an interactive plot using a stable chart ID.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            plot: AxisOptions::new(Some(id.into()), 0),
            marks: Layers::default(),
        }
    }
    /// Use the caller's file, line and column as the chart ID.
    #[track_caller]
    pub fn auto() -> Self {
        Self::new(std::panic::Location::caller())
    }

    /// Create a compact non-interactive plot without retained state.
    pub fn new_static() -> Self {
        Self {
            plot: AxisOptions::new(None, 0),
            marks: Layers::default(),
        }
        .x_axis(false)
        .y_axis(false)
        .grid(false)
        .legend(false)
    }
    fn origins(&self) -> Result<super::precision::Origins, ChartLayerError> {
        let mut axes = [None; 3];
        for layer in &self.marks.list {
            let origin = layer.data.1.as_deref();
            let x = origin.and_then(|o| o.x);
            let y = origin.and_then(|o| o.y);
            if y.is_some() && (layer.stacked || (!layer.secondary && self.plot.log()))
                || layer
                    .prices
                    .as_ref()
                    .is_some_and(|prices| prices.iter().any(|p| p.1 != layer.data.1))
            {
                return Err(ChartLayerError::Origin);
            }
            for (slot, value) in [(0, x), (1 + usize::from(layer.secondary), y)] {
                if *axes[slot].get_or_insert(value) != value {
                    return Err(ChartLayerError::Origin);
                }
            }
        }
        Ok(super::precision::Origins {
            x: axes[0].flatten(),
            y: axes[1].flatten(),
            secondary: axes[2].flatten(),
        })
    }

    /// Check each visible or hidden series and the chart-wide axis choices.
    pub fn validate(&self) -> Result<(), ChartLayerError> {
        self.validate_layers()?;
        self.origins().map(|_| ())
    }

    fn validate_layers(&self) -> Result<(), ChartLayerError> {
        for layer in &self.marks.list {
            layer.validate()?;
            if layer.stacked && self.plot.log() && !layer.secondary {
                return Err(ChartLayerError::Stack);
            }
            if layer.prices.is_some()
                && (self.plot.category_axis == Axis::Vertical || self.plot.extras.as_ref().is_some_and(|e| e.reverse))
            {
                return Err(ChartLayerError::CandleDirection);
            }
        }
        Ok(())
    }
    /// Add target ticks using a source in the plot's category units.
    pub fn target(self, style: impl Into<ChartSeries>, data: &ChartData) -> Self {
        self.layer(ChartLayer::target(style, data))
    }
    /// Add a trailing average in the primary value units.
    pub fn moving_average(self, style: impl Into<ChartSeries>, data: &ChartData, periods: usize) -> Self {
        self.layer(ChartLayer::moving_average(style, data, periods))
    }
    /// Add one layer, drawn above any previously added layers.
    pub fn layer(mut self, layer: ChartLayer) -> Self {
        self.marks.list.push(layer);
        self
    }
    /// Format numeric coordinates as UTC Unix milliseconds.
    pub fn time_axis(mut self, enabled: bool) -> Self {
        self.plot.extra().time = enabled;
        self
    }
    /// Show or hide the legend. By default it appears for two or more layers.
    pub fn legend(mut self, enabled: bool) -> Self {
        self.marks.legend = Some(enabled);
        self
    }
    /// Inspect the original coordinate and stable series ID when activating a mark.
    pub fn on_point_activate(mut self, f: impl Fn(&ChartPoint, &mut Window, &mut App) + 'static) -> Self {
        self.marks.point = Some(Box::new(f));
        self
    }

    /// Limit category ticks to these indices in the sorted visible timeline.
    pub fn x_tick_indices(mut self, indices: impl IntoIterator<Item = usize>) -> Self {
        let mut indices: Vec<_> = indices.into_iter().collect();
        indices.sort_unstable();
        indices.dedup();
        self.plot.x_ticks = Some(TickSelection::Indices(indices));
        self
    }
    /// Sum visible values at the cursor, excluding targets and moving averages.
    /// Only the close contributes for candles.
    pub fn tooltip_total(mut self, name: impl Into<SharedString>) -> Self {
        self.plot.total = Some((name.into(), None));
        self
    }

    rules!();
    bar_options!();
    candle_options!();
    axes!();
    secondary_axis!();
    activation!(plot);
    legend_options!(marks);
}

pub(super) enum LayerMark {
    Custom(Box<custom::Custom>),
    Candles {
        prices: Vec<Candle>,
        trend: TrendColors<Hsla>,
        slot: usize,
    },
    Bars {
        bars: Bars,
        offset: usize,
        slots: usize,
        spacing: f32,
    },
    Lines(Lines),
    Target {
        spans: Spans,
        slot: usize,
        color: Hsla,
        spacing: f32,
    },
}

struct Projected {
    edges: Option<Box<Edges>>,
    layer: ChartLayer,
    slot: usize,
    fill: ChartFill,
    samples: Vec<(f64, f64)>,
    origin: crate::chart::data::Origin,
    ordinals: Vec<usize>,
    stack: Vec<(f64, f64)>,
    prices: Vec<Candle>,
}

// Multiple observations at a timestamp are paired in source order. Do not fill in a
// rectangular series × timestamp matrix for sources with little or no overlap.
impl Projected {
    fn timeline(&self) -> impl Iterator<Item = (f64, usize)> + '_ {
        let mut prev = None;
        let mut occurrence = 0;
        self.samples.iter().enumerate().map(move |(i, &(x, _))| {
            occurrence = if prev == Some(x) { occurrence + 1 } else { 0 };
            prev = Some(x);
            (
                if x == 0. { 0. } else { x },
                self.ordinals.get(i).copied().unwrap_or(occurrence),
            )
        })
    }
}
fn compare(a: &(f64, usize), b: &(f64, usize)) -> std::cmp::Ordering {
    a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))
}

type Row = (f64, usize);
pub(in crate::chart) fn coordinate_id((x, k): Row) -> ElementId {
    if k == 0 {
        return x.to_bits().into();
    }
    // Avoid a String and Arc per duplicate observation.
    let mut bytes = [0; 20];
    bytes[..8].copy_from_slice(&x.to_bits().to_le_bytes());
    bytes[8..16].copy_from_slice(&(k as u64).to_le_bytes());
    ElementId::OpaqueId(bytes)
}

fn timeline(layers: &[Projected]) -> Vec<Row> {
    let Some((first, rest)) = layers.split_first() else {
        return Vec::new();
    };
    let mut union: Vec<_> = first.timeline().collect();
    let mut scratch = Vec::new();
    for p in rest {
        if p.samples.len() == union.len() && p.timeline().eq(union.iter().copied()) {
            continue;
        }
        // Both inputs are sorted. Reuse the two buffers across sparse sources.
        scratch.clear();
        scratch.reserve(union.len() + p.samples.len());
        let mut a = union.iter().copied().peekable();
        for b in p.timeline() {
            while a.peek().is_some_and(|r| compare(r, &b).is_lt()) {
                scratch.push(a.next().unwrap());
            }
            if a.peek() == Some(&b) {
                a.next();
            }
            scratch.push(b);
        }
        scratch.extend(a);
        std::mem::swap(&mut scratch, &mut union);
    }
    union
}

// Independent extrema can miss a peak in a cumulative boundary. Stream the
// contributing rows once, retaining the signed minima and maxima in each bucket.
fn add_stack_extrema(layers: &[Projected], domain: Option<(f64, f64)>, rows: &mut Vec<Row>, cx: &App) {
    let mut extra = Vec::new();
    for group in 0..4 {
        let mut sources: Vec<_> = layers
            .iter()
            .filter(|p| p.layer.stacked && p.stack_group() == group)
            .map(|p| {
                let data = p.layer.data.0.read(cx);
                let range = data.range(domain);
                (data, range, p.layer.buckets.unwrap_or_default())
            })
            .collect();
        if sources.len() < 2 {
            continue;
        }
        let Some(span) = sources
            .iter()
            .filter(|(_, r, n)| *n > 0 && r.len() > n.saturating_mul(2))
            .map(|(_, r, n)| r.len().div_ceil(*n))
            .min()
        else {
            continue;
        };
        let mut peaks = vec![[(f64::NEG_INFINITY, (0., 0)); 4]; sources.len()];
        let mut last = None;
        let mut k = 0;
        let mut offset = 0;
        loop {
            let next = sources
                .iter()
                .filter(|(_, r, _)| r.start < r.end)
                .filter_map(|(data, r, _)| data.row(r.start))
                .map(|p| p.0)
                .reduce(f64::min);
            if offset == span || next.is_none() {
                for pair in &mut peaks {
                    for peak in pair {
                        if peak.0.is_finite() {
                            extra.push(peak.1);
                        }
                        peak.0 = f64::NEG_INFINITY;
                    }
                }
                offset = 0;
            }
            let Some(x) = next else { break };
            k = if last == Some(x) { k + 1 } else { 0 };
            last = Some(x);
            let mut value = [0.; 2];
            for ((data, r, _), peaks) in sources.iter_mut().zip(&mut peaks) {
                if r.start == r.end {
                    continue;
                }
                let (t, y) = data.row(r.start).unwrap();
                if t != x {
                    continue;
                }
                r.start += 1;
                if !y.is_finite() {
                    continue;
                }
                let side = usize::from(y < 0.);
                value[side] += y.abs();
                for (slot, test) in [(side, value[side]), (side + 2, -value[side])] {
                    if test > peaks[slot].0 {
                        peaks[slot] = (test, (if x == 0. { 0. } else { x }, k));
                    }
                }
            }
            offset += 1;
        }
    }
    if !extra.is_empty() {
        rows.append(&mut extra);
        rows.sort_unstable_by(compare);
        rows.dedup();
    }
}

impl Projected {
    fn stack_group(&self) -> usize {
        2 * usize::from(self.layer.secondary) + usize::from(self.layer.kind == Kind::Area)
    }
    fn align(&mut self, rows: &[Row], log: bool, cx: &App) {
        if self.samples.len() == rows.len() {
            return;
        }
        let data = self.layer.data.0.read(cx);
        let avg = self.layer.average.map(|n| data.average(n));
        let data = avg.as_deref().unwrap_or(data);
        self.samples.clear();
        self.origin.indices.clear();
        self.ordinals.clear();
        for &(x, k) in rows {
            if let Some((index, y)) = data.lookup(x, k) {
                self.samples.push((x, if log && y <= 0. { f64::NAN } else { y }));
                self.origin.indices.push(index);
                if data.has_ties() {
                    self.ordinals.push(k);
                }
            }
        }
    }

    fn spans(&self, rows: &[(f64, usize)], baseline: f64) -> Spans {
        let values = self.samples.iter().map(|p| p.1).collect();
        if self.samples.len() == rows.len() {
            return Spans::Plain { baseline, values };
        }
        let mut hash = DefaultHasher::new();
        let mut start = 0;
        let indices = self
            .timeline()
            .map(|coord| {
                // Nearby matches dominate interleaved time series. Bound the
                // linear search so a rare source can still skip long gaps.
                let i = if let Some(offset) = rows[start..].iter().take(8).position(|&r| r == coord) {
                    start + offset
                } else {
                    start + rows[start..].partition_point(|r| compare(r, &coord).is_lt())
                };
                start = i + 1;
                i.hash(&mut hash);
                i
            })
            .collect();
        Spans::Indexed(Box::new(Indexed {
            baseline,
            values,
            rows: indices,
            hash: hash.finish(),
        }))
    }
}

pub(super) fn pixel_budget(length: Pixels, window: &Window) -> usize {
    // Preserve the previous exact navigation range for screen readers.
    let floor = if window.is_a11y_active() { 1024 } else { 64 };
    ((f32::from(length) * window.scale_factor() / 2.).ceil() as usize)
        .clamp(floor, 16384)
        .next_multiple_of(32)
}
fn budget(plot: &mut AxisOptions, window: &mut Window, cx: &App) -> usize {
    let axis = plot.category_axis;
    let size = crate::chart::view::panel_size(window.current_view(), cx).unwrap_or_else(|| window.viewport_size());
    let size_hint = if axis == Axis::Horizontal {
        plot.style.size.width
    } else {
        plot.style.size.height
    };
    let length = match size_hint {
        Some(Length::Definite(DefiniteLength::Absolute(AbsoluteLength::Pixels(length)))) => length,
        _ => size.along(axis),
    };
    let estimate = pixel_budget(length, window);
    let Some(id) = &plot.id else { return estimate };
    let cell = window.with_global_id((id.clone(), "pixels").into(), |id, window| {
        window.with_element_state(id, |old: Option<Rc<std::cell::Cell<usize>>>, _| {
            let c = old.unwrap_or_else(|| Rc::new(std::cell::Cell::new(estimate)));
            (c.clone(), c)
        })
    });
    let n = cell.get();
    plot.extra().budget = Some(cell);
    n
}

type Projection = (Vec<(f64, f64)>, crate::chart::data::Origin, Vec<Candle>);

fn candles(
    close: &crate::chart::data::Samples,
    fields: &[ChartData; 3],
    domain: Option<(f64, f64)>,
    buckets: usize,
    log: bool,
    cx: &App,
) -> Projection {
    let [mut open, mut high, mut low] = fields.each_ref().map(|source| source.0.read(cx).join(domain));
    let range = close.range(domain);
    let stride = range.len().div_ceil(buckets.max(1)).max(1);
    let stride = if buckets == 0 { 1 } else { stride };
    let n = range.len().div_ceil(stride);
    let mut samples = Vec::with_capacity(n);
    let mut prices = Vec::with_capacity(n);
    let mut origin = crate::chart::data::Origin {
        start: range.start,
        indices: Vec::with_capacity(if stride > 1 { n } else { 0 }),
    };
    for start in (range.start..range.end).step_by(stride) {
        let end = (start + stride).min(range.end);
        let mut price = Candle::EMPTY;
        let mut index = end - 1;
        for i in start..end {
            let (x, value) = close.row(i).unwrap();
            let c = Candle {
                open: open(x),
                high: high(x),
                low: low(x),
                close: value,
            };
            if c.is_complete() && (!log || c.values().all(|v| v > 0.)) {
                if !price.open.is_finite() {
                    price = c;
                } else {
                    price.high = price.high.max(c.high);
                    price.low = price.low.min(c.low);
                    price.close = c.close;
                }
                index = i;
            }
        }
        if stride > 1 {
            origin.indices.push(index);
        }
        samples.push((close.row(index).unwrap().0, price.close));
        prices.push(price);
    }
    (samples, origin, prices)
}

impl RenderOnce for LayerChart {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let origins = self.validate_layers().and_then(|_| self.origins());
        let Self { mut plot, mut marks } = self;
        if let Err(error) = origins {
            let message = match error {
                ChartLayerError::Origin => "chart.invalid_origin",
                ChartLayerError::Stack => "chart.invalid_stack",
                ChartLayerError::Curve => "chart.invalid_curve",
                ChartLayerError::Period => "chart.invalid_period",
                ChartLayerError::CandleDirection => "chart.invalid_candle_direction",
            };
            plot.options.edit().status = Some(ChartStatus::Error(tr(message).into()));
        }
        if let Some(id) = &mut plot.id {
            plot.options.reserve(id, plot.interaction, window, cx);
        }
        if let Some(state) = plot.options.placeholder(plot.id.as_ref(), false, &plot.style, cx) {
            return state;
        }
        let origins = origins.unwrap_or_default();
        if plot.precision.is_some() || origins.x.is_some() || origins.y.is_some() || origins.secondary.is_some() {
            plot.precision.take().unwrap_or_default().apply(&mut plot, origins);
        }
        plot.bind_viewport(cx);
        let log = plot.log();
        let domain = plot
            .extras
            .as_ref()
            .and_then(|e| e.x_domain)
            .filter(|(a, b)| a.is_finite() && b.is_finite() && a < b);
        if let Some(id) = &plot.id
            && marks
                .list
                .iter()
                .any(|l| l.style.id.is_some() && l.style.fill.is_none())
        {
            let series = marks.list.iter_mut().map(|l| {
                let automatic = l.kind == Kind::Bar || l.style.stroke.is_none();
                (l.style.id.as_deref(), automatic.then_some(&mut l.style.fill))
            });
            crate::chart::legend::assign_colors(id, series, window, cx);
        }
        let show = marks
            .legend
            .unwrap_or(marks.list.len() > 1 || plot.extras.as_ref().is_some_and(|e| !e.rules.is_empty()));
        let mut legend = None;
        let mut prepared = None;
        if show || marks.controls.enabled() {
            let entries = marks
                .list
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    (
                        Some(l.id()),
                        l.style.name.clone(),
                        if l.target {
                            Swatch::Target(l.fill(i, cx).background)
                        } else {
                            Swatch::Fill(l.fill(i, cx))
                        },
                    )
                })
                .chain(plot.extras.iter().flat_map(|e| &e.rules).map(|r| {
                    (
                        None,
                        r.name.clone(),
                        if r.high.is_some() {
                            Swatch::Fill(r.color.into())
                        } else {
                            Swatch::Target(r.color)
                        },
                    )
                }))
                .collect::<Vec<_>>();
            if marks.controls.enabled() {
                let mut p = marks
                    .controls
                    .prepare(plot.id.as_ref(), marks.legend_layout, show, entries, window, cx);
                if let Some(extra) = &mut plot.extras {
                    let mut i = marks.list.len();
                    extra.rules.retain(|_| {
                        i += 1;
                        p.visible(i - 1)
                    });
                }
                legend = p.legend.take();
                prepared = Some(p);
            } else {
                legend = Some(super::legend(
                    entries.into_iter().map(|(_, name, mark)| (name, mark)),
                    marks.legend_layout,
                    cx,
                ));
            }
        }
        let adaptive = if marks.list.iter().any(|l| l.buckets.is_none()) {
            budget(&mut plot, window, cx)
        } else {
            0
        };
        let mut projected = Vec::with_capacity(marks.list.len());
        let mut watched = HashSet::new();
        let mut had_data = false;
        if plot.options.selection() {
            plot.options.edit().mark.get_or_insert_with(Default::default).series =
                marks.list.iter().map(|l| Some(l.id())).collect();
        }
        let keys = (marks.point.is_some() || plot.activate.is_some())
            .then(|| marks.list.iter().map(ChartLayer::id).collect::<Vec<_>>());
        for (slot, mut layer) in marks.list.into_iter().enumerate() {
            let data = &layer.data.0;
            if let Some(id) = &plot.id
                && watched.insert(data.entity_id())
            {
                watch(id, data, window, cx);
            }
            if let Some(fields) = &layer.prices
                && let Some(id) = &plot.id
            {
                for source in fields.iter() {
                    if watched.insert(source.0.entity_id()) {
                        watch(id, &source.0, window, cx);
                    }
                }
            }
            let data = data.read(cx);
            if prepared.as_ref().is_some_and(|legend| !legend.visible(slot)) {
                had_data |= data.extent().is_some();
                continue;
            }
            let logarithmic = log && !layer.secondary;
            let average = layer.average.map(|n| data.average(n));
            let data = average.as_deref().unwrap_or(data);
            let buckets = *layer.buckets.get_or_insert(adaptive);
            let (samples, origin, prices) = if let Some(fields) = &layer.prices {
                // Exact reads take precedence over grouping when another layer
                // needs the close at a particular timestamp.
                let exact = plot.options.selected_id().is_some() || plot.total.is_some();
                candles(data, fields, domain, if exact { 0 } else { buckets }, logarithmic, cx)
            } else {
                let buckets = if average.is_some() && plot.options.selected_id().is_some() {
                    0
                } else {
                    buckets
                };
                let (samples, origin) = data.visible(
                    domain,
                    buckets,
                    logarithmic,
                    plot.options.selected_id(),
                    layer.custom.is_some() || layer.stacked || plot.total.is_some() || average.is_some(),
                );
                (samples, origin, Vec::new())
            };
            let ordinals = if origin.sampled() && data.has_ties() {
                (0..samples.len()).map(|i| data.occurrence(origin.at(i))).collect()
            } else {
                Vec::new()
            };
            had_data |= samples.is_empty() && plot.linked() && data.extent().is_some();
            let fill = layer.fill(slot, cx);
            let edges = domain.and_then(|d| {
                if layer.prices.is_some() || !matches!(layer.kind, Kind::Line | Kind::Area) {
                    return None;
                }
                let range = data.range(Some(d));
                let at = |index| data.row(index);
                Edges::new(
                    d,
                    [
                        range.start.checked_sub(2).and_then(at),
                        range.start.checked_sub(1).and_then(at),
                        at(range.end),
                        at(range.end + 1),
                    ],
                    !range.is_empty(),
                    logarithmic,
                    layer.curve,
                )
            });
            projected.push(Projected {
                edges,
                layer,
                slot,
                fill,
                samples,
                origin,
                ordinals,
                stack: Vec::new(),
                prices,
            });
        }
        if domain.is_some() {
            for secondary in [false, true] {
                Edges::stack(
                    projected
                        .iter_mut()
                        .filter(|p| p.layer.stacked && p.layer.secondary == secondary)
                        .filter_map(|p| p.edges.as_deref_mut()),
                );
            }
        }
        let mut rows = timeline(&projected);
        if projected.len() > 1
            && projected
                .iter()
                .any(|p| p.origin.sampled() && (p.layer.stacked || plot.total.is_some()))
        {
            // A missing sample and a sample skipped by decimation have distinct meanings.
            add_stack_extrema(&projected, domain, &mut rows, cx);
            for p in &mut projected {
                if p.origin.sampled() && (p.layer.stacked || plot.total.is_some()) {
                    p.align(&rows, log && !p.layer.secondary, cx);
                }
            }
        }
        let rows = Rc::new(rows);
        plot.len = rows.len();
        plot.extra().x = Some(rows.iter().map(|r| r.0).collect());
        plot.extra().sparse_labels = rows.len() > 128 || !plot.x_axis;
        let mut keyed = std::collections::HashMap::new();
        if plot.interaction.enabled || plot.options.animated() {
            let selected = plot.options.selected_id();
            let mut row_ids = Vec::new();
            for p in &projected {
                let data = p.layer.data.0.read(cx);
                if !data.keyed() {
                    continue;
                }
                if row_ids.is_empty() {
                    row_ids.resize(rows.len(), None);
                }
                for (local, coord) in p.timeline().enumerate() {
                    let Some(id) = data.id(p.origin.at(local)) else {
                        continue;
                    };
                    let row = if p.samples.len() == rows.len() {
                        local
                    } else {
                        rows.binary_search_by(|r| compare(r, &coord)).unwrap()
                    };
                    if keys.is_some() || plot.options.selection() {
                        keyed.insert((row, p.slot), id.clone());
                    }
                    if row_ids[row].is_none() || Some(id) == selected {
                        row_ids[row] = Some(id.clone());
                    }
                }
            }
            if row_ids.is_empty() && keys.is_none() && !plot.options.selection() && !plot.options.animated() {
                // Only keyboard navigation needs identities on a plain timeline.
                // Generate the four reachable destinations on demand.
                plot.options.edit().timeline = Some(rows.clone());
            } else {
                plot.row_ids = rows
                    .iter()
                    .enumerate()
                    .map(|(i, &(x, k))| {
                        if let Some(id) = row_ids.get_mut(i).and_then(Option::take) {
                            return id;
                        }
                        coordinate_id((x, k))
                    })
                    .collect();
            }
        }
        let mut bar_stacks = [false; 2];
        let bars = projected
            .iter()
            .filter(|p| {
                p.layer.kind == Kind::Bar
                    && !p.layer.target
                    && (!p.layer.stacked || !std::mem::replace(&mut bar_stacks[usize::from(p.layer.secondary)], true))
            })
            .count();
        plot.coordinates(bars > 0 || projected.iter().any(|p| p.layer.prices.is_some()));
        if let Some(id) = &plot.id
            && plot.options.animated()
        {
            for p in &mut projected {
                let mut values: Vec<_> = p.samples.iter().map(|p| p.1).collect();
                let ids: Vec<_> = p
                    .timeline()
                    .enumerate()
                    .map(|(i, key)| {
                        p.layer.data.point_id(p.origin.at(i), cx).cloned().unwrap_or_else(|| {
                            plot.row_ids[rows.binary_search_by(|r| compare(r, &key)).unwrap()].clone()
                        })
                    })
                    .collect();
                super::super::update::animate(id, (p.layer.id(), "layer"), &mut values, &ids, window, cx);
                if !p.prices.is_empty() {
                    let fields: [fn(&mut Candle) -> &mut f64; 3] = [|c| &mut c.open, |c| &mut c.high, |c| &mut c.low];
                    for (n, field) in fields.into_iter().enumerate() {
                        let mut column: Vec<_> = p.prices.iter_mut().map(|c| *field(c)).collect();
                        super::super::update::animate(
                            id,
                            (p.layer.id(), format!("field-{n}")),
                            &mut column,
                            &ids,
                            window,
                            cx,
                        );
                        for (candle, v) in p.prices.iter_mut().zip(column) {
                            *field(candle) = v;
                        }
                    }
                    for (candle, v) in p.prices.iter_mut().zip(&values) {
                        candle.close = *v;
                    }
                }
                for (point, y) in p.samples.iter_mut().zip(values) {
                    point.1 = y;
                }
            }
        }
        let mut totals: [Vec<[f64; 2]>; 4] = Default::default();
        for p in projected.iter_mut().filter(|p| p.layer.stacked) {
            let group = p.stack_group();
            let totals = &mut totals[group];
            totals.resize(rows.len(), [0., 0.]);
            let mut stack = vec![(0., f64::NAN); rows.len()];
            for (local, (coord, &(_, value))) in p.timeline().zip(&p.samples).enumerate() {
                if value.is_finite() {
                    let i = if rows.len() == p.samples.len() {
                        local
                    } else {
                        rows.binary_search_by(|r| compare(r, &coord)).unwrap()
                    };
                    let acc = &mut totals[i][usize::from(value < 0.)];
                    stack[i] = (*acc, *acc + value);
                    *acc += value;
                }
            }
            p.stack = stack;
        }
        let range = |secondary: bool| {
            extent(
                projected
                    .iter()
                    .filter(|p| p.layer.secondary == secondary)
                    .flat_map(|p| {
                        p.samples
                            .iter()
                            .filter(|_| p.stack.is_empty() && p.prices.is_empty())
                            .map(|r| r.1)
                            .chain(p.stack.iter().map(|s| s.1))
                            .chain(p.prices.iter().flat_map(Candle::values))
                            .chain(Edges::values(&p.edges))
                    }),
            )
        };
        let secondary = range(true).map(|(lo, hi)| {
            let ticks = plot.ticks;
            let extra = plot.extra();
            let axis = match extra.secondary_domain {
                Some((a, b)) => ValueAxis::exact(a, b, ticks),
                None => ValueAxis::fit(lo.min(origins.zero(true)), hi.max(origins.zero(true)), ticks),
            };
            let base = origins.zero(true).clamp(axis.min, axis.max);
            extra.bar_ranges[1] = (lo.min(base), hi.max(base));
            extra.secondary = Some(axis);
            axis
        });
        let candles_only = projected
            .iter()
            .filter(|p| !p.layer.secondary)
            .all(|p| p.layer.prices.is_some());
        let reach = range(false)
            .map(|(a, b)| {
                if log || candles_only {
                    (a, b)
                } else {
                    let base = plot
                        .domain
                        .filter(|(a, b)| a < b)
                        .map_or_else(|| origins.zero(false), |(a, b)| origins.zero(false).clamp(a, b));
                    (a.min(base), b.max(base))
                }
            })
            .or_else(|| secondary.map(|_| if log { (1., 10.) } else { (0., 1.) }));
        plot.extra().inspectable = projected.iter().all(|p| p.layer.custom.is_none());
        let keyed = Rc::new(keyed);
        if plot.options.selection() && !keyed.is_empty() {
            plot.options.edit().mark.as_mut().unwrap().points = Some(keyed.clone());
        }
        if let Some(keys) = keys {
            let previous = plot.activate.take();
            let timeline = rows.clone();
            plot.activate = Some(Box::new(move |item, w, cx| {
                let mut item = item.clone();
                item.series_id = item.series.and_then(|i| keys.get(i).cloned());
                let point_id = match item.series {
                    Some(slot) => keyed.get(&(item.index, slot)).cloned(),
                    None => item
                        .row_id
                        .clone()
                        .filter(|id| (0..keys.len()).any(|slot| keyed.get(&(item.index, slot)) == Some(id))),
                };
                if let Some(id) = &point_id {
                    item.row_id = Some(id.clone());
                }
                if let Some(action) = &marks.point
                    && let Some(&(x, occurrence)) = timeline.get(item.index)
                {
                    action(
                        &ChartPoint {
                            x,
                            occurrence,
                            series_id: item.series_id.clone(),
                            point_id,
                        },
                        w,
                        cx,
                    );
                }
                if let Some(f) = &previous {
                    f(&item, w, cx);
                }
            }));
        }
        plot.render(reach, had_data, window, cx, |options, axis, active, cx| {
            let mut layers = Vec::with_capacity(projected.len());
            if let Some(inspect) = options.extra().inspection.as_mut() {
                inspect.timeline = rows.clone();
            }
            let mut details = active.map(|_| Vec::new());
            let mut offset = 0;
            let mut stacks: [Option<usize>; 2] = [None, None];
            let mut total = ChartNumber::Float(0.);
            for mut p in projected {
                let slot = p.slot;
                let is_secondary = p.layer.secondary;
                let scale = secondary.filter(|_| is_secondary).unwrap_or(axis);
                let mut spans = p.spans(&rows, origins.zero(is_secondary).clamp(scale.min, scale.max));
                let fill = p.fill;
                let stroke = p.layer.style.stroke;
                if active.is_some() || options.extra().inspection.is_some() {
                    let info = inspection::Readout {
                        name: p.layer.style.name.clone(),
                        mark: if p.layer.target {
                            Swatch::Target(fill.background)
                        } else {
                            Swatch::Fill(fill)
                        },
                        format: if is_secondary {
                            options.extra().secondary_format.clone()
                        } else {
                            options.format.clone()
                        },
                        origin: options
                            .source()
                            .and_then(|s| if is_secondary { s.origins.secondary } else { s.origins.y }),
                        included: !p.layer.target && p.layer.average.is_none(),
                    };
                    if let (Some(list), Some(i)) = (&mut details, active.and_then(|i| spans.local(i))) {
                        let key = Some((p.layer.id(), p.layer.data.point_id(p.origin.at(i), cx).cloned()));
                        info.append(list, &mut total, spans.at(i).1, p.prices.get(i), key);
                    } else if let Some(inspect) = options.extra().inspection.as_mut() {
                        let line = p.layer.kind != Kind::Bar && p.layer.prices.is_none();
                        inspect.columns.push(inspection::Column {
                            indices: match &spans {
                                Spans::Indexed(s) => s.rows.clone(),
                                _ => vec![],
                            },
                            samples: std::mem::take(&mut p.samples),
                            prices: p.prices.clone(),
                            tops: if line {
                                p.stack.iter().map(|p| p.1).collect()
                            } else {
                                vec![]
                            },
                            info,
                            dot: line.then(|| stroke.map_or(fill.background, |s| s.color)),
                            axis: scale,
                            log: log && !is_secondary,
                        });
                    }
                }
                let name = p.layer.style.name;
                let map = |v: f64| {
                    if !is_secondary || !v.is_finite() {
                        return v;
                    }
                    let f = f64::from(scale.fraction(v));
                    if log {
                        (axis.min.ln() + f * (axis.max.ln() - axis.min.ln())).exp()
                    } else {
                        axis.min + f * (axis.max - axis.min)
                    }
                };
                if !p.stack.is_empty() {
                    spans = Spans::Stacked(p.stack);
                }
                if p.layer.prices.is_some() {
                    let mut prices = vec![Candle::EMPTY; rows.len()];
                    for (i, c) in p.prices.iter().enumerate() {
                        prices[spans.row(i)] = Candle {
                            open: map(c.open),
                            high: map(c.high),
                            low: map(c.low),
                            close: map(c.close),
                        };
                    }
                    let trend = TrendColors {
                        rising: p.layer.style.fill.map_or(cx.theme().success, |f| f.background),
                        falling: stroke.map_or(cx.theme().destructive, |s| s.color),
                    };
                    layers.push(LayerMark::Candles { prices, trend, slot });
                } else if let Some(shape) = p.layer.custom {
                    layers.push(LayerMark::Custom(Box::new(custom::Custom {
                        shape,
                        samples: p.samples,
                        data: p.layer.data,
                        stroke,
                        series_id: p.layer.style.id.map(|id| *id).unwrap_or_else(|| name.into()),
                        origin: p.origin,
                        spans,
                        slot,
                        secondary: is_secondary,
                        fill,
                    })));
                } else if p.layer.kind == Kind::Bar {
                    let mut spacing = 1f32;
                    if let Some(coords) = options.extras.as_ref().and_then(|e| e.coords.as_ref()) {
                        for i in 1..spans.len() {
                            let step = coords.points[spans.row(i)] - coords.points[spans.row(i - 1)];
                            if step > 0. {
                                spacing = spacing.min(step);
                            }
                        }
                    }
                    let secondary = if !is_secondary || p.layer.target {
                        SecondaryBars::None
                    } else if options.extras.as_ref().is_some_and(|e| e.bar_fill.is_some()) {
                        SecondaryBars::Geometry(spans.iter().collect())
                    } else if options.value_labels {
                        SecondaryBars::Labels(spans.iter().map(|s| s.1).collect())
                    } else {
                        SecondaryBars::None
                    };
                    if is_secondary {
                        match &mut spans {
                            Spans::Plain { baseline, values } => {
                                *baseline = map(*baseline);
                                values.iter_mut().for_each(|v| *v = map(*v));
                            }
                            Spans::Indexed(s) => {
                                s.baseline = map(s.baseline);
                                s.values.iter_mut().for_each(|v| *v = map(*v));
                            }
                            Spans::Stacked(stack) => {
                                for (a, b) in stack {
                                    *a = map(*a);
                                    *b = map(*b);
                                }
                            }
                        }
                    }
                    if p.layer.target {
                        layers.push(LayerMark::Target {
                            spans,
                            slot,
                            spacing,
                            color: fill.background,
                        });
                        continue;
                    }
                    let series = vec![BarSeries {
                        secondary,
                        slot,
                        stroke,
                        spans,
                        key: SeriesKey::Uniform(name, fill),
                    }];
                    if p.layer.stacked {
                        let group = &mut stacks[usize::from(is_secondary)];
                        if let Some(i) = *group
                            && let LayerMark::Bars {
                                bars, spacing: step, ..
                            } = &mut layers[i]
                        {
                            bars.series.extend(series);
                            *step = step.min(spacing);
                            continue;
                        }
                        *group = Some(layers.len());
                    }
                    let group = Bars {
                        series,
                        overlays: None,
                        stacked: p.layer.stacked,
                        targets: None,
                        auto_legend: false,
                    };
                    layers.push(LayerMark::Bars {
                        bars: group,
                        offset,
                        slots: bars,
                        spacing,
                    });
                    offset += 1;
                } else {
                    let line = Line {
                        edges: p.edges,
                        slot,
                        fill,
                        stroke,
                        secondary: is_secondary,
                        overlay: false,
                        spans,
                        color: stroke.map_or(fill.background, |s| s.color),
                    };
                    layers.push(LayerMark::Lines(Lines {
                        series: vec![line],
                        curve: p.layer.curve,
                        area: p.layer.kind == Kind::Area,
                        scatter: p.layer.kind == Kind::Scatter,
                        dots: p.layer.dots,
                    }));
                }
            }
            if let (Some((name, _)), Some(list)) = (&options.total, &mut details)
                && !list.is_empty()
                && total.into_chart_value().is_finite()
            {
                list.push(ChartTooltipRow {
                    name: name.clone(),
                    value: total.into_chart_value(),
                    formatted: options.format_total(total),
                    mark: None,
                    series_id: None,
                    point_id: None,
                    value_color: None,
                });
            }
            options.add_rules(&mut details, false, &mut Vec::new());
            (Marks::Layers(layers), details, legend)
        })
    }
}
