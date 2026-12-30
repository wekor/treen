//! Prepare and lay out charts drawn over a category axis and a value axis: bars,
//! lines, areas and candlesticks. Axis labels are shaped and painted by the plot itself, so
//! their measured width sets the gutter in the same frame.

mod custom;
mod edges;
pub use custom::{Plot, Scale, Shape};
use edges::Edges;
mod layers;
mod paint;
mod precision;
pub(super) use paint::trace;
pub(super) use precision::Input;
mod spatial;
use layers::LayerMark;
pub(super) use layers::coordinate_id;
pub use layers::{ChartLayer, ChartLayerError, ChartPoint, LayerChart};
mod inspection;
mod link;
pub(super) use inspection::Inspection;
mod scales;
use super::{ChartNumber, ChartSeries, ChartStroke, ChartValue};
pub(super) use link::{Guide, Link};
pub(super) use scales::Rule;
use scales::{Extras, reorder};
#[cfg(test)]
mod tests;

use std::{collections::HashSet, rc::Rc, sync::Arc};

use gpui::*;
use treen_base::chart::{CategoryAxis, ValueAxis, extent, stack};

use super::parts::{
    CURSOR_DOT_RADIUS, ChartTooltipRow, Format, LabelWidths, Labels, Shaper, Swatch, TooltipAnchor, active_details,
    legend, palette, place_tooltip, plain,
};
use super::{ChartFill, ChartTooltipPosition};
use crate::{ActiveTheme as _, tr};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Bar,
    Line,
    Area,
    Scatter,
}

/// Interpolation used by a chart path.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Curve {
    /// Monotone cubic segments.
    #[default]
    Smooth,
    /// Straight segments.
    Linear,
    /// Horizontal steps.
    Step,
}

struct Overlay {
    edges: Option<Box<Edges>>,
    style: ChartSeries,
    values: Vec<f64>,
    secondary: bool,
    periods: Option<usize>,
}

pub(super) fn averages(len: usize, periods: usize, value: impl Fn(usize) -> f64) -> impl Iterator<Item = f64> {
    let mut sum = 0.;
    let mut valid = 0;
    (0..len).map(move |i| {
        let y = value(i);
        if periods <= 1 {
            return y;
        }
        if i >= periods {
            let old = value(i - periods);
            if old.is_finite() {
                sum -= old / periods as f64;
                valid -= 1;
            }
        }
        if y.is_finite() {
            sum += y / periods as f64;
            valid += 1;
        }
        if valid == periods { sum } else { f64::NAN }
    })
}

fn average(values: &mut Vec<f64>, periods: usize) {
    if periods > 1 {
        *values = averages(values.len(), periods, |i| values[i]).collect();
    }
}

struct Series {
    edges: Option<Box<Edges>>,
    id: Option<Box<ElementId>>,
    stroke: Option<ChartStroke>,
    slot: usize,
    values: Vec<f64>,
    key: SeriesKey<Option<ChartFill>>,
}

/// A uniform series needs no per-row allocation. Palette colors are resolved at render time.
enum SeriesKey<F> {
    Uniform(SharedString, F),
    ByRow(Vec<(SharedString, ChartFill)>),
}

impl SeriesKey<Option<ChartFill>> {
    fn resolve(self, index: usize, cx: &App) -> SeriesKey<ChartFill> {
        match self {
            Self::Uniform(name, fill) => SeriesKey::Uniform(name, fill.unwrap_or_else(|| palette(index, cx).into())),
            Self::ByRow(keys) => SeriesKey::ByRow(keys),
        }
    }
}

impl SeriesKey<ChartFill> {
    fn at(&self, index: usize) -> (&SharedString, ChartFill) {
        match self {
            Self::Uniform(name, fill) => (name, *fill),
            Self::ByRow(keys) => (&keys[index].0, keys[index].1),
        }
    }
}

struct Targets {
    name: SharedString,
    values: Vec<f64>,
    color: Hsla,
}

pub(super) enum TickSelection {
    Count(usize),
    Indices(Vec<usize>),
}

/// Common category labels, axis options and interaction for Cartesian charts.
pub(super) struct AxisOptions {
    precision: Option<Box<precision::Precision>>,
    extras: Option<Box<Extras>>,
    id: Option<ElementId>,
    len: usize,
    pub(super) name: Option<SharedString>,
    pub(super) activate: Option<super::Activate>,
    pub(super) labels: Vec<SharedString>,
    pub(super) row_ids: Vec<ElementId>,
    pub(super) grid: bool,
    pub(super) category_axis: Axis,
    pub(super) references: Vec<f64>,
    pub(super) x_axis: bool,
    pub(super) y_axis: bool,
    pub(super) options: super::common::Features,
    pub(super) interaction: super::common::Interaction,
    pub(super) appear: bool,
    pub(super) domain: Option<(f64, f64)>,
    pub(super) ticks: usize,
    pub(super) x_ticks: Option<TickSelection>,
    pub(super) keep_last: bool,
    pub(super) tick_values: Option<Vec<f64>>,
    pub(super) tick_step: Option<f64>,
    pub(super) tick_format: Option<Format>,
    pub(super) titles: Vec<SharedString>,
    pub(super) total: Option<(SharedString, Option<Vec<f64>>)>,
    pub(super) tooltip_position: ChartTooltipPosition,
    pub(super) value_labels: bool,
    pub(super) max_bar_width: Option<Pixels>,
    pub(super) bar_corners: Option<Corners<Pixels>>,
    pub(super) min_length: Pixels,
    pub(super) format: Option<Format>,
    pub(super) tooltip: Option<super::parts::TooltipContent>,
    pub(super) style: StyleRefinement,
}

pub(super) struct SeriesSet {
    overlays: Vec<Overlay>,
    kind: Kind,
    series: Vec<Series>,
    pub(super) target: Option<(SharedString, Vec<f64>)>,
    pub(super) target_color: Option<Hsla>,
    pub(super) curve: Curve,
    pub(super) stacked: bool,
    pub(super) dots: bool,
    pub(super) legend: Option<bool>,
    pub(super) controls: super::legend::Controls,
    pub(super) legend_layout: super::parts::LegendLayout,
}

#[derive(Clone, Copy)]
pub(super) struct Candle {
    pub(super) open: f64,
    pub(super) high: f64,
    pub(super) low: f64,
    pub(super) close: f64,
}

impl Candle {
    const EMPTY: Self = Self {
        open: f64::NAN,
        high: f64::NAN,
        low: f64::NAN,
        close: f64::NAN,
    };

    fn values(&self) -> impl Iterator<Item = f64> {
        [self.open, self.high, self.low, self.close].into_iter()
    }

    fn is_complete(&self) -> bool {
        self.values().all(f64::is_finite)
    }

