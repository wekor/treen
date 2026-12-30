//! A shared sorted signal with a rolling, block-aligned extrema index.
//! No per-sample entities. A completed block survives until its first sample expires.

use super::{ChartNumber, ChartValue};
use gpui::*;
use std::{collections::VecDeque, ops::Range};

const BLOCK: usize = 64;
const PAGE: usize = BLOCK * 8;

/// A shared numeric or Unix-millisecond sequence. Clone the handle to plot it in multiple panels.
/// Appends in timestamp order are amortized O(1). Late samples trigger a stable re-sort.
#[derive(Clone)]
pub struct ChartData(pub(super) Entity<Samples>, pub(super) Option<std::rc::Rc<SourceOrigin>>);

#[derive(PartialEq)]
pub(super) struct SourceOrigin {
    pub(super) x: Option<ChartNumber>,
    pub(super) y: Option<ChartNumber>,
}

impl SourceOrigin {
    fn project(&self, x: impl ChartValue, y: impl ChartValue) -> (f64, f64) {
        let x = match self.x {
            Some(o) => x.into_chart_number().offset(o),
            None => x.into_chart_value(),
        };
        let y = match self.y {
            Some(o) => y.into_chart_number().offset(o),
            None => y.into_chart_value(),
        };
        (x, y)
    }
}

impl ChartData {
    /// Start an empty stream with fixed origins. Append original values with
    /// `push`, `extend` or their keyed variants. A zero origin keeps that axis
    /// unchanged. Use the same origins on layers sharing an axis.
    ///
    /// The history, viewport and point queries use displacements from the
    /// origins. Layer charts accept original domain limits and automatically
    /// restore axis labels and readouts. Pass `None` for unlimited history.
    pub fn relative(origin: (impl ChartValue, impl ChartValue), limit: Option<usize>, cx: &mut App) -> Self {
        let nonzero = |number: ChartNumber| {
            let v = number.into_chart_value();
            (v.is_finite() && v != 0.).then_some(number)
        };
        let x = nonzero(origin.0.into_chart_number());
        let y = nonzero(origin.1.into_chart_number());
        Self(
            cx.new(|_| Samples::new(limit)),
            (x.is_some() || y.is_some()).then(|| std::rc::Rc::new(SourceOrigin { x, y })),
        )
    }

    /// Retain the full history. Non-finite x coordinates are ignored. Missing y values break a line.
    pub fn new<X: ChartValue, Y: ChartValue>(points: impl IntoIterator<Item = (X, Y)>, cx: &mut App) -> Self {
        Self::build(None, points, cx)
    }

    /// Keep the latest `limit` samples by x, including duplicate timestamps. Zero keeps no samples.
    pub fn bounded<X: ChartValue, Y: ChartValue>(
        limit: usize,
        points: impl IntoIterator<Item = (X, Y)>,
        cx: &mut App,
    ) -> Self {
        Self::build(Some(limit), points, cx)
    }

    fn build<X: ChartValue, Y: ChartValue>(
        limit: Option<usize>,
        points: impl IntoIterator<Item = (X, Y)>,
        cx: &mut App,
    ) -> Self {
        Self(
            cx.new(|_| {
                let mut samples = Samples::new(limit);
                samples.extend(points);
                samples
            }),
            None,
        )
    }

    /// Append a single observation.
    pub fn push(&self, x: impl ChartValue, y: impl ChartValue, cx: &mut App) {
        self.extend([(x, y)], cx);
    }

    fn write<X: ChartValue, Y: ChartValue>(
        &self,
        replace: bool,
        points: impl Iterator<Item = (Option<ElementId>, X, Y)>,
        cx: &mut App,
    ) {
        self.0.update(cx, |samples, cx| {
            if replace {
                *samples = Samples::new(samples.limit);
            }
            let changed = if let Some(origin) = &self.1 {
                samples.append(points.map(|(id, x, y)| {
                    let (x, y) = origin.project(x, y);
                    (id, x, y)
                }))
            } else {
                samples.append(points)
            };
            if changed || replace {
                cx.notify();
            }
        });
    }

