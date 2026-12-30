//! Linear axes are resolved after all builders have run. Only inputs wider
//! than the ordinary coordinate buffer keep a temporary source column.
use super::{AxisOptions, Candle, Candles, Format, SeriesSet};
use crate::chart::{ChartNumber, ChartValue};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::chart) enum Input {
    XDomain,
    YDomain,
    SecondaryDomain,
    X,
    Ticks,
    Series(usize),
    Overlay(usize),
    Target,
    Total,
    Reference(usize),
    Rule(usize),
    Open,
    High,
    Low,
    Close,
}

impl Input {
    pub(in crate::chart) fn set_price(self, candle: &mut Candle, value: f64) {
        *match self {
            Self::Open => &mut candle.open,
            Self::High => &mut candle.high,
            Self::Low => &mut candle.low,
            Self::Close => &mut candle.close,
            _ => unreachable!(),
        } = value;
    }
}

impl SeriesSet {
    pub(in crate::chart) fn next_series(&self) -> Input {
        Input::Series(self.series.len())
    }
    pub(in crate::chart) fn next_overlay(&self) -> Input {
        Input::Overlay(self.overlays.len())
    }
}

#[derive(Default)]
pub(super) struct Precision {
    columns: Vec<(Input, Vec<ChartNumber>)>,
    relative: Vec<(Input, ChartNumber)>,
    number_format: Option<NumberFormat>,
}

type NumberFormat = Rc<dyn Fn(ChartNumber) -> gpui::SharedString>;

pub(super) struct Source {
    pub(super) origins: Origins,
    format: Option<Format>,
    number_format: Option<NumberFormat>,
}

impl Source {
    pub(super) fn format(&self, value: ChartNumber) -> gpui::SharedString {
        if let Some(f) = &self.format {
            f(value.into_chart_value())
        } else if let Some(f) = &self.number_format {
            f(value)
        } else {
            value.label()
        }
    }
}

fn sort_ticks(values: &mut Vec<f64>) {
    values.sort_by(f64::total_cmp);
    values.dedup();
}

impl AxisOptions {
    pub(super) fn source(&self) -> Option<&Source> {
        self.extras.as_ref()?.source.as_deref()
    }

    pub(super) fn reading(&self, value: f64, secondary: bool) -> ChartNumber {
        let base = self
            .source()
            .and_then(|s| if secondary { s.origins.secondary } else { s.origins.y });
        ChartNumber::restore(base, value)
    }

    pub(super) fn format_total(&self, value: ChartNumber) -> gpui::SharedString {
        self.source()
            .map_or_else(|| self.format(value.into_chart_value()), |s| s.format(value))
    }

    pub(in crate::chart) fn number_format(&mut self, format: impl Fn(ChartNumber) -> gpui::SharedString + 'static) {
        self.format = None;
        self.precision.get_or_insert_with(Default::default).number_format = Some(Rc::new(format));
    }

    pub(in crate::chart) fn forget(&mut self, key: Input) {
        if let Some(wide) = &mut self.precision
            && !matches!(key, Input::Series(_) | Input::Overlay(_))
        {
            wide.columns.retain(|(k, _)| *k != key);
            wide.relative.retain(|(k, _)| *k != key);
        }
    }

    fn keep(&mut self, key: Input, numbers: Vec<ChartNumber>) {
        self.precision
            .get_or_insert_with(Default::default)
            .columns
            .push((key, numbers));
    }

    pub(in crate::chart) fn read<V: ChartValue>(
        &mut self,
        key: Input,
        values: impl Iterator<Item = V>,
        mut emit: impl FnMut(f64),
    ) {
        self.forget(key);
        let mut wide = Vec::new();
        let n = values.size_hint().0;
        for (i, value) in values.enumerate() {
            let number = value.into_chart_number();
            if !wide.is_empty() || number.wide() {
                if wide.is_empty() {
                    wide.reserve(n);
                    wide.resize(i, ChartNumber::Float(f64::NAN));
                }
                wide.push(number);
            }
            emit(number.into_chart_value());
        }
        if !wide.is_empty() {
            self.keep(key, wide);
        }
    }