    /// Merge consecutive periods in one physical pixel, skipping missing prices.
    fn aggregate(rows: &[Self]) -> Option<Self> {
        let mut periods = rows.iter().filter(|candle| candle.is_complete());
        let mut result = *periods.next()?;
        for period in periods {
            result.high = result.high.max(period.high);
            result.low = result.low.min(period.low);
            result.close = period.close;
        }
        Some(result)
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct TrendColors<C> {
    pub(super) rising: C,
    pub(super) falling: C,
}

pub(super) struct Candles {
    pub(super) prices: Vec<Candle>,
    pub(super) trend: TrendColors<Option<Hsla>>,
}

/// A plain series already owns its values. Only a stack needs a baseline per row.
enum Spans {
    Plain { baseline: f64, values: Vec<f64> },
    Stacked(Vec<(f64, f64)>),
    Indexed(Box<Indexed>),
}

// Only a sparse layer needs to map local points onto the shared timeline.
struct Indexed {
    baseline: f64,
    values: Vec<f64>,
    rows: Vec<usize>,
    hash: u64,
}

impl Spans {
    fn row(&self, i: usize) -> usize {
        match self {
            Self::Indexed(s) => s.rows[i],
            _ => i,
        }
    }

    fn local(&self, row: usize) -> Option<usize> {
        match self {
            Self::Indexed(s) => s.rows.binary_search(&row).ok(),
            _ => (row < self.len()).then_some(row),
        }
    }

    fn row_hash(&self) -> Option<u64> {
        match self {
            Self::Indexed(s) => Some(s.hash),
            _ => None,
        }
    }

    fn len(&self) -> usize {
        match self {
            Self::Plain { values, .. } => values.len(),
            Self::Stacked(spans) => spans.len(),
            Self::Indexed(s) => s.rows.len(),
        }
    }

    fn at(&self, index: usize) -> (f64, f64) {
        match self {
            Self::Plain { baseline, values } => (*baseline, values[index]),
            Self::Stacked(spans) => spans[index],
            Self::Indexed(s) => (s.baseline, s.values[index]),
        }
    }

    fn iter(&self) -> impl Iterator<Item = (f64, f64)> + '_ {
        (0..self.len()).map(|index| self.at(index))
    }
}

enum Marks {
    Layers(Vec<LayerMark>),
    Bars(Bars),
    Lines(Lines),
    Candles {
        prices: Vec<Candle>,
        trend: TrendColors<Hsla>,
    },
}

// Only secondary bars need a copy before their values are projected onto the primary axis.
enum SecondaryBars {
    None,
    Labels(Box<[f64]>),
    Geometry(Box<[(f64, f64)]>),
}

struct BarSeries {
    secondary: SecondaryBars,
    slot: usize,
    stroke: Option<ChartStroke>,
    spans: Spans,
    key: SeriesKey<ChartFill>,
}

struct Bars {
    overlays: Option<Box<Lines>>,
    series: Vec<BarSeries>,
    stacked: bool,
    targets: Option<Targets>,
    auto_legend: bool,
}

impl Bars {
    /// Stop as soon as even the swatches alone would exceed the available space.
    fn entries(&self, limit: usize) -> Option<Vec<(SharedString, Swatch)>> {
        let mut entries = Vec::new();
        let mut add = |name: &SharedString, swatch| {
            if entries.len() >= limit {
                return None;
            }
            entries.push((name.clone(), swatch));
            Some(())
        };
        for BarSeries { key, spans, .. } in &self.series {
            match key {
                SeriesKey::Uniform(name, fill) => add(name, Swatch::Fill(*fill))?,
                SeriesKey::ByRow(keys) => {
                    let mut seen = HashSet::new();
                    for (key, (_, to)) in keys.iter().zip(spans.iter()) {
                        if to.is_finite() && seen.insert(key) {
                            add(&key.0, Swatch::Fill(key.1))?;
                        }
                    }
                }
            }
        }
        if let Some(target) = &self.targets
            && !target.name.is_empty()
        {
            add(&target.name, Swatch::Target(target.color))?;
        }
        Some(entries)
    }
}

struct Line {
    edges: Option<Box<Edges>>,
    fill: ChartFill,
    stroke: Option<ChartStroke>,
    secondary: bool,
    overlay: bool,
    slot: usize,
    spans: Spans,
    color: Hsla,
}

struct Lines {
    scatter: bool,
    series: Vec<Line>,
    curve: Curve,
    area: bool,
    dots: bool,
}

impl SeriesSet {
    pub(super) fn new(kind: Kind) -> Self {
        Self {
            kind,
            overlays: Vec::new(),
            series: Vec::new(),
            target: None,
            target_color: None,
            curve: Curve::default(),
            stacked: false,
            dots: false,
            legend: None,
            controls: Default::default(),
            legend_layout: Default::default(),
        }
    }

    pub(super) fn styled(&mut self, style: ChartSeries, values: Vec<f64>) {
        let fill = style
            .fill
            .or_else(|| style.stroke.filter(|_| self.kind != Kind::Bar).map(|s| s.color.into()));
        self.series.push(Series {
            edges: None,
            id: style.id,
            slot: self.series.len(),
            stroke: style.stroke,
            values,
            key: SeriesKey::Uniform(style.name, fill),
        });
    }

    pub(super) fn overlay(&mut self, style: ChartSeries, values: Vec<f64>, secondary: bool, periods: Option<usize>) {
        self.overlays.push(Overlay {
            edges: None,
            style,
            values,
            secondary,
            periods,
        });
    }

    pub(super) fn push(&mut self, name: SharedString, color: Option<Hsla>, values: Vec<f64>) {
        self.push_filled(name, color.map(ChartFill::solid), values);
    }

    pub(super) fn push_filled(&mut self, name: SharedString, fill: Option<ChartFill>, values: Vec<f64>) {
        self.series.push(Series {
            edges: None,
            id: None,
            slot: self.series.len(),
            stroke: None,
            values,
            key: SeriesKey::Uniform(name, fill),
        });
    }

    pub(super) fn push_rows(&mut self, keys: Vec<(SharedString, ChartFill)>, values: Vec<f64>) {
        self.series.push(Series {
            edges: None,
            id: None,
            slot: self.series.len(),
            stroke: None,
            values,
            key: SeriesKey::ByRow(keys),
        });
    }

    fn stacked_spans(&self) -> Vec<Vec<(f64, f64)>> {
        let mut spans = stack(&self.series.iter().map(|s| s.values.as_slice()).collect::<Vec<_>>());
        // The stack uses zeroes for missing values. Keep the gap distinct from a
        // real zero for range calculation, keyboard focus and area path breaks.
        for (series, spans) in self.series.iter().zip(&mut spans) {
            for (&value, (_, to)) in series.values.iter().zip(spans) {
                if !value.is_finite() {
                    *to = f64::NAN;
                }
            }
        }
        spans
    }

