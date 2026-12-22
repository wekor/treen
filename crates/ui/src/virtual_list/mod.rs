//! Bounded lists use the same vertical thumb as tables.

use super::scrollbar;
use gpui::*;
use treen_base::VirtualList;

/// Keep one [`VirtualList`] per viewport. Give each uniform row the same height, or
/// use [`VirtualList::measured`] for rows sized by their content.
pub fn virtual_list<E: IntoElement>(
    id: impl Into<ElementId>,
    count: usize,
    list: &VirtualList,
    row: impl Fn(usize, &mut Window, &mut App) -> E + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .size_full()
        .overflow_hidden()
        .child(list.render("items", count, row).size_full())
        .child(scrollbar::vertical(list, px(0.), px(0.)))
}
