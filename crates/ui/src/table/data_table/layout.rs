//! Shared measurements for embedded, fixed-header and paged tables.

use std::ops::Range;

use gpui::{App, Pixels, Window, px};
use treen_base::table::CellFocus;
use treen_theme::{ActiveTheme as _, Theme};

use super::{Column, DataTable, scrollbar};

impl<T, K> Column<T, K> {
    // Recompute the sort affordance when a theme changes while this table stays open.
    fn min_width(&self, theme: &Theme) -> Pixels {
        if self.sortable {
            self.width + theme.controls().xs.height + theme.space().s2
        } else {
            self.width
        }
    }
}

impl<T, K> DataTable<T, K> {
    pub(super) fn row_height(&self, theme: &Theme) -> Pixels {
        let metrics = theme.metrics();
        let minimum = if self.density == super::RowDensity::Compact {
            metrics.table_compact_row_height
        } else {
            metrics.table_row_height
        };
        minimum.max(theme.controls().sm.height + theme.space().s4 * 2.)
    }

    /// Return the full height before the parent constrains the viewport.
    pub fn content_height(&self, cx: &App) -> Pixels {
        let room = self.room;
        let theme = cx.theme();
        let overflows = room > Pixels::ZERO && self.min_width(theme) > room;
        self.height_for(self.rendered_row_count(), overflows, theme)
    }

    pub(super) fn height_for(&self, rows: usize, overflow: bool, theme: &Theme) -> Pixels {
        let rows = if rows == 0 { EMPTY_ROWS } else { rows };
        head_height(theme) + self.row_height(theme) * rows as f32 + scrollbar_height(overflow)
    }

    pub(super) fn min_width(&self, theme: &Theme) -> Pixels {
        self.cols.iter().map(|column| column.min_width(theme)).sum()
    }

    fn named_first(&self) -> usize {
        self.cols.iter().position(|c| !c.title.is_empty()).unwrap_or(0)
    }

    fn extra_each(&self, theme: &Theme) -> Pixels {
        let growing = self.cols.iter().filter(|c| !c.fixed).count();
        if growing == 0 {
            return Pixels::ZERO;
        }
        ((self.room - self.min_width(theme)).max(Pixels::ZERO) / growing as f32).floor()
    }

    pub(super) fn columns(&self, theme: &Theme) -> ColumnLayout {
        let extra = self.extra_each(theme);
        let widths = self
            .cols
            .iter()
            .map(|c| c.min_width(theme) + if c.fixed { Pixels::ZERO } else { extra });
        ColumnLayout::new(
            widths,
            self.room,
            self.named_first(),
            self.cols.last().is_some_and(|c| c.pinned),
            -self.x.offset().x,
        )
    }
}

/// Leave room for the sort button when the theme increases its height.
pub(super) fn head_height(theme: &Theme) -> Pixels {
    theme
        .metrics()
        .table_header_height
        .max(theme.controls().xs.height + theme.space().s4 * 2.)
}

/// Reserve enough space for an empty state with a hint.
pub(super) const EMPTY_ROWS: usize = 3;

/// The header and all rows share the same partition of columns in reading order.
/// Only the middle section scrolls horizontally, with the same handle on each row.
pub(super) struct ColumnLayout {
    // Cumulative edges include the end of the last column. Every row uses the same
    // widths, visible range and spacer sizes, including the header and totals.
    edges: Vec<Pixels>,
    pub(super) middle: Range<usize>,
    pub(super) visible: Range<usize>,
    // A disjoint second span is only needed on the frame when focus enters.
    retained: Option<Range<usize>>,
    pub(super) overflow: bool,
}

impl ColumnLayout {
    pub(super) fn retain_focus(&mut self, focus: &mut CellFocus, window: &mut Window, cx: &App) {
        if let Some(previous) = focus.prepare(self.overflow, &self.visible, &self.middle, window, cx) {
            self.retain(previous);
        }
    }

    pub(super) fn new(
        widths: impl IntoIterator<Item = Pixels>,
        room: Pixels,
        first: usize,
        pin_last: bool,
        scroll_left: Pixels,
    ) -> Self {
        let widths = widths.into_iter();
        let mut edges = Vec::with_capacity(widths.size_hint().0 + 1);
        let mut total = Pixels::ZERO;
        edges.push(total);
        for width in widths {
            total += width.max(Pixels::ZERO);
            edges.push(total);
        }
        let n = edges.len() - 1;
        let overflow = room > Pixels::ZERO && total > room;
        let mut middle = 0..n;
        if overflow {
            // Keep a scrollable viewport. Release the trailing actions first,
            // then the leading columns if they would occupy the whole width.
            let left = (first + 1).min(n);
            if left < n && edges[left] < room {
                middle.start = left;
                if pin_last && left + 1 < n && edges[left] + (total - edges[n - 1]) < room {
                    middle.end -= 1;
                }
            }
        }
        let visible = if overflow {
            Self::visible_columns(&edges, &middle, total - room, scroll_left)
        } else {
            middle.clone()
        };
        Self {
            edges,
            middle,
            visible,
            retained: None,
            overflow,
        }
    }

    fn visible_columns(edges: &[Pixels], middle: &Range<usize>, overflow: Pixels, scroll_left: Pixels) -> Range<usize> {
        // Replacing a single cell with a spacer saves no elements. If neither
        // edge can hide two complete columns, keep the same cells while scrolling.
        if middle.len() < 3 {
            return middle.clone();
        }
        let left = edges[middle.start];
        let right = edges[middle.end];
        if edges[middle.start + 2] - left > overflow && right - edges[middle.end - 2] > overflow {
            return middle.clone();
        }
        // The scroll handle may still have its old offset after a resize.
        let offset = scroll_left.clamp(Pixels::ZERO, overflow);
        let start = (left + offset).floor();
        let end = (right - (overflow - offset)).ceil();
        let starts = &edges[middle.clone()];
        let ends = &edges[middle.start + 1..=middle.end];
        let first = ends.partition_point(|&x| x <= start);
        let last = starts.partition_point(|&x| x < end);
        middle.start + first..middle.start + last
    }

    // Preserve both ends of a jump while locating a newly focused control.
    // Keep the spans in reading order without building columns in the gap.
    pub(super) fn retain(&mut self, previous: Range<usize>) {
        let previous = previous.start.max(self.middle.start)..previous.end.min(self.middle.end);
        if previous.is_empty() {
            return;
        }
        if previous.end < self.visible.start {
            self.retained = Some(std::mem::replace(&mut self.visible, previous));
        } else if self.visible.end < previous.start {
            self.retained = Some(previous);
        } else {
            self.visible.start = self.visible.start.min(previous.start);
            self.visible.end = self.visible.end.max(previous.end);
        }
    }

    pub(super) fn ranges(&self) -> impl Iterator<Item = Range<usize>> + '_ {
        std::iter::once(&self.visible).chain(&self.retained).cloned()
    }

    pub(super) fn width(&self, range: Range<usize>) -> Pixels {
        self.edges[range.end] - self.edges[range.start]
    }

    pub(super) fn leading(&self) -> Pixels {
        self.edges[self.middle.start]
    }
}

pub(super) fn scrollbar_height(overflow: bool) -> Pixels {
    if overflow { scrollbar::HORIZONTAL_ROOM } else { px(0.) }
}