    fn controlled_legend(
        &mut self,
        plot: &mut AxisOptions,
        window: &mut Window,
        cx: &mut App,
    ) -> super::legend::Prepared {
        let mut entries = Vec::new();
        let mut per_row = std::collections::HashMap::new();
        let mut slots = Vec::new();
        for series in &self.series {
            match &series.key {
                SeriesKey::Uniform(name, fill) => {
                    slots.push(Some(entries.len()));
                    entries.push((
                        series.id.as_deref().cloned(),
                        name.clone(),
                        Swatch::Fill(fill.unwrap_or_else(|| palette(series.slot, cx).into())),
                    ));
                }
                SeriesKey::ByRow(keys) => {
                    slots.push(None);
                    for (key, value) in keys.iter().zip(&series.values) {
                        if value.is_finite() {
                            per_row.entry(key.clone()).or_insert_with(|| {
                                entries.push((None, key.0.clone(), Swatch::Fill(key.1)));
                                entries.len() - 1
                            });
                        }
                    }
                }
            }
        }
        let target = entries.len();
        if let Some((name, _)) = &self.target
            && !name.is_empty()
        {
            entries.push((
                None,
                name.clone(),
                Swatch::Target(self.target_color.unwrap_or(cx.theme().foreground)),
            ));
        }
        let lines = entries.len();
        for (i, overlay) in self.overlays.iter_mut().enumerate() {
            let style = &mut overlay.style;
            let color = style
                .stroke
                .map(|s| s.color)
                .or(style.fill.map(|f| f.background))
                .unwrap_or_else(|| palette(self.series.len() + i, cx));
            style.fill = Some(color.into());
            entries.push((
                style.id.as_deref().cloned(),
                style.name.clone(),
                Swatch::Fill(color.into()),
            ));
        }
        let rules = entries.len();
        for rule in plot.extras.iter().flat_map(|extra| &extra.rules) {
            entries.push((
                None,
                rule.name.clone(),
                if rule.high.is_some() {
                    Swatch::Fill(rule.color.into())
                } else {
                    Swatch::Target(rule.color)
                },
            ));
        }
        let prepared = self.controls.prepare(
            plot.id.as_ref(),
            self.legend_layout,
            self.legend != Some(false),
            entries,
            window,
            cx,
        );
        if target != lines && !prepared.visible(target) {
            self.target = None;
        }
        let mut index = lines;
        self.overlays.retain(|_| {
            index += 1;
            prepared.visible(index - 1)
        });
        if let Some(extra) = &mut plot.extras {
            index = rules;
            extra.rules.retain(|_| {
                index += 1;
                prepared.visible(index - 1)
            });
        }
        self.series.retain_mut(|series| {
            if let Some(index) = slots[series.slot] {
                return prepared.visible(index);
            }
            if let SeriesKey::ByRow(keys) = &series.key {
                for (v, key) in series.values.iter_mut().zip(keys) {
                    if per_row.get(key).is_some_and(|&i| !prepared.visible(i)) {
                        *v = f64::NAN;
                    }
                }
            }
            true
        });
        prepared
    }