    /// Append a batch and invalidate the subscribed panels once.
    pub fn extend<X: ChartValue, Y: ChartValue>(&self, points: impl IntoIterator<Item = (X, Y)>, cx: &mut App) {
        self.write(false, points.into_iter().map(|(x, y)| (None, x, y)), cx);
    }

    /// Replace the history, retaining the configured length limit.
    pub fn replace<X: ChartValue, Y: ChartValue>(&self, points: impl IntoIterator<Item = (X, Y)>, cx: &mut App) {
        self.write(true, points.into_iter().map(|(x, y)| (None, x, y)), cx);
    }

    /// Construct a source with stable per-observation keys. Keys should be unique
    /// within a source, including at duplicate timestamps.
    pub fn keyed<K: Into<ElementId>, X: ChartValue, Y: ChartValue>(
        points: impl IntoIterator<Item = (K, X, Y)>,
        cx: &mut App,
    ) -> Self {
        Self::build_keyed(None, points, cx)
    }
    /// Retain the latest keyed samples, evicting keys and values together.
    pub fn bounded_keyed<K: Into<ElementId>, X: ChartValue, Y: ChartValue>(
        limit: usize,
        points: impl IntoIterator<Item = (K, X, Y)>,
        cx: &mut App,
    ) -> Self {
        Self::build_keyed(Some(limit), points, cx)
    }
    fn build_keyed<K: Into<ElementId>, X: ChartValue, Y: ChartValue>(
        limit: Option<usize>,
        points: impl IntoIterator<Item = (K, X, Y)>,
        cx: &mut App,
    ) -> Self {
        Self(
            cx.new(|_| {
                let mut data = Samples::new(limit);
                data.extend_keyed(points);
                data
            }),
            None,
        )
    }
    /// Append keyed observations. Unkeyed appends may be mixed in the same history.
    pub fn extend_keyed<K: Into<ElementId>, X: ChartValue, Y: ChartValue>(
        &self,
        points: impl IntoIterator<Item = (K, X, Y)>,
        cx: &mut App,
    ) {
        self.write(false, points.into_iter().map(|(k, x, y)| (Some(k.into()), x, y)), cx);
    }
    /// Append one keyed observation.
    pub fn push_keyed(&self, id: impl Into<ElementId>, x: impl ChartValue, y: impl ChartValue, cx: &mut App) {
        self.extend_keyed([(id, x, y)], cx)
    }
    /// Replace the history with keyed observations, preserving its capacity limit.
    pub fn replace_keyed<K: Into<ElementId>, X: ChartValue, Y: ChartValue>(
        &self,
        points: impl IntoIterator<Item = (K, X, Y)>,
        cx: &mut App,
    ) {
        self.write(true, points.into_iter().map(|(k, x, y)| (Some(k.into()), x, y)), cx);
    }
    /// Read an observation key by position in the current sorted history.
    pub fn point_id<'a>(&self, index: usize, cx: &'a App) -> Option<&'a ElementId> {
        self.0.read(cx).id(index)
    }

    /// Current number of retained samples, including gaps.
    pub fn len(&self, cx: &App) -> usize {
        self.0.read(cx).points.len()
    }
    /// Whether this source is empty.
    pub fn is_empty(&self, cx: &App) -> bool {
        self.len(cx) == 0
    }
    /// Read an unsampled point in chart coordinates, relative to any fixed origins.
    pub fn point(&self, index: usize, cx: &App) -> Option<(f64, f64)> {
        self.0.read(cx).points.get(index).copied()
    }

    /// Reconstruct source units from a stored point. Precision depends on the
    /// size of the displacement, so place origins near the working range.
    pub fn point_value(&self, index: usize, cx: &App) -> Option<(ChartNumber, Option<ChartNumber>)> {
        let (x, y) = self.point(index, cx)?;
        let origin = self.1.as_deref();
        let restore = |v: f64, o: Option<ChartNumber>| o.unwrap_or(ChartNumber::Float(0.)).at(v);
        Some((
            restore(x, origin.and_then(|o| o.x))?,
            restore(y, origin.and_then(|o| o.y)),
        ))
    }

    /// Find the closest original observation, even when an overview is sampled.
    pub fn nearest(&self, x: f64, cx: &App) -> Option<(f64, f64)> {
        let rows = &self.0.read(cx).points;
        if rows.is_empty() || !x.is_finite() {
            return None;
        }
        let i = rows.partition_point(|p| p.0 < x);
        let j = if i == 0 || (i < rows.len() && rows[i].0 - x < x - rows[i - 1].0) {
            i
        } else {
            i - 1
        };
        Some(rows[j])
    }
}

