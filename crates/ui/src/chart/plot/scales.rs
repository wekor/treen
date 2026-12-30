//! Optional continuous coordinates, independent scales and annotations.
//! The categorical path requires no coordinate buffer or per-row sorting.

use super::{AxisOptions, Cartesian, Format, plain};
use gpui::*;
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    rc::Rc,
};
use treen_base::chart::ValueAxis;

type BarLabel = Box<dyn Fn(usize, usize, crate::ChartNumber) -> SharedString>;

#[derive(Default)]
pub(crate) struct Extras {
    pub(super) source: Option<Rc<super::precision::Source>>,
    pub(super) inspection: Option<Box<super::Inspection>>,
    pub(super) inspectable: bool,
    pub(super) budget: Option<Rc<std::cell::Cell<usize>>>,
    pub(crate) grid_columns: usize,
    pub(crate) grid_dashed: bool,
    pub(crate) inside: bool,
    pub(crate) padding: (Pixels, Pixels),
    pub(crate) outer_padding: Pixels,
    pub(crate) label_colors: Vec<Hsla>,
    pub(crate) bar_label: Option<BarLabel>,
    pub(crate) category_count: usize,
    pub(crate) source_start: usize,
    pub(crate) exact_bars: bool,
    pub(crate) reverse: bool,
    pub(crate) bar_fill: Option<Box<dyn Fn(crate::BarGeometry) -> crate::ChartFill>>,
    pub(super) bar_ranges: [(f64, f64); 2],
    pub(crate) bar_gap: Option<Pixels>,
    pub(crate) bar_ratio: Option<f32>,
    pub(crate) body_ratio: Option<f32>,
    pub(crate) candle_width: Option<Pixels>,
    pub(crate) link: Option<Box<super::Link>>,
    pub(crate) x: Option<Vec<f64>>,
    pub(super) sparse_labels: bool,
    pub(super) compact_ticks: bool,
    pub(crate) x_domain: Option<(f64, f64)>,
    pub(crate) time: bool,
    pub(crate) x_format: Option<Format>,
    pub(crate) x_title: Option<SharedString>,
    pub(crate) y_title: Option<SharedString>,
    pub(crate) unit: Option<SharedString>,
    pub(crate) log: bool,
    pub(crate) secondary_title: Option<SharedString>,
    pub(crate) secondary_domain: Option<(f64, f64)>,
    pub(crate) secondary_format: Option<Format>,
    pub(super) secondary: Option<ValueAxis>,
    pub(crate) rules: Vec<Rule>,
    pub(super) order: Vec<usize>,
    pub(super) coords: Option<Coordinates>,
}

pub(crate) struct Rule {
    pub(crate) name: SharedString,
    pub(crate) color: Hsla,
    pub(crate) low: f64,
    pub(crate) high: Option<f64>,
}

#[derive(Clone)]
pub(super) struct Coordinates {
    pub(super) points: Rc<[f32]>,
    pub(super) domain: (f64, f64),
    pub(super) pad: f32,
    pub(super) band: f32,
    pub(super) hash: u64,
}

impl Coordinates {
    fn new(x: &[f64], domain: Option<(f64, f64)>, banded: bool) -> Self {
        let (min, max) = domain.unwrap_or_else(|| (x[0], x[x.len() - 1]));
        let span = max - min;
        let raw = |v: f64| {
            if span == 0. {
                0.5
            } else if span.is_finite() {
                (v - min) / span
            } else {
                (v / 2. - min / 2.) / (max / 2. - min / 2.)
            }
        };
        let spacing = if banded {
            x.windows(2)
                .filter(|pair| pair[0] < pair[1])
                .map(|pair| raw(pair[1]) - raw(pair[0]))
                .fold(1., f64::min)
        } else {
            0.
        };
        let pad = if domain.is_none() && span > 0. {
            spacing / 2.
        } else {
            0.
        };
        let map = |v: f64| ((raw(v) + pad) / (1. + 2. * pad)) as f32;
        let mut hash = DefaultHasher::new();
        let points = x
            .iter()
            .map(|&v| {
                let value = map(v);
                value.to_bits().hash(&mut hash);
                value
            })
            .collect();
        Self {
            points,
            domain: (min, max),
            pad: (pad / (1. + 2. * pad)) as f32,
            band: (spacing / (1. + 2. * pad)) as f32,
            hash: hash.finish(),
        }
    }

    pub(super) fn nearest(&self, x: f32) -> Option<usize> {
        if !(0.0..=1.0).contains(&x) || self.points.is_empty() {
            return None;
        }
        let next = self.points.partition_point(|&v| v < x);
        if next == 0 || (next < self.points.len() && self.points[next] - x < x - self.points[next - 1]) {
            Some(next)
        } else {
            Some(next - 1)
        }
    }
}