    pub(super) fn render(mut self, mut plot: AxisOptions, window: &mut Window, cx: &mut App) -> AnyElement {
        if let Some(precise) = plot.precision.take() {
            precise.prepare_series(&mut plot, &mut self);
        }
        let keyed = plot.id.is_some()
            && (self.series.iter().any(|s| s.id.is_some()) || self.overlays.iter().any(|s| s.style.id.is_some()));
        if (plot.options.animated() || self.controls.enabled() || plot.linked() || keyed)
            && let Some(id) = &mut plot.id
        {
            plot.options.reserve(id, plot.interaction, window, cx);
        }
        if let Some(state) = plot.options.placeholder(plot.id.as_ref(), false, &plot.style, cx) {
            return state;
        }
        if plot.options.selection() {
            plot.options.edit().mark.get_or_insert_with(Default::default).series = self
                .series
                .iter()
                .map(|s| s.id.as_deref().cloned())
                .chain(self.overlays.iter().map(|s| s.style.id.as_deref().cloned()))
                .collect();
        }
        if keyed && let Some(handler) = plot.activate.take() {
            let keys: Vec<_> = self
                .series
                .iter()
                .map(|s| s.id.as_deref().cloned())
                .chain(self.overlays.iter().map(|s| s.style.id.as_deref().cloned()))
                .collect();
            plot.activate = Some(Box::new(move |item, w, cx| {
                let mut item = item.clone();
                item.series_id = item.series.and_then(|i| keys.get(i)?.clone());
                handler(&item, w, cx)
            }));
        }
        if keyed && let Some(id) = &plot.id {
            let main = self.series.iter_mut().map(|s| {
                (
                    s.id.as_deref(),
                    match &mut s.key {
                        SeriesKey::Uniform(_, fill) => Some(fill),
                        SeriesKey::ByRow(_) => None,
                    },
                )
            });
            let overlays = self.overlays.iter_mut().map(|s| {
                (
                    s.style.id.as_deref(),
                    s.style.stroke.is_none().then_some(&mut s.style.fill),
                )
            });
            super::legend::assign_colors(id, main.chain(overlays), window, cx);
        }
        let log = plot.log();
        let linked_rows = plot.len > 0 && plot.linked();
        plot.bind_viewport(cx);
        self.collect_edges(&plot);
        if let Some(order) = plot.coordinates(self.kind == Kind::Bar) {
            for series in &mut self.series {
                reorder(&mut series.values, order);
                if let SeriesKey::ByRow(keys) = &mut series.key {
                    reorder(keys, order);
                }
            }
            for line in &mut self.overlays {
                reorder(&mut line.values, order);
            }
            if let Some((_, values)) = &mut self.target {
                reorder(values, order);
            }
        }
        for line in &mut self.overlays {
            if let Some(periods) = line.periods {
                average(&mut line.values, periods);
            }
        }
        if log {
            for values in self
                .series
                .iter_mut()
                .map(|s| &mut s.values)
                .chain(self.overlays.iter_mut().filter(|s| !s.secondary).map(|s| &mut s.values))
                .chain(self.target.iter_mut().map(|(_, values)| values))
            {
                for v in values {
                    if *v <= 0. {
                        *v = f64::NAN;
                    }
                }
            }
        }
        if let Some(id) = &plot.id
            && plot.options.animated()
        {
            for (i, s) in self.overlays.iter_mut().enumerate() {
                super::update::animate(
                    id,
                    super::update::channel("overlay", i, s.style.id.as_deref()),
                    &mut s.values,
                    &plot.row_ids,
                    window,
                    cx,
                );
            }
            for (i, s) in self.series.iter_mut().enumerate() {
                super::update::animate(
                    id,
                    super::update::channel("series", i, s.id.as_deref()),
                    &mut s.values,
                    &plot.row_ids,
                    window,
                    cx,
                );
            }
            if let Some((_, values)) = &mut self.target {
                super::update::animate(id, "target", values, &plot.row_ids, window, cx);
            }
        }
        let original_count = self.series.len();
        let had_data = (linked_rows && plot.len == 0)
            || self.controls.enabled()
                && (self.series.iter().any(|s| s.values.iter().any(|v| v.is_finite()))
                    || self.overlays.iter().any(|s| s.values.iter().any(|v| v.is_finite())));
        let prepared = self
            .controls
            .enabled()
            .then(|| self.controlled_legend(&mut plot, window, cx));
        let has_rules = plot.extras.as_ref().is_some_and(|e| !e.rules.is_empty());
        let legend_visible = prepared.is_none()
            && self
                .legend
                .unwrap_or(has_rules || !self.overlays.is_empty() || original_count > 1);
        if self.stacked {
            Edges::stack(self.series.iter_mut().filter_map(|s| s.edges.as_deref_mut()));
        }
        let mut stacks = self.stacked.then(|| self.stacked_spans());
        let targets = self.target.and_then(|(name, values)| {
            values.iter().any(|v| v.is_finite()).then(|| Targets {
                name,
                values,
                color: self.target_color.unwrap_or(cx.theme().foreground),
            })
        });
        let secondary = extent(
            self.overlays
                .iter()
                .filter(|s| s.secondary)
                .flat_map(|s| s.values.iter().copied().chain(Edges::values(&s.edges))),
        );
        if let Some((low, high)) = secondary {
            let ticks = plot.ticks;
            let extra = plot.extra();
            extra.secondary = Some(match extra.secondary_domain {
                Some((a, b)) => ValueAxis::exact(a, b, ticks),
                None => ValueAxis::fit(low, high, ticks),
            });
        }
        let ticks = targets
            .iter()
            .flat_map(|target| target.values.iter().copied())
            .chain(
                self.overlays
                    .iter()
                    .filter(|s| !s.secondary)
                    .flat_map(|s| s.values.iter().copied().chain(Edges::values(&s.edges))),
            )
            .chain(self.series.iter().flat_map(|s| Edges::values(&s.edges)));
        let reach = match &stacks {
            Some(spans) => extent(spans.iter().flatten().map(|span| span.1).chain(ticks)),
            None => extent(self.series.iter().flat_map(|s| s.values.iter().copied()).chain(ticks)),
        };
        let reach = if log {
            // With an automatic domain a bar exactly at a decade still needs room above the baseline.
            reach.map(|(low, high)| {
                if self.kind == Kind::Bar && low.log10().fract() == 0. && low / 10. > 0. {
                    (low / 10., high)
                } else {
                    (low, high)
                }
            })
        } else {
            reach.map(|(low, high)| (low.min(0.), high.max(0.)))
        }
        .or_else(|| secondary.map(|_| if log { (1., 10.) } else { (0., 1.) }));
        plot.render(reach, had_data, window, cx, |options, axis, active, cx| {
            let mut rows = active.map(|_| Vec::new());
            let mut sum = ChartNumber::Float(0.);
            let count = self.series.len();
            let show_legend = legend_visible;
            let mut entries = Vec::new();
            let mut bars = Vec::with_capacity(if self.kind == Kind::Bar { count } else { 0 });
            let mut lines = Vec::with_capacity(if self.kind == Kind::Bar { 0 } else { count });
            for (i, series) in self.series.into_iter().enumerate() {
                let key = series.key.resolve(series.slot, cx);
                if let (Some(index), Some(rows)) = (active, &mut rows) {
                    let (name, fill) = key.at(index);
                    if series.values[index].is_finite() {
                        if matches!(options.total, Some((_, None))) {
                            sum = sum.plus(options.reading(series.values[index], false));
                        }
                        options.add_row(rows, name, Swatch::Fill(fill), series.values[index]);
                        rows.last_mut().unwrap().series_id = series.id.as_deref().cloned();
                    }
                }
                let spans = match &mut stacks {
                    Some(stacks) => Spans::Stacked(std::mem::take(&mut stacks[i])),
                    None => Spans::Plain {
                        baseline: precision::baseline(options.source(), axis),
                        values: series.values,
                    },
                };
                if self.kind == Kind::Bar {
                    bars.push(BarSeries {
                        secondary: SecondaryBars::None,
                        spans,
                        key,
                        stroke: series.stroke,
                        slot: series.slot,
                    });
                } else if let SeriesKey::Uniform(name, fill) = key {
                    if show_legend {
                        entries.push((name, Swatch::Fill(fill)));
                    }
                    lines.push(Line {
                        edges: series.edges,
                        spans,
                        fill,
                        stroke: series.stroke,
                        secondary: false,
                        overlay: false,
                        slot: series.slot,
                        color: series.stroke.map_or(fill.background, |s| s.color),
                    });
                }
            }
            if let (Some((name, totals)), Some(index), Some(rows)) = (&options.total, active, &mut rows) {
                let total = if let Some(totals) = totals {
                    options.reading(totals[index], false)
                } else {
                    sum
                };
                let value = total.into_chart_value();
                if value.is_finite() && (totals.is_some() || !rows.is_empty()) {
                    rows.push(ChartTooltipRow {
                        point_id: None,
                        series_id: None,
                        value_color: None,
                        name: name.clone(),
                        value,
                        formatted: options.format_total(total),
                        mark: None,
                    });
                }
            }
            if let (Some(target), Some(index), Some(rows)) = (&targets, active, &mut rows)
                && !target.name.is_empty()
            {
                options.add_row(rows, &target.name, Swatch::Target(target.color), target.values[index]);
            }
            for (i, overlay) in self.overlays.into_iter().enumerate() {
                let ChartSeries { name, fill, stroke, id } = overlay.style;
                let slot = original_count + i;
                let color = stroke
                    .map(|s| s.color)
                    .or(fill.map(|f| f.background))
                    .unwrap_or_else(|| palette(slot, cx));
                let swatch = Swatch::Fill(color.into());
                if let (Some(index), Some(rows)) = (active, &mut rows) {
                    let value = overlay.values[index];
                    if value.is_finite() {
                        let formatted = if overlay.secondary {
                            options
                                .extras
                                .as_ref()
                                .and_then(|e| e.secondary_format.as_deref())
                                .unwrap_or(&plain)(value)
                        } else {
                            options.format(value)
                        };
                        rows.push(ChartTooltipRow {
                            point_id: None,
                            series_id: id.as_deref().cloned(),
                            value_color: None,
                            name: name.clone(),
                            value: options.reading(value, overlay.secondary).into_chart_value(),
                            formatted,
                            mark: Some(swatch),
                        });
                    }
                }
                if show_legend {
                    entries.push((name, swatch));
                }
                lines.push(Line {
                    edges: overlay.edges,
                    slot,
                    spans: Spans::Plain {
                        baseline: 0.,
                        values: overlay.values,
                    },
                    fill: color.into(),
                    stroke,
                    color,
                    secondary: overlay.secondary,
                    overlay: true,
                });
            }
            options.add_rules(&mut rows, show_legend, &mut entries);
            let extended = !lines.is_empty() && self.kind == Kind::Bar || has_rules;
            let marks = match self.kind {
                Kind::Bar => {
                    let single = matches!(bars.as_slice(), [bar] if matches!(bar.key, SeriesKey::Uniform(..)));
                    Marks::Bars(Bars {
                        overlays: (!lines.is_empty()).then(|| {
                            Box::new(Lines {
                                series: lines,
                                curve: Curve::Linear,
                                area: false,
                                dots: false,
                                scatter: false,
                            })
                        }),
                        series: bars,
                        stacked: self.stacked,
                        auto_legend: !extended
                            && self.legend.is_none()
                            && (targets.as_ref().is_some_and(|t| !t.name.is_empty()) || !single),
                        targets,
                    })
                }
                Kind::Line | Kind::Area | Kind::Scatter => Marks::Lines(Lines {
                    scatter: self.kind == Kind::Scatter,
                    series: lines,
                    curve: self.curve,
                    area: self.kind == Kind::Area,
                    dots: self.dots,
                }),
            };
            let legend = match &marks {
                _ if prepared.is_some() => prepared.and_then(|p| p.legend),
                Marks::Bars(bars) if self.legend == Some(true) || (extended && show_legend) => bars
                    .entries(usize::MAX)
                    .map(|items| legend(items.into_iter().chain(entries), self.legend_layout, cx)),
                Marks::Bars(_) => None,
                _ => show_legend.then(|| legend(entries, self.legend_layout, cx)),
            };
            (marks, rows, legend)
        })
    }
}

impl Candles {
    pub(super) fn new(len: usize) -> Self {
        Self {
            prices: vec![Candle::EMPTY; len],
            trend: TrendColors::default(),
        }
    }