/// A small lookup table of absolute positions, without duplicating sample values.
#[derive(Clone, Copy)]
struct Summary {
    low: usize,
    high: usize,
    positive: usize,
    gap: usize,
}
impl Default for Summary {
    fn default() -> Self {
        Self {
            low: usize::MAX,
            high: usize::MAX,
            positive: usize::MAX,
            gap: usize::MAX,
        }
    }
}
impl Summary {
    fn include(&mut self, i: usize, data: &Samples) {
        let y = data.at(i).1;
        if !y.is_finite() {
            self.gap = self.gap.min(i);
            return;
        }
        if self.low == usize::MAX || y < data.at(self.low).1 {
            self.low = i;
        }
        if self.high == usize::MAX || y > data.at(self.high).1 {
            self.high = i;
        }
        if y > 0. && (self.positive == usize::MAX || y < data.at(self.positive).1) {
            self.positive = i;
        }
    }
}

// Direct-mapped cache of complete, immutable extrema buckets. Absolute
// offsets survive ordered appends and eviction. A replacement or late
// observation discards the index together with the block summaries.
#[derive(Default)]
struct Buckets {
    span: usize,
    slots: Vec<(usize, Summary)>,
}

pub(super) struct Samples {
    buckets: std::cell::RefCell<Buckets>,
    average: std::cell::RefCell<Option<(usize, std::rc::Rc<Samples>)>>,
    points: VecDeque<(f64, f64)>,
    blocks: VecDeque<Summary>,
    pages: VecDeque<Summary>,
    ids: Option<VecDeque<Option<ElementId>>>,
    has_ties: bool,
    // Only the last controlled key needs a fast path. Check the stored absolute
    // position against the live key on each access after replacement or eviction.
    selected: std::cell::Cell<Option<usize>>,
    limit: Option<usize>,
    base: usize,
}

impl Samples {
    fn new(limit: Option<usize>) -> Self {
        Self {
            limit,
            points: VecDeque::new(),
            buckets: Default::default(),
            average: Default::default(),
            blocks: VecDeque::new(),
            pages: VecDeque::new(),
            ids: None,
            has_ties: false,
            selected: Default::default(),
            base: 0,
        }
    }
    fn at(&self, i: usize) -> (f64, f64) {
        self.points[i - self.base]
    }
    pub(super) fn extent(&self) -> Option<(f64, f64)> {
        Some((self.points.front()?.0, self.points.back()?.0))
    }
    fn extend<X: ChartValue, Y: ChartValue>(&mut self, points: impl IntoIterator<Item = (X, Y)>) -> bool {
        self.append(points.into_iter().map(|(x, y)| (None, x, y)))
    }
    fn extend_keyed<K: Into<ElementId>, X: ChartValue, Y: ChartValue>(
        &mut self,
        points: impl IntoIterator<Item = (K, X, Y)>,
    ) -> bool {
        self.append(points.into_iter().map(|(k, x, y)| (Some(k.into()), x, y)))
    }