pub(super) fn reorder<T: Clone>(values: &mut Vec<T>, order: &[usize]) {
    if !values.is_empty() {
        *values = order.iter().map(|&i| values[i].clone()).collect();
    }
}

pub(super) fn time_label(value: f64) -> SharedString {
    use chrono::{Datelike as _, Timelike as _};
    let Some(date) = chrono::DateTime::from_timestamp_millis(value as i64) else {
        return plain(value);
    };
    if date.time() == chrono::NaiveTime::MIN {
        date.date_naive().to_string().into()
    } else {
        format!(
            "{:02}-{:02} {:02}:{:02}",
            date.month(),
            date.day(),
            date.hour(),
            date.minute()
        )
        .into()
    }
}

impl AxisOptions {
    pub(crate) fn source_start(&self) -> usize {
        self.extras.as_ref().map_or(0, |e| e.source_start)
    }

    pub(crate) fn extra(&mut self) -> &mut Extras {
        self.extras.get_or_insert_with(Default::default)
    }

    pub(super) fn log(&self) -> bool {
        self.extras.as_ref().is_some_and(|e| e.log)
    }

    // Return a permutation only when columns actually have to move.
    pub(super) fn coordinates(&mut self, banded: bool) -> Option<&[usize]> {
        let extra = self.extras.as_mut()?;
        let mut x = extra.x.take()?;
        let domain = extra.x_domain.filter(|(a, b)| a.is_finite() && b.is_finite() && a < b);
        let valid = |v: f64| v.is_finite() && domain.is_none_or(|(a, b)| (a..=b).contains(&v));
        let permute = !x.iter().all(|&v| valid(v)) || !x.is_sorted();
        if permute {
            let order = &mut extra.order;
            order.extend((0..x.len()).filter(|&i| valid(x[i])));
            order.sort_by(|&a, &b| x[a].total_cmp(&x[b]));
            reorder(&mut x, order);
            reorder(&mut self.labels, order);
            reorder(&mut self.titles, order);
            reorder(&mut self.row_ids, order);
            reorder(&mut extra.label_colors, order);
            if let Some((_, Some(totals))) = &mut self.total {
                reorder(totals, order);
            }
            if let Some(super::TickSelection::Indices(ticks)) = &mut self.x_ticks {
                *ticks = order
                    .iter()
                    .enumerate()
                    .filter_map(|(i, k)| ticks.binary_search(k).is_ok().then_some(i))
                    .collect();
            }
            self.len = x.len();
        }
        if x.is_empty() && domain.is_some() {
            extra.coords = Some(Coordinates::new(&x, domain, banded));
        }
        if !x.is_empty() {
            extra.coords = Some(Coordinates::new(&x, domain, banded));
            if self.labels.is_empty() && (self.x_axis || self.interaction.enabled) {
                if extra.sparse_labels {
                    // Narrow candidate sets bound formatting cost independently of the sample
                    // count. Keyboard and pointer details still use the exact coordinate.
                    if self.x_axis {
                        let count = match self.x_ticks {
                            Some(super::TickSelection::Count(n)) => n,
                            _ => 64,
                        };
                        let mut ticks = match &self.x_ticks {
                            Some(super::TickSelection::Indices(indices)) => {
                                indices.iter().copied().filter(|&i| i < x.len()).collect()
                            }
                            _ => super::category_ticks(x.len(), count),
                        };
                        if self.keep_last && ticks.last() != Some(&(x.len() - 1)) {
                            ticks.push(x.len() - 1);
                        }
                        extra.compact_ticks = true;
                        self.labels = ticks.iter().map(|&i| extra.label(x[i])).collect();
                        self.x_ticks = Some(super::TickSelection::Indices(ticks));
                    }
                } else {
                    self.labels = x.iter().map(|v| extra.label(*v)).collect();
                }
            }
        }
        if let Some(link) = &mut extra.link {
            link.x = x;
        } else if extra.sparse_labels && self.interaction.enabled {
            extra.x = Some(x);
        }
        permute.then_some(&extra.order)
    }

    pub(super) fn log_axis(&mut self, reach: Option<(f64, f64)>) -> ValueAxis {
        let (low, high) = reach.unwrap_or((1., 10.));
        let (min, max) = self
            .domain
            .filter(|(a, b)| *a > 0. && a < b && b.is_finite())
            .unwrap_or_else(|| {
                let mut min = 10f64.powf(low.log10().floor()).max(f64::from_bits(1)).min(low);
                let mut max = 10f64.powf(high.log10().ceil()).min(f64::MAX).max(high);
                if min == max {
                    if min / 10. > 0. {
                        min /= 10.;
                    } else {
                        max *= 10.;
                    }
                }
                (min, max)
            });
        self.tick_values.get_or_insert_with(|| {
            let lo = min.log10().ceil() as i32;
            let hi = max.log10().floor() as i32;
            let stride = ((hi - lo).max(1) as usize).div_ceil(self.ticks.max(1));
            let mut ticks = (lo..=hi)
                .step_by(stride)
                .map(|n| 10f64.powi(n))
                .filter(|v| *v >= min && *v <= max)
                .collect::<Vec<_>>();
            if ticks.len() < 2 {
                ticks = vec![min, max];
            } else if ticks.last().copied() != Some(max) {
                ticks.push(max);
            }
            ticks
        });
        ValueAxis::exact(min, max, self.ticks)
    }
}