    pub(super) fn render(mut self, mut plot: AxisOptions, window: &mut Window, cx: &mut App) -> AnyElement {
        if let Some(precise) = plot.precision.take() {
            precise.prepare_candles(&mut plot, &mut self);
        }
        if (plot.options.animated() || plot.linked())
            && let Some(id) = &mut plot.id
        {
            plot.options.reserve(id, plot.interaction, window, cx);
        }
        if let Some(state) = plot.options.placeholder(plot.id.as_ref(), false, &plot.style, cx) {
            return state;
        }
        let linked_rows = plot.len > 0 && plot.linked();
        plot.bind_viewport(cx);
        if let Some(order) = plot.coordinates(true) {
            reorder(&mut self.prices, order);
        }
        if plot.log() {
            for c in &mut self.prices {
                if c.values().any(|v| v <= 0.) {
                    *c = Candle::EMPTY;
                }
            }
        }
        if let Some(id) = &plot.id
            && plot.options.animated()
        {
            let mut values = Vec::with_capacity(self.prices.len());
            let fields: [fn(&mut Candle) -> &mut f64; 4] = [
                |c: &mut Candle| &mut c.open,
                |c: &mut Candle| &mut c.high,
                |c: &mut Candle| &mut c.low,
                |c: &mut Candle| &mut c.close,
            ];
            for (i, field) in fields.into_iter().enumerate() {
                values.clear();
                values.extend(self.prices.iter_mut().map(|c| *field(c)));
                super::update::animate(id, ("price", i), &mut values, &plot.row_ids, window, cx);
                for (c, v) in self.prices.iter_mut().zip(&values) {
                    *field(c) = *v;
                }
            }
        }
        // Fit the price range without forcing zero into it.
        let reach = extent(
            self.prices
                .iter()
                .filter(|candle| candle.is_complete())
                .flat_map(Candle::values),
        );
        let outside = linked_rows && plot.len == 0;
        plot.render(reach, outside, window, cx, |options, _, active, cx| {
            let rows = active.map(|index| {
                let candle = self.prices[index];
                if !candle.is_complete() {
                    return Vec::new();
                }
                [
                    ("chart.open", candle.open),
                    ("chart.high", candle.high),
                    ("chart.low", candle.low),
                    ("chart.close", candle.close),
                ]
                .into_iter()
                .map(|(key, price)| ChartTooltipRow {
                    point_id: None,
                    series_id: None,
                    value_color: None,
                    mark: None,
                    name: tr(key).into(),
                    value: options.reading(price, false).into_chart_value(),
                    formatted: options.format(price),
                })
                .collect()
            });
            let theme = cx.theme();
            let trend = TrendColors {
                rising: self.trend.rising.unwrap_or(theme.success),
                falling: self.trend.falling.unwrap_or(theme.destructive),
            };
            let marks = Marks::Candles {
                prices: self.prices,
                trend,
            };
            (marks, rows, None)
        })
    }
}

pub(super) fn category_ticks(len: usize, count: usize) -> Vec<usize> {
    let n = count.min(len);
    match n {
        0 => Vec::new(),
        1 => vec![len - 1],
        _ => (0..n)
            .map(|i| (i as u128 * (len - 1) as u128 + ((n - 1) / 2) as u128).div_euclid((n - 1) as u128) as usize)
            .collect(),
    }
}

impl AxisOptions {
    pub(super) fn new(id: Option<ElementId>, len: usize) -> Self {
        Self {
            precision: None,
            extras: None,
            interaction: super::common::Interaction::new(id.is_some()),
            id,
            len,
            name: None,
            activate: None,
            labels: Vec::new(),
            row_ids: Vec::new(),
            grid: true,
            category_axis: Axis::Horizontal,
            references: Vec::new(),
            x_axis: true,
            y_axis: true,
            options: Default::default(),
            appear: false,
            domain: None,
            ticks: 4,
            x_ticks: None,
            keep_last: false,
            tick_values: None,
            tick_step: None,
            tick_format: None,
            titles: Vec::new(),
            total: None,
            tooltip_position: ChartTooltipPosition::Auto,
            value_labels: false,
            max_bar_width: None,
            bar_corners: None,
            min_length: px(0.),
            format: None,
            tooltip: None,
            style: StyleRefinement::default(),
        }
    }

    fn axis(&mut self, reach: Option<(f64, f64)>) -> ValueAxis {
        if let Some(ticks) = &self.tick_values
            && ticks.len() >= 2
            && self.domain.is_none()
        {
            self.domain = Some((ticks[0], ticks[ticks.len() - 1]));
        }
        if self.log() {
            return self.log_axis(reach);
        }
        if let Some(step) = self.tick_step.filter(|step| step.is_finite() && *step > 0.) {
            let (low, high) = self.domain.or(reach).unwrap_or((0., 1.));
            let (min, max) = if self.domain.is_some() {
                (low, high)
            } else {
                let min = (low / step).floor() * step;
                (min, ((high / step).ceil() * step).max(min + step))
            };
            let intervals = (max - min) / step;
            if min.is_finite() && max.is_finite() && min < max && intervals <= 1000. {
                if self.domain.is_none() {
                    return ValueAxis { min, max, step };
                }
                // A fixed domain may end between ticks. Do not invent a shorter final interval.
                let tolerance = f64::EPSILON * intervals.max(1.) * 4.;
                self.tick_values = Some(
                    (0..=(intervals + tolerance).floor() as usize)
                        .map(|i| (min + i as f64 * step).min(max))
                        .collect(),
                );
            }
        }
        match (self.domain, reach) {
            (Some((min, max)), _) => ValueAxis::exact(min, max, self.ticks),
            (None, Some((low, high))) => ValueAxis::fit(low, high, self.ticks),
            (None, None) => ValueAxis::fit(0., 1., self.ticks),
        }
    }

    fn add_rules(
        &self,
        rows: &mut Option<Vec<ChartTooltipRow>>,
        show_legend: bool,
        entries: &mut Vec<(SharedString, Swatch)>,
    ) {
        for rule in self.extras.iter().flat_map(|e| &e.rules) {
            let mark = if rule.high.is_some() {
                Swatch::Fill(rule.color.into())
            } else {
                Swatch::Target(rule.color)
            };
            if let Some(rows) = rows {
                let low = self.format(rule.low);
                let formatted = if let Some(high) = rule.high {
                    format!("{low} – {}", self.format(high)).into()
                } else {
                    low
                };
                rows.push(ChartTooltipRow {
                    point_id: None,
                    series_id: None,
                    value_color: None,
                    name: rule.name.clone(),
                    value: self.reading(rule.low, false).into_chart_value(),
                    formatted,
                    mark: Some(mark),
                });
            }
            if show_legend {
                entries.push((rule.name.clone(), mark));
            }
        }
    }
    fn format(&self, value: f64) -> SharedString {
        self.format
            .as_ref()
            .map_or_else(|| plain(value), |format| format(value))
    }