    fn append<X: ChartValue, Y: ChartValue>(
        &mut self,
        points: impl Iterator<Item = (Option<ElementId>, X, Y)>,
    ) -> bool {
        if self.limit == Some(0) {
            return false;
        }
        let mut changed = false;
        let mut unordered = false;
        let limit = self.limit.unwrap_or(usize::MAX);
        if self.points.is_empty() {
            self.points.reserve(points.size_hint().0.min(limit));
        }
        for (id, x, y) in points {
            let x = x.into_chart_value();
            if !x.is_finite() {
                continue;
            }
            changed = true;
            if let Some(&(previous, _)) = self.points.back() {
                unordered |= previous > x;
                self.has_ties |= previous == x;
            }
            if unordered {
                // Bound temporary and retained storage even if a whole import is out
                // of order. Stable pruning preserves the order of equal timestamps.
                if self.points.len() >= limit.saturating_mul(2) {
                    self.retain_latest(limit);
                }
            } else if self.points.len() == limit {
                self.points.pop_front();
                if let Some(ids) = &mut self.ids {
                    ids.pop_front();
                }
                if self.base.is_multiple_of(PAGE) {
                    self.pages.pop_front();
                }
                if self.base.is_multiple_of(BLOCK) {
                    self.blocks.pop_front();
                }
                self.base += 1;
            }
            if id.is_some() && self.ids.is_none() {
                self.ids = Some(VecDeque::from(vec![None; self.points.len()]));
            }
            if let Some(ids) = &mut self.ids {
                ids.push_back(id);
            }
            self.points.push_back((x, y.into_chart_value()));
            let end = self.base + self.points.len();
            if !unordered && end.is_multiple_of(BLOCK) && self.points.len() >= BLOCK {
                self.complete(end);
            }
        }
        if unordered {
            self.average.get_mut().take();
            self.retain_latest(limit);
            self.has_ties = self
                .points
                .iter()
                .zip(self.points.iter().skip(1))
                .any(|(a, b)| a.0 == b.0);
            self.buckets.get_mut().slots.clear();
            self.blocks.clear();
            self.pages.clear();
            self.base = 0;
            for i in 0..self.points.len() / BLOCK {
                self.complete((i + 1) * BLOCK);
            }
        }
        changed
    }

    // Derive from source history, not display points. Reuse the overlap on
    // ordered updates and seed the tail from the last full window to avoid
    // accumulating rounding error indefinitely.
    pub(super) fn average(&self, periods: usize) -> std::rc::Rc<Self> {
        use std::rc::Rc;
        let mut cache = self.average.borrow_mut();
        let end = self.base + self.points.len();
        if let Some((n, values)) = cache.as_mut()
            && periods == *n
        {
            let previous = values.base + values.points.len();
            if previous == end {
                return values.clone();
            }
            if previous > self.base
                && let Some(derived) = Rc::get_mut(values)
            {
                let expired = self.base - derived.base;
                let overlap = previous - self.base;
                self.extend_mean(derived, periods, overlap);
                // A bounded source cannot use history that has been evicted.
                let warm = periods.saturating_sub(1);
                derived.clear_means(warm.saturating_sub(expired)..warm.min(overlap));
                return values.clone();
            }
        }
        let mut derived = Self::new(self.limit);
        derived.base = self.base;
        self.extend_mean(&mut derived, periods, 0);
        let derived = Rc::new(derived);
        *cache = Some((periods, derived.clone()));
        derived
    }

    fn extend_mean(&self, output: &mut Self, periods: usize, offset: usize) {
        let start = offset.saturating_sub(periods.saturating_sub(1));
        let means = super::plot::averages(self.points.len() - start, periods, |i| self.points[start + i].1);
        output.extend(
            self.points
                .range(offset..)
                .zip(means.skip(offset - start))
                .map(|(p, m)| (p.0, m)),
        );
    }

    // Only complete summaries intersecting the newly invalid prefix change.
    fn clear_means(&mut self, range: Range<usize>) {
        if range.is_empty() {
            return;
        }
        for p in self.points.range_mut(range.clone()) {
            p.1 = f64::NAN;
        }
        let start = self.base + range.start;
        let end = self.base + range.end;
        let affected = |width: usize| {
            let first = self.base.div_ceil(width);
            (start / width).saturating_sub(first)..end.div_ceil(width).saturating_sub(first)
        };
        let count = self.blocks.len();
        for k in affected(BLOCK).take_while(|&i| i < count) {
            let i = (self.base.div_ceil(BLOCK) + k) * BLOCK;
            self.blocks[k] = self.scan(i..i + BLOCK);
        }
        let count = self.pages.len();
        for k in affected(PAGE).take_while(|&i| i < count) {
            let i = (self.base.div_ceil(PAGE) + k) * PAGE;
            self.pages[k] = self.summary_blocks(i..i + PAGE, false);
        }
        let buckets = self.buckets.get_mut();
        let slots = buckets.slots.len();
        if slots > 0 {
            for k in start / buckets.span..end.div_ceil(buckets.span) {
                buckets.slots[k % slots].0 = usize::MAX;
            }
        }
    }

