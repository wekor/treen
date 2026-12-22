//! Shared device samples for the virtual list and data table.

use treen::Badge;
use treen::gpui::IntoElement;

use crate::tr;

pub(super) const COUNT: usize = 100_000;
pub(super) const PAGE_ROWS: usize = 200;

pub(super) fn status(index: usize) -> impl IntoElement {
    if index.is_multiple_of(3) {
        Badge::secondary().label(tr("pending"))
    } else {
        Badge::success().label(tr("done"))
    }
}