    fn add_row(&self, rows: &mut Vec<ChartTooltipRow>, name: &SharedString, mark: Swatch, value: f64) {
        if value.is_finite() {
            rows.push(ChartTooltipRow {
                point_id: None,
                series_id: None,
                value_color: None,
                mark: Some(mark),
                name: name.clone(),
                value: self.reading(value, false).into_chart_value(),
                formatted: self.format(value),
            });
        }
    }

    fn render(
        mut self,
        reach: Option<(f64, f64)>,
        hidden_data: bool,
        window: &mut Window,
        cx: &mut App,
        prepare: impl FnOnce(
            &mut Self,
            ValueAxis,
            Option<usize>,
            &App,
        ) -> (Marks, Option<Vec<ChartTooltipRow>>, Option<super::parts::Legend>),
    ) -> AnyElement {
        if let Some(state) =
            self.options
                .placeholder(self.id.as_ref(), reach.is_none() && !hidden_data, &self.style, cx)
        {
            return state;
        }
        let len = if reach.is_some() { self.len } else { 0 };
        if len == 0
            && hidden_data
            && self.linked()
            && let Some(slot) = self.options.edit().slot.as_mut()
        {
            slot.keep_focus_when_empty();
        }
        let axis = self.axis(reach);
        let mut indices = self
            .extras
            .as_mut()
            .map_or_else(Vec::new, |e| std::mem::take(&mut e.order));
        let start = self.source_start();
        if start != 0 {
            if indices.is_empty() {
                indices.extend(start..start + len);
            } else {
                for i in &mut indices {
                    *i += start;
                }
            }
        }
        if let Some(extra) = self.extras.as_mut().filter(|e| e.bar_fill.is_some()) {
            extra.bar_ranges[0] = reach.unwrap_or((axis.min, axis.max));
        }
        let labels = Labels::shared(std::mem::take(&mut self.labels), cx);
        let selection = self.options.selection();
        let mut chart = self.id.take().map(|id| {
            let mut root = self.options.root(
                (id, self.name.take()),
                self.category_axis,
                super::common::Rows {
                    interaction: self.interaction,
                    len,
                    labels: &labels,
                    keys: &self.row_ids,
                    indices: &indices,
                },
                window,
                cx,
            );
            if self.linked() && self.interaction.enabled {
                root.root = root.root.key_context(match self.category_axis {
                    Axis::Horizontal => "TreenChart TreenChartHorizontal TreenChartViewport",
                    Axis::Vertical => "TreenChart TreenChartVertical TreenChartViewport",
                });
            }
            root
        });
        if let Some(link) = self.extras.as_mut().and_then(|e| e.link.as_mut())
            && let Some(root) = &mut chart
        {
            link.bind(
                root,
                &mut self.activate,
                self.interaction.enabled,
                self.options.controlled(),
                window,
                cx,
            );
        }
        let mut active = chart.as_ref().and_then(|root| root.active);
        if let Some(root) = chart.as_ref().filter(|r| {
            !r.focused || (!r.focus_visible && self.options.live_keys() && r.cursor.read(cx).visible(false) == r.active)
        }) && self.interaction.enabled
            && len > 0
            && !self.appear
            && !selection
            && !self.options.custom_values()
            && self.tooltip.is_none()
            && !self.options.animated()
            && let Some(extra) = self.extras.as_mut().filter(|e| e.inspectable && e.rules.is_empty())
            && let Some(parent) = super::view::overlay_owner(window.current_view(), cx)
        {
            root.cursor.update(cx, |c, _| c.set_pointer_owner(Some(parent)));
            extra.inspection = Some(Box::new(Inspection::new(
                root.cursor.clone(),
                extra,
                self.category_axis,
                self.tooltip_position,
                self.total.as_ref().map(|v| v.0.clone()),
                self.format.clone(),
            )));
            if let Some(link) = &mut extra.link {
                link.overlay = true;
            }
            active = None;
        }
        let (marks, mut rows, legend) = prepare(&mut self, axis, active, cx);
        if let (Some(i), Some(rows)) = (active, &mut rows) {
            for row in rows {
                if row.point_id.is_none() && !matches!(marks, Marks::Layers(_)) {
                    row.point_id = self.row_ids.get(i).cloned();
                }
                self.options.edit_value(indices.get(i).copied().unwrap_or(i), row);
            }
        }
        let theme = cx.theme();
        let bar_label_color = self
            .value_labels
            .then_some(self.style.text.color.unwrap_or(theme.foreground));
        let look = Look {
            // shadcn draws grid lines at half the border color and the cursor line at full.
            grid: theme.border.opacity(0.5),
            rule: theme.border,
            band: theme.muted,
            surface: theme.background,
            muted_foreground: theme.muted_foreground,
            gap: theme.space().s8,
            bar_gap: theme.space().s2,
            max_bar_width: self.max_bar_width.unwrap_or(theme.metrics().chart_bar_max_width),
            bar_corners: self
                .bar_corners
                .unwrap_or_else(|| Corners::all(theme.metrics().chart_bar_radius)),
            bar_ratio: self
                .extras
                .as_ref()
                .and_then(|e| e.bar_ratio)
                .unwrap_or(theme.metrics().chart_bar_ratio),
            min_length: self.min_length,
            stroke: theme.metrics().chart_line_width,
            area_opacity: theme.metrics().chart_area_opacity,
        };
        let title = active.and_then(|index| {
            self.titles
                .get(index)
                .cloned()
                .or_else(|| self.extras.as_deref().and_then(|e| e.active_label(index)))
                .or_else(|| labels.get(index).cloned())
        });
        let (datum, tooltip) = active_details(
            active.map(|i| indices.get(i).copied().unwrap_or(i)),
            title,
            rows,
            self.tooltip.take(),
            window,
            cx,
        );

        let interactive = chart.is_some() && self.interaction.enabled && len > 0;
        let log = self.log();
        if let Some(extra) = self
            .extras
            .as_mut()
            .filter(|e| e.bar_fill.is_some() || e.bar_label.is_some())
        {
            // Share the permutation with paint. Only an actual click listener also needs it.
            extra.order = if interactive && self.activate.is_some() {
                indices.clone()
            } else {
                std::mem::take(&mut indices)
            };
        }
        let activation = super::element::Activation::bind(
            chart.as_mut().filter(|_| interactive),
            self.activate,
            self.row_ids,
            indices,
        );
        let track_marks = interactive && selection;
        let activation = activation.or_else(|| track_marks.then(Default::default));
        let plot = Cartesian {
            track_marks,
            active_series: chart.as_ref().and_then(|root| root.active_series),
            log,
            extras: self.extras,
            activation,
            progress: chart.as_ref().map_or(1., |root| {
                super::element::entrance(root, self.appear && len > 0, self.options.appear_key(), window, cx)
            }),
            interactive,
            grid: self.grid,
            category_axis: self.category_axis,
            references: self.references,
            categories: CategoryAxis {
                len,
                banded: matches!(marks, Marks::Bars(_) | Marks::Candles { .. }),
            },
            marks,
            labels: if self.x_axis { labels } else { Rc::default() },
            bar_label_color,
            format: self.tick_format.or_else(|| self.format.clone()),
            value_format: self.format,
            x_ticks: self.x_ticks.map(|ticks| match ticks {
                TickSelection::Count(count) => category_ticks(len, count),
                TickSelection::Indices(indices) => indices,
            }),
            keep_last: self.keep_last,
            tick_values: self.tick_values,
            tooltip_position: self.tooltip_position,
            y_axis: self.y_axis,
            axis,
            fixed_domain: self.domain.is_some(),
            active,
            tooltip,
            look,
        };
        match chart {
            Some(chart) => super::element::render(chart, &self.style, plot, interactive, legend, datum, cx),
            None => super::element::render_static(self.name, &self.style, plot, legend, cx),
        }
    }
}

#[derive(Clone, Copy)]
struct Look {
    grid: Hsla,
    rule: Hsla,
    band: Hsla,
    surface: Hsla,
    muted_foreground: Hsla,
    gap: Pixels,
    bar_gap: Pixels,
    max_bar_width: Pixels,
    bar_corners: Corners<Pixels>,
    bar_ratio: f32,
    min_length: Pixels,
    stroke: Pixels,
    area_opacity: f32,
}

struct Cartesian {
    track_marks: bool,
    active_series: Option<usize>,
    log: bool,
    extras: Option<Box<Extras>>,
    activation: Option<super::element::Activation>,
    progress: f32,
    marks: Marks,
    interactive: bool,
    grid: bool,
    category_axis: Axis,
    references: Vec<f64>,
    categories: CategoryAxis,
    labels: Rc<Labels>,
    format: Option<Format>,
    bar_label_color: Option<Hsla>,
    value_format: Option<Format>,
    x_ticks: Option<Vec<usize>>,
    keep_last: bool,
    tick_values: Option<Vec<f64>>,
    tooltip_position: ChartTooltipPosition,
    y_axis: bool,
    axis: ValueAxis,
    fixed_domain: bool,
    active: Option<usize>,
    tooltip: Option<super::parts::Tooltip>,
    look: Look,
}

struct CartesianLayout {
    children: Vec<custom::Children>,
    captions: Option<Box<scales::Captions>>,
    ticks: Vec<(f64, Arc<LineLayout>)>,
    plot: Bounds<Pixels>,
    shaper: Shaper,
    label_stride: Option<usize>,
    legend: Option<AnyElement>,
    // The inline legend and its gap are outside the data hit area.
    hit_bottom: Pixels,
    label_top: Pixels,
    value_top: Pixels,
}

impl Cartesian {
    fn ticks(&self) -> impl Iterator<Item = f64> + '_ {
        let manual = self.tick_values.as_deref();
        manual
            .unwrap_or_default()
            .iter()
            .copied()
            .filter(|&v| self.in_domain(v))
            .chain(self.axis.ticks().take(if manual.is_none() { usize::MAX } else { 0 }))
    }