impl Cartesian {
    // Extra slots change geometry only. Labels, keys, and keyboard navigation
    // must keep using the number of observations.
    pub(super) fn slots(&self) -> treen_base::chart::CategoryAxis {
        let mut axis = self.categories;
        if let Some(e) = self.extras.as_ref().filter(|e| e.coords.is_none()) {
            axis.len = axis.len.max(e.category_count);
        }
        axis
    }

    pub(super) fn spacing(&self) -> f32 {
        self.coords().map_or_else(|| self.slots().spacing(), |c| c.band)
    }

    pub(super) fn coords(&self) -> Option<&Coordinates> {
        self.extras.as_ref()?.coords.as_ref()
    }

    pub(super) fn center(&self, index: usize) -> f32 {
        self.coords()
            .map_or_else(|| self.slots().center(index), |c| c.points[index])
    }

    pub(super) fn rules(&self) -> &[Rule] {
        self.extras.as_ref().map_or(&[], |extra| &extra.rules)
    }
}

#[derive(Default)]
pub(super) struct Captions {
    pub(super) titles: Vec<(Point<Pixels>, std::sync::Arc<LineLayout>)>,
    pub(super) ticks: Vec<(f32, std::sync::Arc<LineLayout>)>,
}

impl Extras {
    fn label(&self, x: f64) -> SharedString {
        if let Some(format) = &self.x_format {
            format(x)
        } else if self.time {
            time_label(x)
        } else {
            plain(x)
        }
    }

    pub(super) fn active_label(&self, index: usize) -> Option<SharedString> {
        if !self.sparse_labels {
            return None;
        }
        let coords = self.x.as_ref().or_else(|| self.link.as_ref().map(|l| &l.x))?;
        Some(self.label(*coords.get(index)?))
    }

    pub(super) fn headings(
        &self,
        bounds: &mut Bounds<Pixels>,
        orientation: Axis,
        shaper: &super::Shaper,
        gap: Pixels,
        window: &Window,
        cx: &App,
    ) -> Captions {
        let mut text = Captions::default();
        let h = shaper.line_height;
        let primary = match (&self.y_title, &self.unit) {
            (Some(t), Some(u)) => Some(SharedString::from(format!("{t} ({u})"))),
            (a, b) => a.clone().or_else(|| b.clone()),
        };
        let secondary = self.secondary.and(self.secondary_title.as_ref());
        if (primary.is_some() || secondary.is_some()) && bounds.size.height >= h * 2. {
            let limit = if primary.is_some() && secondary.is_some() {
                (bounds.size.width - gap) / 2.
            } else {
                bounds.size.width
            };
            if let Some(line) = primary.as_ref().and_then(|s| shaper.fit(s, limit, window, cx)) {
                text.titles.push((bounds.origin, line));
            }
            if let Some(line) = secondary.and_then(|s| shaper.fit(s, limit, window, cx)) {
                text.titles
                    .push((point(bounds.right() - line.width, bounds.top()), line));
            }
            bounds.origin.y += h;
            bounds.size.height -= h;
        }
        if let Some(title) = &self.x_title
            && bounds.size.height >= h * 2.
            && let Some(line) = shaper.fit(title, bounds.size.width, window, cx)
        {
            bounds.size.height -= h;
            text.titles
                .push((point(bounds.center().x - line.width / 2., bounds.bottom()), line));
        }
        if let Some(axis) = self.secondary {
            let format = self.secondary_format.as_deref().unwrap_or(&plain);
            let lines: Vec<_> = axis
                .ticks()
                .map(|v| {
                    (
                        if self.reverse {
                            1. - axis.fraction(v)
                        } else {
                            axis.fraction(v)
                        },
                        shaper.measure(&format(v), window.text_system()),
                    )
                })
                .collect();
            let mut lines = lines;
            if self.reverse {
                lines.reverse();
            }
            match orientation {
                Axis::Horizontal => {
                    let gutter = lines.iter().map(|(_, line)| line.width).max().unwrap_or_default() + gap;
                    if gutter > bounds.size.width / 2. {
                        return text;
                    }
                    bounds.size.width -= gutter;
                    text.ticks = lines;
                }
                Axis::Vertical => {
                    if bounds.size.height < h * 2. {
                        return text;
                    }
                    bounds.size.height -= h + gap;
                    bounds.origin.y += h + gap;
                    text.ticks = lines;
                }
            }
        }
        text
    }
}