    fn complete(&mut self, end: usize) {
        self.blocks.push_back(self.scan(end - BLOCK..end));
        if end.is_multiple_of(PAGE) && end - self.base >= PAGE {
            let page = self.summary_blocks(end - PAGE..end, false);
            self.pages.push_back(page);
        }
    }

    fn retain_latest(&mut self, limit: usize) {
        if let Some(ids) = &mut self.ids {
            let mut rows: Vec<_> = self.points.drain(..).zip(ids.drain(..)).collect();
            rows.sort_by(|a, b| a.0.0.total_cmp(&b.0.0));
            let skip = rows.len().saturating_sub(limit);
            for (point, id) in rows.into_iter().skip(skip) {
                self.points.push_back(point);
                ids.push_back(id);
            }
            return;
        }
        self.points.make_contiguous().sort_by(|a, b| a.0.total_cmp(&b.0));
        self.points.drain(..self.points.len().saturating_sub(limit));
    }

    fn scan(&self, range: Range<usize>) -> Summary {
        let mut summary = Summary::default();
        for i in range {
            summary.include(i, self);
        }
        summary
    }

    fn summary(&self, range: Range<usize>) -> Summary {
        self.summary_blocks(range, true)
    }

    fn summary_blocks(&self, range: Range<usize>, use_pages: bool) -> Summary {
        let first = range.start.div_ceil(BLOCK);
        let last = range.end / BLOCK;
        if first >= last {
            return self.scan(range);
        }
        let mut result = self.scan(range.start..first * BLOCK);
        let start = self.base.div_ceil(BLOCK);
        let mut i = first;
        const GROUP: usize = PAGE / BLOCK;
        while i < last {
            let b = if use_pages && i.is_multiple_of(GROUP) && last - i >= GROUP {
                let pos = i / GROUP - self.base.div_ceil(PAGE);
                i += GROUP;
                self.pages[pos]
            } else {
                i += 1;
                self.blocks[i - 1 - start]
            };
            if b.low != usize::MAX && (result.low == usize::MAX || self.at(b.low).1 < self.at(result.low).1) {
                result.low = b.low
            }
            if b.high != usize::MAX && (result.high == usize::MAX || self.at(b.high).1 > self.at(result.high).1) {
                result.high = b.high
            }
            if b.positive != usize::MAX
                && (result.positive == usize::MAX || self.at(b.positive).1 < self.at(result.positive).1)
            {
                result.positive = b.positive
            }
            result.gap = result.gap.min(b.gap);
        }
        for i in last * BLOCK..range.end {
            result.include(i, self);
        }
        result
    }

    /// Return only visible points. Buckets share boundaries with the retained index even
    /// when the first sample expires. Never create an edge across a group containing gaps.
    #[cfg(test)]
    fn project(&self, domain: Option<(f64, f64)>, buckets: usize, log: bool) -> Vec<(f64, f64)> {
        self.visible(domain, buckets, log, None, false).0
    }

    pub(super) fn range(&self, domain: Option<(f64, f64)>) -> Range<usize> {
        domain.map_or(0..self.points.len(), |(lo, hi)| {
            self.points.partition_point(|p| p.0 < lo)..self.points.partition_point(|p| p.0 <= hi)
        })
    }

    pub(super) fn row(&self, i: usize) -> Option<(f64, f64)> {
        self.points.get(i).copied()
    }

    pub(super) fn lookup(&self, x: f64, ordinal: usize) -> Option<(usize, f64)> {
        let i = self.points.partition_point(|p| p.0 < x) + ordinal;
        self.row(i).filter(|p| p.0 == x).map(|p| (i, p.1))
    }