    fn last_tick(&self) -> Option<usize> {
        let last = self.categories.len.checked_sub(1)?;
        (self.keep_last || self.x_ticks.as_ref().is_some_and(|v| v.last() == Some(&last))).then_some(last)
    }

    fn category_label(&self, i: usize) -> Option<&SharedString> {
        let index = if self.extras.as_ref().is_some_and(|e| e.compact_ticks) {
            self.x_ticks.as_ref()?.binary_search(&i).ok()?
        } else {
            i
        };
        self.labels.get(index)
    }

    fn category_labels(&self, stride: usize) -> impl Iterator<Item = (usize, &SharedString)> {
        let last = self.last_tick();
        let automatic = if self.x_ticks.is_none() { self.categories.len } else { 0 };
        (0..automatic)
            .step_by(stride)
            .chain(self.x_ticks.as_deref().unwrap_or_default().iter().copied())
            .filter(move |&index| Some(index) != last)
            .chain(last)
            .filter_map(|index| self.category_label(index).map(|label| (index, label)))
    }

    fn x(&self, plot: Bounds<Pixels>, index: usize) -> Pixels {
        plot.left() + plot.size.width * self.center(index)
    }

    fn value_fraction(&self, value: f64, cross_extent: Pixels) -> f32 {
        // GPUI builds paths before clipping them. Keep offscreen points far enough
        // for crossing segments to meet the boundary, without overflowing pixel math.
        let limit = f32::from(cross_extent).max(1.) * 4.;
        let fraction = if self.log {
            let min = self.axis.min.ln();
            if value <= 0. {
                0.
            } else {
                ((value.ln() - min) / (self.axis.max.ln() - min)) as f32
            }
        } else {
            self.axis.fraction(value)
        };
        let fraction = if self.reversed() { 1. - fraction } else { fraction };
        fraction.clamp(-limit, 1. + limit)
    }

    fn baseline(&self) -> f64 {
        precision::baseline(self.extras.as_ref().and_then(|e| e.source.as_deref()), self.axis)
    }

    fn reversed(&self) -> bool {
        self.extras.as_ref().is_some_and(|e| e.reverse)
    }
    fn y(&self, plot: Bounds<Pixels>, value: f64) -> Pixels {
        plot.bottom() - plot.size.height * self.value_fraction(value, plot.size.width)
    }

    fn category_position(&self, plot: Bounds<Pixels>, index: usize) -> Pixels {
        plot.origin.along(self.category_axis) + plot.size.along(self.category_axis) * self.center(index)
    }

    fn value_position(&self, plot: Bounds<Pixels>, value: f64) -> Pixels {
        match self.category_axis {
            Axis::Horizontal => self.y(plot, value),
            Axis::Vertical => plot.left() + plot.size.width * self.value_fraction(value, plot.size.height),
        }
    }

    /// Map a span on each data axis to the corresponding screen rectangle.
    fn band_bounds(&self, from: Pixels, to: Pixels, a: Pixels, b: Pixels) -> Bounds<Pixels> {
        match self.category_axis {
            Axis::Horizontal => Bounds::from_corners(point(from, a.min(b)), point(to, a.max(b))),
            Axis::Vertical => Bounds::from_corners(point(a.min(b), from), point(a.max(b), to)),
        }
    }

    fn in_domain(&self, value: f64) -> bool {
        (self.axis.min..=self.axis.max).contains(&value)
    }