    pub(in crate::chart) fn column<V: ChartValue>(
        &mut self,
        key: Input,
        mut values: impl Iterator<Item = V>,
    ) -> Vec<f64> {
        let mut result = Vec::with_capacity(values.size_hint().0);
        let Some(first) = values.next().map(ChartValue::into_chart_number) else {
            self.forget(key);
            return result;
        };
        if key != Input::Ticks && first.wide() {
            // Nearby integer and fixed-point readings fit in the final buffer.
            // Keep a single origin even when the domain is supplied afterwards.
            self.forget(key);
            result.push(0.);
            for number in values.by_ref().map(ChartValue::into_chart_number) {
                if let Some(offset) = number.compact_offset(first) {
                    result.push(offset);
                } else {
                    // Recover exact earlier inputs before accepting an outlier or a mixed column.
                    let mut raw = Vec::with_capacity(result.capacity());
                    for value in &mut result {
                        let n = first.unpack(*value).unwrap_or(ChartNumber::Float(*value));
                        raw.push(n);
                        *value = n.into_chart_value();
                    }
                    for n in std::iter::once(number).chain(values.map(ChartValue::into_chart_number)) {
                        raw.push(n);
                        result.push(n.into_chart_value());
                    }
                    self.keep(key, raw);
                    return result;
                }
            }
            self.precision
                .get_or_insert_with(Default::default)
                .relative
                .push((key, first));
        } else {
            self.read(
                key,
                std::iter::once(first).chain(values.map(ChartValue::into_chart_number)),
                |v| result.push(v),
            );
        }
        result
    }

    pub(in crate::chart) fn set_domain(&mut self, key: Input, min: impl ChartValue, max: impl ChartValue) {
        self.forget(key);
        let (a, b) = (min.into_chart_number(), max.into_chart_number());
        if a.wide() || b.wide() {
            self.keep(key, vec![a, b]);
        }
        let domain = Some((a.into_chart_value(), b.into_chart_value()));
        match key {
            Input::XDomain => self.extra().x_domain = domain,
            Input::YDomain => self.domain = domain,
            Input::SecondaryDomain => self.extra().secondary_domain = domain,
            _ => unreachable!(),
        }
    }

    pub(in crate::chart) fn set_ticks<V: ChartValue>(&mut self, values: impl IntoIterator<Item = V>) {
        let mut ticks = self.column(
            Input::Ticks,
            values
                .into_iter()
                .map(ChartValue::into_chart_number)
                .filter(|v| v.into_chart_value().is_finite())
                .take(1001),
        );
        if self.precision.is_none() {
            sort_ticks(&mut ticks);
        }
        self.tick_values = Some(ticks);
    }

    pub(in crate::chart) fn scalar(&mut self, key: Input, v: impl ChartValue) -> f64 {
        let v = v.into_chart_number();
        if v.wide() {
            self.keep(key, vec![v]);
        }
        v.into_chart_value()
    }

    pub(in crate::chart) fn band(&mut self, i: usize, a: impl ChartValue, b: impl ChartValue) -> (f64, f64) {
        let (a, b) = (a.into_chart_number(), b.into_chart_number());
        let diff = b.offset(a);
        if diff.is_nan() || diff == 0. {
            return (f64::NAN, f64::NAN);
        }
        let (a, b) = if diff < 0. { (b, a) } else { (a, b) };
        if a.wide() || b.wide() {
            self.keep(Input::Rule(i), vec![a, b]);
        }
        (a.into_chart_value(), b.into_chart_value())
    }
}

// A single origin is shared by the whole axis. Only linear, non-additive
// axes can translate coordinates without changing their meaning.
#[derive(Clone, Copy, Default)]
pub(super) struct Origins {
    pub(super) x: Option<ChartNumber>,
    pub(super) y: Option<ChartNumber>,
    pub(super) secondary: Option<ChartNumber>,
}

impl Origins {
    // Keep source zero independent of the storage origin for bars and areas.
    pub(super) fn zero(self, secondary: bool) -> f64 {
        let origin = if secondary { self.secondary } else { self.y };
        origin.map_or(0., |v| -v.into_chart_value())
    }
}