    pub(super) fn visible(
        &self,
        domain: Option<(f64, f64)>,
        buckets: usize,
        log: bool,
        selected: Option<&ElementId>,
        source_indices: bool,
    ) -> (Vec<(f64, f64)>, Origin) {
        let range = self.range(domain);
        let normalize = |(x, y): (f64, f64)| (x, if log && y <= 0. { f64::NAN } else { y });
        if buckets == 0 || range.len() <= buckets.saturating_mul(2) {
            let start = range.start;
            return (
                self.points.range(range).copied().map(normalize).collect(),
                Origin {
                    start,
                    indices: Vec::new(),
                },
            );
        }
        let mut out = Vec::with_capacity(2 * buckets + 4);
        let track = source_indices || self.ids.is_some() || self.has_ties;
        let mut origin = Origin {
            start: range.start,
            indices: Vec::with_capacity(if track { out.capacity() } else { 0 }),
        };
        let selected = selected.and_then(|id| {
            let keys = self.ids.as_ref()?;
            if let Some(pos) = self.selected.get().and_then(|pos| pos.checked_sub(self.base))
                && keys.get(pos).and_then(Option::as_ref) == Some(id)
            {
                return range.contains(&pos).then_some(self.base + pos);
            }
            let pos = keys
                .range(range.clone())
                .position(|k| k.as_ref() == Some(id))
                .map(|i| i + range.start + self.base);
            self.selected.set(pos);
            pos
        });
        let mut emit = |i| {
            out.push(normalize(self.at(i)));
            if track {
                origin.indices.push(i - self.base);
            }
        };
        let span = range.len().div_ceil(buckets);
        // Preserve fine resolution near the threshold. Coarser groups can
        // use whole precomputed blocks.
        let span = if span < BLOCK {
            span
        } else {
            span.next_multiple_of(BLOCK)
        };
        let mut cached = self.buckets.borrow_mut();
        let reuse = span >= 16 && buckets <= 4096;
        if reuse && (cached.span != span || cached.slots.len() < buckets) {
            cached.span = span;
            cached.slots.clear();
            cached.slots.resize(buckets, (usize::MAX, Summary::default()));
        }
        let mut i = self.base + range.start;
        let end = self.base + range.end;
        let mut last = None;
        while i < end {
            let next = ((i / span + 1) * span).min(end);
            let b = if reuse && next - i == span {
                let slot = &mut cached.slots[(i / span) % buckets];
                if slot.0 != i {
                    *slot = (i, self.summary(i..next));
                }
                slot.1
            } else {
                self.summary(i..next)
            };
            let low = if log { b.positive } else { b.low };
            let mut indices = [
                if last.is_none() { i } else { usize::MAX },
                low,
                b.high,
                selected.filter(|&j| j >= i && j < next).unwrap_or(usize::MAX),
                if next == end { end - 1 } else { usize::MAX },
            ];
            indices.sort_unstable();
            let mut cursor = i;
            let gap = |summary: Summary| {
                if log && summary.low != usize::MAX && self.at(summary.low).1 <= 0. {
                    summary.gap.min(summary.low)
                } else {
                    summary.gap
                }
            };
            // Insert a separator only at an actual missing observation. Keep the first
            // one between consecutive retained points, even across bucket boundaries.
            let check = gap(b) != usize::MAX;
            for j in indices {
                if j == usize::MAX || last == Some(j) {
                    continue;
                }
                if check && cursor < j {
                    let missing = gap(self.summary(cursor..j));
                    if missing != usize::MAX {
                        emit(missing);
                    }
                }
                emit(j);
                last = Some(j);
                cursor = j + 1;
            }
            if check && cursor < next {
                let missing = gap(self.summary(cursor..next));
                if missing != usize::MAX {
                    emit(missing);
                }
            }
            i = next;
        }
        (out, origin)
    }