    fn layout(&mut self, mut bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> CartesianLayout {
        let shaper = Shaper::new(window);
        let (gap, line_height) = (self.look.gap, shaper.line_height);
        let legend = match &self.marks {
            Marks::Bars(bars) if bars.auto_legend => {
                super::parts::auto_legend(&mut bounds, line_height, |limit| bars.entries(limit), window, cx)
            }
            _ => None,
        };

        let captions = self
            .extras
            .as_ref()
            .filter(|e| e.y_title.is_some() || e.x_title.is_some() || e.unit.is_some() || e.secondary.is_some())
            .map(|extra| Box::new(extra.headings(&mut bounds, self.category_axis, &shaper, gap, window, cx)));
        if let Some(extra) = &self.extras {
            let cross = self.category_axis.invert();
            if extra.outer_padding > px(0.) {
                let axis = self.category_axis;
                let inset = extra.outer_padding.min(bounds.size.along(axis) / 2.);
                bounds.origin = bounds.origin.apply_along(axis, |x| x + inset);
                bounds.size = bounds.size.apply_along(axis, |len| len - 2. * inset);
            }
            let (high, low) = extra.padding;
            let len = bounds.size.along(cross);
            let start = if cross == Axis::Vertical { high } else { low };
            bounds.origin = bounds.origin.apply_along(cross, |x| x + start.min(len));
            bounds.size = bounds.size.apply_along(cross, |_| (len - high - low).max(px(0.)));
        }
        let mut ticks = if self.y_axis {
            let format = self.format.as_deref().unwrap_or(&plain);
            self.ticks()
                .map(|value| (value, shaper.measure(&format(value), window.text_system())))
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        if self.reversed() {
            ticks.reverse();
        }
        let (plot, label_stride) = match self.category_axis {
            Axis::Horizontal => {
                let widths = self.labels.widths(bounds.size.width, &shaper, window, cx);
                self.vertical_layout(bounds, &shaper, widths, &ticks)
            }
            Axis::Vertical => self.horizontal_layout(bounds, &shaper, window),
        };

        if let Some(link) = self.extras.as_mut().and_then(|e| e.link.as_mut())
            && link.owner.is_some()
        {
            link.hit = Some(window.insert_hitbox(plot, HitboxBehavior::Normal));
        }

        if let Some(budget) = self.extras.as_ref().and_then(|e| e.budget.as_ref()) {
            let actual = layers::pixel_budget(plot.size.along(self.category_axis), window);
            let last = budget.replace(actual);
            // Quantization avoids cycling when tick gutters differ by a pixel.
            if actual.abs_diff(last) > 32 && self.categories.len > actual.min(last) {
                let panel = window.current_view();
                cx.defer(move |cx| cx.notify(panel));
            }
        }
        if let Some(mut overlay) = self.extras.as_mut().and_then(|e| e.inspection.take()) {
            overlay.layout(bounds, plot, window);
            super::view::inspect(*overlay, cx);
        }
        if let (Some(tooltip), Some(index)) = (self.tooltip.take(), self.active) {
            let center = self.category_position(plot, index);
            inspection::Placement {
                bounds,
                plot,
                along: self.category_axis,
                position: self.tooltip_position,
                spacing: self.spacing(),
            }
            .place(tooltip, center, window, cx);
        }

        let mut children = Vec::new();
        if let Marks::Layers(layers) = &self.marks
            && self.progress > 0.
            && !plot.is_empty()
        {
            for layer in layers {
                if let LayerMark::Custom(layer) = layer {
                    let mut clip = plot;
                    clip.size = clip.size.apply_along(self.category_axis, |v| v * self.progress);
                    window.with_content_mask(Some(ContentMask { bounds: clip }), |w| {
                        children.push(layer.prepaint(self, plot, w, cx))
                    });
                }
            }
        }
        CartesianLayout {
            children,
            captions,
            ticks,
            legend,
            hit_bottom: bounds.bottom(),
            label_top: bounds.bottom() - line_height,
            value_top: bounds.top(),
            plot,
            shaper,
            label_stride,
        }
    }

    fn vertical_layout(
        &self,
        bounds: Bounds<Pixels>,
        shaper: &Shaper,
        widths: LabelWidths,
        ticks: &[(f64, Arc<LineLayout>)],
    ) -> (Bounds<Pixels>, Option<usize>) {
        let (gap, line_height) = (self.look.gap, shaper.line_height);
        let gutter = ticks
            .iter()
            .filter(|_| !self.extras.as_ref().is_some_and(|e| e.inside))
            .map(|(_, line)| line.width)
            .reduce(Pixels::max)
            .map_or(px(0.), |width| width + gap);
        let has_labels = !self.labels.is_empty();
        // Half a line above and below keeps the outermost tick labels inside the element.
        let edge = if self.y_axis || self.extras.as_ref().is_some_and(|e| e.secondary.is_some()) {
            line_height / 2.
        } else {
            self.look.stroke
        };
        let room = if self.bar_label_color.is_some() && bounds.size.height >= line_height * 3. {
            line_height + gap / 2.
        } else {
            edge
        };
        let above = if if self.reversed() {
            self.axis.min < 0.
        } else {
            self.axis.max > 0.
        } {
            room
        } else {
            edge
        };
        let below = if has_labels { line_height + gap } else { edge };
        let below = if (if self.reversed() {
            self.axis.max > 0.
        } else {
            self.axis.min < 0.
        }) && room > edge
        {
            if has_labels { below + room } else { room }
        } else {
            below
        };
        // Dots at the first and last point of a line need room beside the plot.
        let dot = if matches!(&self.marks, Marks::Layers(_) | Marks::Lines(Lines { area: false, .. })) {
            CURSOR_DOT_RADIUS
        } else {
            px(0.)
        };
        // Points sit on the plot's edges, so keep half of the outermost labels inside the element.
        let (before, after) = if self.categories.banded {
            (px(0.), px(0.))
        } else if self.extras.as_ref().is_some_and(|e| e.link.is_some()) {
            // A linked axis must not shift when its end labels change during a pan.
            (dot, dot)
        } else {
            ((widths.first / 2. - gutter).max(dot), (widths.last / 2.).max(dot))
        };
        // Compute the plot size locally to preserve fractional insets at any window position.
        let left = (gutter + before).min(bounds.size.width);
        let top = above.min(bounds.size.height);
        let plot = Bounds::new(
            bounds.origin + point(left, top),
            size(
                (bounds.size.width - left - after).max(px(0.)),
                (bounds.size.height - top - below).max(px(0.)),
            ),
        );

        let label_stride = (has_labels && plot.size.width > px(0.)).then(|| {
            // A resize changes the stride even when the label widths stay the same.
            let room = widths.widest.ceil() + gap;
            self.slots().label_stride(room.into(), plot.size.width.into())
        });

        (plot, label_stride)
    }

    fn horizontal_layout(
        &self,
        mut plot: Bounds<Pixels>,
        shaper: &Shaper,
        window: &Window,
    ) -> (Bounds<Pixels>, Option<usize>) {
        let gap = self.look.gap;
        if self.y_axis && !self.extras.as_ref().is_some_and(|e| e.inside) {
            plot.size.height = (plot.size.height - gap - shaper.line_height).max(px(0.));
        }
        if self.labels.is_empty() || plot.size.height < shaper.line_height {
            return (plot, None);
        }

        // Height determines exactly which category labels can fit. Measure those
        // candidates only, so a wide middle label gets its full share of the gutter.
        let stride = self
            .categories
            .label_stride(shaper.line_height.into(), plot.size.height.into());
        let width = self
            .category_labels(stride)
            .map(|(_, text)| shaper.measure(text, window.text_system()).width)
            .max()
            .unwrap_or_default();
        let gutter = (width.ceil() + gap).min(plot.size.width / 2.);
        plot.origin.x += gutter;
        plot.size.width -= gutter;
        (plot, Some(stride))
    }
}
