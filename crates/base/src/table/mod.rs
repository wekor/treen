//! Table semantics shared by static and virtualized layouts.
//! Indices are zero-based. Counts include the header and all off-screen rows.

mod focus;
mod navigation;
#[cfg(test)]
mod tests;

pub use focus::CellFocus;
use gpui::{
    Div, ElementId, InteractiveElement, Role, SharedString, Stateful, StatefulInteractiveElement, accesskit, div,
};
pub(super) use navigation::bind_keys;
pub use navigation::{OnRowRequest, RowCommand, RowNavigation, RowRequest, navigable};

/// A table with its full logical dimensions, independent of the viewport.
pub fn table(id: impl Into<ElementId>, rows: usize, columns: usize) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Table)
        .aria_row_count(rows)
        .aria_column_count(columns)
}

/// Mark a loading table busy and expose the host's translated description.
pub fn loading(table: Stateful<Div>, description: impl Into<SharedString>) -> Stateful<Div> {
    table
        .aria_description(description.into())
        .a11y_synthetic_children(|tree| tree.parent_node().set_busy())
}

/// Expose the same sort direction used by [next_sort] on a column heading.
pub fn sorted(header: Stateful<Div>, descending: bool) -> Stateful<Div> {
    header.a11y_synthetic_children(move |tree| {
        tree.parent_node().set_sort_direction(if descending {
            accesskit::SortDirection::Descending
        } else {
            accesskit::SortDirection::Ascending
        });
    })
}

/// A header or body containing consecutive rows.
pub fn row_group(id: impl Into<ElementId>) -> Stateful<Div> {
    div().id(id).role(Role::RowGroup)
}

/// A row at its absolute position in the table.
pub fn row(id: impl Into<ElementId>, index: usize) -> Stateful<Div> {
    div().id(id).role(Role::Row).aria_row_index(index)
}

/// A column heading, including one with a custom control.
pub fn column_header(id: impl Into<ElementId>, index: usize) -> Stateful<Div> {
    div().id(id).role(Role::ColumnHeader).aria_column_index(index)
}

/// A data cell at its logical column, including pinned columns.
pub fn cell(id: impl Into<ElementId>, index: usize) -> Stateful<Div> {
    div().id(id).role(Role::Cell).aria_column_index(index)
}

/// Cycle through descending, ascending and the original order.
pub fn next_sort<B: PartialEq>(sort: Option<(B, bool)>, by: B) -> Option<(B, bool)> {
    match sort {
        Some((b, true)) if b == by => Some((by, false)),
        Some((b, false)) if b == by => None,
        _ => Some((by, true)),
    }
}

/// Stably sort numeric values and keep missing values last in both directions.
pub fn sort_by_figure<T>(rows: &mut [T], key: impl Fn(&T) -> Option<f64>, most_first: bool) {
    rows.sort_by(|a, b| match (key(a), key(b)) {
        (Some(x), Some(y)) if most_first => y.total_cmp(&x),
        (Some(x), Some(y)) => x.total_cmp(&y),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });
}