    // Join sorted observations in one forward pass. Missing keys leave the
    // next field intact, equal keys consume one occurrence at a time.
    pub(super) fn join(&self, domain: Option<(f64, f64)>) -> impl FnMut(f64) -> f64 + '_ {
        let mut range = self.range(domain);
        move |x| {
            while range.start < range.end && self.points[range.start].0 < x {
                range.start += 1;
            }
            if range.start < range.end && self.points[range.start].0 == x {
                let value = self.points[range.start].1;
                range.start += 1;
                value
            } else {
                f64::NAN
            }
        }
    }
    pub(super) fn occurrence(&self, i: usize) -> usize {
        let x = self.points[i].0;
        if i > 0 && self.points[i - 1].0 == x {
            i - self.points.partition_point(|p| p.0 < x)
        } else {
            0
        }
    }
    pub(super) fn has_ties(&self) -> bool {
        self.has_ties
    }
    pub(super) fn id(&self, index: usize) -> Option<&ElementId> {
        self.ids.as_ref()?.get(index)?.as_ref()
    }
    pub(super) fn keyed(&self) -> bool {
        self.ids.is_some()
    }
}

pub(super) struct Origin {
    pub(super) start: usize,
    pub(super) indices: Vec<usize>,
}
impl Origin {
    pub(super) fn at(&self, i: usize) -> usize {
        self.indices.get(i).copied().unwrap_or(self.start + i)
    }
    pub(super) fn sampled(&self) -> bool {
        !self.indices.is_empty()
    }
}

// GPUI's cached views need an explicit invalidation when a data source or a linked
// viewport changes. Dropping the chart drops its subscriptions with its scoped state.
pub(super) fn watch<T: 'static>(id: &ElementId, source: &Entity<T>, window: &mut Window, cx: &mut App) {
    let owner = window.current_view();
    window.with_global_id(id.clone(), |_, window| {
        window.with_global_id(ElementId::View(source.entity_id()), |key, window| {
            window.with_element_state(key, |old: Option<(EntityId, Subscription)>, _| {
                let state = old
                    .filter(|p| p.0 == owner)
                    .unwrap_or_else(|| (owner, cx.observe(source, move |_, cx| cx.notify(owner))));
                ((), state)
            })
        })
    });
}

#[cfg(test)]
mod tests {
    use super::Samples;

    #[test]
    fn rolling_extrema_survive_wraparound_and_partial_blocks() {
        for n in [1, 63, 64, 65, 129, 503, 4096] {
            let mut data = Samples::new(Some(n));
            for i in 0..(n + 420) {
                let y = ((i * 71) % 103) as f64 - 46.;
                data.extend([(i, y)]);
                if i < n || i % 11 != 0 {
                    continue;
                }
                let domain = (i.saturating_sub(n * 3 / 4) as f64, i as f64);
                let full = data.project(Some(domain), 0, false);
                let overview = data.project(Some(domain), 2, false);
                assert_eq!(overview.first(), full.first());
                assert_eq!(overview.last(), full.last());
                assert!(overview.windows(2).all(|pair| pair[0].0 < pair[1].0));
                for log in [true, false] {
                    let range =
                        |b| treen_base::chart::extent(data.project(Some(domain), b, log).into_iter().map(|p| p.1));
                    assert_eq!(range(2), range(0), "{i} {n}");
                }
            }
        }
    }

    #[test]
    fn late_samples_sort_stably_and_gaps_break_dense_runs() {
        let mut data = Samples::new(Some(256));
        data.extend((0..300).map(|i| (i, if i == 117 { None } else { Some(i) })));
        data.extend([(f64::NAN, 8.), (99., 4.), (60., 9.), (99., 5.)]);
        assert_eq!(data.points.len(), 256);
        assert_eq!(
            data.project(Some((99., 99.)), 0, false),
            [(99., 99.), (99., 4.), (99., 5.)]
        );
        assert!(data.project(None, 1, false).iter().any(|p| p.1.is_nan()));
        assert!(data.project(Some((991., 999.)), 2, false).is_empty());
        let mut zero = Samples::new(Some(0));
        assert!(!zero.extend([(0, 1)]));
    }

    #[test]
    fn large_out_of_order_batches_keep_only_the_bounded_tail_and_stable_ties() {
        let mut data = Samples::new(Some(128));
        data.extend((0..100_000).map(|i| ((i ^ 1) / 3, i)));
        let mut expected: Vec<_> = (0..100_000).map(|i| ((i ^ 1) / 3, i)).collect();
        expected.sort_by_key(|p| p.0);
        let tail = expected
            .into_iter()
            .rev()
            .take(128)
            .rev()
            .map(|(x, y)| (x as f64, y as f64))
            .collect::<Vec<_>>();
        assert_eq!(data.project(None, 0, false), tail);
        assert!(data.points.capacity() <= 256);
        data.extend([(100_000, 900_000)]);
        assert_eq!(data.project(None, 1, false).last(), Some(&(100_000., 900_000.)));
    }

