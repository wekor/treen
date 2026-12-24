//! Table semantics shared by static and virtualized layouts.
//! Indices are zero-based. Counts include the header and all off-screen rows.

mod navigation;
#[cfg(test)]
mod tests;

use gpui::{Div, ElementId, InteractiveElement, Role, Stateful, StatefulInteractiveElement, div};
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