pub(super) fn baseline(source: Option<&Source>, axis: treen_base::chart::ValueAxis) -> f64 {
    source.map_or_else(|| axis.baseline(), |s| s.origins.zero(false).clamp(axis.min, axis.max))
}

fn formatter(format: &mut Option<Format>, origin: ChartNumber, default: bool) {
    if let Some(existing) = format.take() {
        *format = Some(Rc::new(move |v| {
            existing(ChartNumber::restore(Some(origin), v).into_chart_value())
        }));
    } else if default {
        *format = Some(Rc::new(move |v| ChartNumber::restore(Some(origin), v).label()));
    }
}

impl Precision {
    fn values(&self, key: Input) -> &[ChartNumber] {
        self.columns.iter().find(|(k, _)| *k == key).map_or(&[], |(_, v)| v)
    }

    fn value(&self, key: Input, i: usize, fallback: f64) -> ChartNumber {
        self.values(key)
            .get(i)
            .copied()
            .filter(|v| v.wide())
            .unwrap_or(ChartNumber::Float(fallback))
    }

    fn origin(&self, key: Input) -> Option<ChartNumber> {
        self.relative.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
    }

    fn project(&self, key: Input, v: &mut [f64], origin: Option<ChartNumber>) {
        if let Some(base) = self.origin(key) {
            base.project_column(v, origin);
        } else if let Some(origin) = origin {
            self.shift(key, v, origin);
        }
    }

    fn shift(&self, key: Input, v: &mut [f64], origin: ChartNumber) {
        let raw = self.values(key);
        for (i, x) in v.iter_mut().enumerate() {
            let number = raw
                .get(i)
                .copied()
                .filter(|v| v.wide())
                .unwrap_or(ChartNumber::Float(*x));
            *x = number.offset(origin);
        }
    }

    fn domain(&self, key: Input, domain: &mut Option<(f64, f64)>, origin: ChartNumber) {
        if let Some((a, b)) = domain {
            *a = self.value(key, 0, *a).offset(origin);
            *b = self.value(key, 1, *b).offset(origin);
        }
    }

    fn anchor(&self, key: Input) -> Option<ChartNumber> {
        let [a, b] = self.values(key) else { return None };
        if b.offset(*a) <= 0. {
            return None;
        }
        if a.into_chart_value() > 0. {
            Some(*a)
        } else if b.into_chart_value() < 0. {
            Some(*b)
        } else {
            None
        }
    }

