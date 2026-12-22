//! Constructors for GPUI flex containers.

use crate::ActiveTheme as _;
use gpui::*;

/// A row of controls centered on the cross axis.
pub fn h_flex() -> Div {
    div().flex().flex_row().items_center()
}

/// A column whose children use the available width.
pub fn v_flex() -> Div {
    div().flex().flex_col()
}

/// A fixed-width group that can shrink to fit a narrower parent.
pub fn filter_box(width: Pixels, min_width: Pixels) -> Div {
    div().w(width).flex_shrink_1().min_w(min_width)
}

/// Fill missing cells to keep equal column widths on a partial row.
pub fn abreast(lines: Vec<AnyElement>, across: usize, cx: &App) -> Div {
    let missing = across.saturating_sub(lines.len());
    div()
        .flex()
        .gap(cx.theme().space().xxl)
        .children(lines.into_iter().map(|l| div().flex_1().min_w_0().child(l)))
        .children((0..missing).map(|_| div().flex_1()))
}
