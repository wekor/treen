//! Shared measurements for embedded, fixed-header and paged tables.

use std::ops::Range;

use gpui::{App, Pixels, px};
use treen_theme::{ActiveTheme as _, Theme};

use super::{Column, DataTable, scrollbar};

impl<T, K> Column<T, K> {
    // Recompute the sort affordance when a theme changes while this table stays open.
    fn min_width(&self, theme: &Theme) -> Pixels {
        if self.sortable {
            self.width + theme.controls().xs.height + theme.space().xxs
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
        minimum.max(theme.controls().sm.height + theme.space().xs * 2.)
    }

    /// Return the full height before the parent constrains the viewport.
    pub fn content_height(&self, cx: &App) -> Pixels {
        let room = self.room.get();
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
        ((self.room.get() - self.min_width(theme)).max(Pixels::ZERO) / growing as f32).floor()
    }

    pub(super) fn columns(&self, theme: &Theme) -> ColumnLayout {
        let extra = self.extra_each(theme);
        let widths = self
            .cols
            .iter()
            .map(|c| c.min_width(theme) + if c.fixed { Pixels::ZERO } else { extra })
            .collect();
        ColumnLayout::new(
            widths,
            self.room.get(),
            self.named_first(),
            self.cols.last().is_some_and(|c| c.pinned),
        )
    }
}

/// Leave room for the sort button when the theme increases its height.
pub(super) fn head_height(theme: &Theme) -> Pixels {
    theme
        .metrics()
        .table_header_height
        .max(theme.controls().xs.height + theme.space().xs * 2.)
}

/// Reserve enough space for an empty state with a hint.
pub(super) const EMPTY_ROWS: usize = 3;

/// The header and all rows share the same partition of columns in reading order.
/// Only the middle section scrolls horizontally, with the same handle on each row.
pub(super) struct ColumnLayout {
    pub(super) widths: Vec<Pixels>,
    pub(super) middle: Range<usize>,
    pub(super) overflow: bool,
}

impl ColumnLayout {
    pub(super) fn new(widths: Vec<Pixels>, room: Pixels, first: usize, pin_last: bool) -> Self {
        let n = widths.len();
        let overflow = room > px(0.) && widths.iter().copied().sum::<Pixels>() > room;
        let mut middle = 0..n;
        if overflow {
            // A narrow window still needs a scrollable viewport. Release the trailing actions
            // first, then the leading columns if even those would occupy the whole width.
            let left = (first + 1).min(n);
            let leading: Pixels = widths[..left].iter().copied().sum();
            if left < n && leading < room {
                middle.start = left;
                if pin_last && left + 1 < n && leading + widths[n - 1] < room {
                    middle.end -= 1;
                }
            }
        }
        Self {
            widths,
            middle,
            overflow,
        }
    }

    pub(super) fn leading(&self) -> Pixels {
        self.widths[..self.middle.start].iter().copied().sum()
    }
}

pub(super) fn scrollbar_height(overflow: bool) -> Pixels {
    if overflow { scrollbar::HORIZONTAL_ROOM } else { px(0.) }
}