    fn prepare(&self, plot: &mut AxisOptions, candles: bool, stacked: bool) -> Origins {
        let x = self
            .anchor(Input::XDomain)
            .or_else(|| self.origin(Input::X))
            .or_else(|| self.values(Input::X).iter().copied().find(|v| v.wide()));
        let mut y = None;
        if !stacked && !plot.log() {
            y = self.anchor(Input::YDomain);
            if plot.domain.is_none() {
                if let Some(ticks) = &plot.tick_values
                    && ticks.len() >= 2
                {
                    let values = self.values(Input::Ticks);
                    if let Some(first) = values.iter().copied().find(|v| v.wide()) {
                        let (min, max) =
                            values
                                .iter()
                                .copied()
                                .enumerate()
                                .fold((first, first), |(min, max), (i, _)| {
                                    let v = self.value(Input::Ticks, i, ticks[i]);
                                    (
                                        if v.offset(min) < 0. { v } else { min },
                                        if v.offset(max) > 0. { v } else { max },
                                    )
                                });
                        if max.offset(min) > 0. {
                            if min.into_chart_value() > 0. {
                                y = Some(min);
                            } else if max.into_chart_value() < 0. {
                                y = Some(max);
                            }
                        }
                    }
                }
                if candles && y.is_none() {
                    y = self
                        .columns
                        .iter()
                        .filter(|(k, _)| matches!(k, Input::Open | Input::High | Input::Low | Input::Close))
                        .flat_map(|(_, v)| v)
                        .copied()
                        .find(|v| v.wide());
                }
            }
        }
        let secondary = self.anchor(Input::SecondaryDomain);
        let origins = Origins { x, y, secondary };
        if let Some(link) = plot.extras.as_mut().and_then(|e| e.link.as_mut()) {
            link.row_origins = (x, y);
        }
        self.apply(plot, origins);
        origins
    }
    pub(super) fn apply(&self, plot: &mut AxisOptions, origins: Origins) {
        if origins.y.is_some() || origins.secondary.is_some() {
            plot.extra().source = Some(Rc::new(Source {
                origins,
                format: plot.format.clone(),
                number_format: self.number_format.clone(),
            }));
        }
        if let Some(x) = origins.x {
            let extra = plot.extra();
            self.domain(Input::XDomain, &mut extra.x_domain, x);
            if let Some(values) = &mut extra.x {
                self.project(Input::X, values, Some(x));
            }
            formatter(&mut extra.x_format, x, true);
        }
        let custom = plot.format.is_none() && self.number_format.is_some();
        if let Some(y) = origins.y {
            self.domain(Input::YDomain, &mut plot.domain, y);
            // Do not round multiple fractional labels to the same large integer.
            if matches!(y, ChartNumber::Unsigned(_) | ChartNumber::Signed(_))
                && let Some((lo, hi)) = plot.domain
                && hi > lo
                && hi - lo < plot.ticks as f64
                && plot.tick_step.is_none()
                && plot.tick_values.is_none()
            {
                plot.ticks = ((hi - lo) as usize).max(1);
            }
            if !custom {
                formatter(&mut plot.format, y, true);
            }
            formatter(&mut plot.tick_format, y, false);
            if let Some(ticks) = &mut plot.tick_values {
                self.shift(Input::Ticks, ticks, y);
            }

            for (i, v) in plot.references.iter_mut().enumerate() {
                *v = self.value(Input::Reference(i), 0, *v).offset(y);
            }
            if let Some(extra) = &mut plot.extras {
                for (i, r) in extra.rules.iter_mut().enumerate() {
                    r.low = self.value(Input::Rule(i), 0, r.low).offset(y);
                    if let Some(v) = &mut r.high {
                        *v = self.value(Input::Rule(i), 1, *v).offset(y);
                    }
                }
            }
        }
        if let Some((_, Some(totals))) = &mut plot.total {
            self.project(Input::Total, totals, origins.y);
        }
        if custom && let Some(format) = self.number_format.clone() {
            plot.format = Some(Rc::new(move |v| format(ChartNumber::restore(origins.y, v))));
        }
        if let Some(ticks) = &mut plot.tick_values {
            sort_ticks(ticks);
        }
        if let Some(second) = origins.secondary {
            let extra = plot.extra();
            self.domain(Input::SecondaryDomain, &mut extra.secondary_domain, second);
            formatter(&mut extra.secondary_format, second, true);
        }
    }

    pub(super) fn prepare_series(&self, plot: &mut AxisOptions, marks: &mut SeriesSet) {
        let origins = self.prepare(plot, false, marks.stacked);
        for (i, s) in marks.series.iter_mut().enumerate() {
            self.project(Input::Series(i), &mut s.values, origins.y);
        }
        if let Some((_, values)) = &mut marks.target {
            self.project(Input::Target, values, origins.y);
        }
        for (i, s) in marks.overlays.iter_mut().enumerate() {
            let base = if s.secondary { origins.secondary } else { origins.y };
            self.project(Input::Overlay(i), &mut s.values, base);
        }
    }

    pub(super) fn prepare_candles(&self, plot: &mut AxisOptions, marks: &mut Candles) {
        if let Some(y) = self.prepare(plot, true, false).y {
            for (field, get) in [
                (Input::Open, (|c: Candle| c.open) as fn(Candle) -> f64),
                (Input::High, |c| c.high),
                (Input::Low, |c| c.low),
                (Input::Close, |c| c.close),
            ] {
                let raw = self.values(field);
                for (i, c) in marks.prices.iter_mut().enumerate() {
                    let value = raw
                        .get(i)
                        .copied()
                        .filter(|v| v.wide())
                        .unwrap_or(ChartNumber::Float(get(*c)));
                    field.set_price(c, value.offset(y));
                }
            }
        }
    }
}