    #[test]
    fn page_boundaries_agree_with_full_scans_after_rotation_and_late_reindexing() {
        let mut data = Samples::new(Some(8200));
        data.extend((0..16519).map(|i| {
            (
                i,
                if i % 541 == 0 {
                    f64::NAN
                } else {
                    (i * 71 % 157) as f64 - 56.
                },
            )
        }));
        for batch in [vec![], vec![(14544, 0.25), (13534, -700.), (12455, 400.)]] {
            data.extend(batch);
            assert!(data.pages.len() >= 15);
            for from in [0, 1, 65, 511, 512, 513, 1500] {
                let range = data.base + from..data.base + 8101;
                let a = data.summary(range.clone());
                let b = data.scan(range);
                assert_eq!((a.low, a.high, a.positive, a.gap), (b.low, b.high, b.positive, b.gap));
            }
        }
    }

    #[test]
    fn huge_history_queries_bound_geometry_and_preserve_a_single_peak() {
        let mut data = Samples::new(None);
        data.extend((0..100_000).map(|i| (i, if i == 64_135 { 1000 } else { 0 })));
        let overview = data.project(None, 256, false);
        assert!(overview.len() <= 514);
        assert!(overview.contains(&(64_135., 1000.)));
        assert_eq!(
            data.project(Some((64_134., 64_136.)), 256, false),
            [(64_134., 0.), (64_135., 1000.), (64_136., 0.)]
        );
    }

    #[test]
    fn cached_buckets_and_averages_survive_eviction_replacement_and_late_data() {
        let mut s = Samples::new(Some(4096));
        s.extend((0..4096).map(|i| (i, i)));
        let _ = s.project(Some((0., 3200.)), 80, false);
        assert!((s.average(3).row(4095).unwrap().1 - 4094.).abs() < 1e-7);
        s.extend([(4096, 6000)]);
        assert!((s.average(3).row(4095).unwrap().1 - (4094. + 4095. + 6000.) / 3.).abs() < 1e-7);
        s.extend([(329, 9000)]);
        let points = s.project(Some((200., 3400.)), 80, false);
        assert!(points.contains(&(329., 9000.)));
        let mut rebuilt = Samples::new(None);
        rebuilt.extend(s.points.iter().copied());
        assert_eq!(points, rebuilt.project(Some((200., 3400.)), 80, false));
    }

    #[test]
    fn rolling_means_match_recomputation_through_page_and_bucket_boundaries() {
        for period in [1, 7, 67, 515, 4100] {
            let mut data = Samples::new(Some(4096));
            let mut end = 0;
            for count in [4096, 1, 63, 447, 1, 49, 1700, 3700, 4400] {
                data.extend((end..end + count).map(|x| (x, (x % 31 != 0).then_some(x % 47))));
                end += count;
                let mean = data.average(period);
                let mut fresh = Samples::new(None);
                fresh.extend(data.points.iter().copied());
                let other = fresh.average(period);
                assert_eq!(mean.points.len(), other.points.len());
                for (&(x, a), &(y, b)) in mean.points.iter().zip(&other.points) {
                    assert!(
                        x == y && (a.is_nan() && b.is_nan() || (a - b).abs() < 1e-8),
                        "p={period} x={x} {a} {b}"
                    );
                }
                let query = |samples: &Samples| {
                    samples
                        .project(None, 80, false)
                        .into_iter()
                        .map(|(x, y)| (x as usize, y.is_nan()))
                        .collect::<Vec<_>>()
                };
                let mut rebuilt = Samples::new(None);
                rebuilt.base = mean.base;
                rebuilt.extend(mean.points.iter().copied());
                assert_eq!(query(&mean), query(&rebuilt));
            }
        }
    }
}
