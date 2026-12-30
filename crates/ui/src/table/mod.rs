//! Use Table for a fixed layout, DataTable for a list with shared columns, sorting and scrolling.
//! Both leave the surrounding surface and pagination to the parent view.

mod data_table;

use super::scrollbar;
use crate::ActiveTheme as _;
pub use data_table::*;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, ElementId, InteractiveElement as _, IntoElement, ParentElement, Pixels, Refineable as _,
    RenderOnce, ScrollHandle, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div, px, relative,
};
use treen_base::table as semantics;

/// A cell receives its column index from the row.
pub trait TableCellElement: IntoElement {
    /// Assign the zero-based column position used by assistive technology.
    fn column_index(self, ix: usize) -> Self;
}

/// Header and body share one zero-based row sequence in the accessibility tree.
pub trait TableSection: IntoElement {
    /// Return the rows in display order.
    fn rows(&self) -> &[TableRow];
    /// Set the first row index in the table's accessibility tree.
    fn start_at(self, first_row: usize) -> Self;
}

macro_rules! styled_parent {
    ($t:ty) => {
        impl Styled for $t {
            fn style(&mut self) -> &mut StyleRefinement {
                &mut self.style
            }
        }
    };
}

/// A table whose sections share row and column indices.
#[derive(IntoElement)]
#[must_use]
pub struct Table {
    id: ElementId,
    rows: usize,
    columns: usize,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl Default for Table {
    fn default() -> Self {
        Self::new()
    }
}

impl Table {
    /// Create an empty table.
    pub fn new() -> Self {
        Self {
            id: "table".into(),
            rows: 0,
            columns: 0,
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }

    /// Assign an identity when placing sibling tables under the same parent.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Append a section and assign consecutive row indices.
    pub fn child(mut self, part: impl TableSection) -> Self {
        let start = self.rows;
        self.rows += part.rows().len();
        for row in part.rows() {
            self.columns = self.columns.max(row.cells.len());
        }
        self.children.push(part.start_at(start).into_any_element());
        self
    }
}

styled_parent!(Table);

impl RenderOnce for Table {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let mut element = semantics::table(self.id, self.rows, self.columns)
            .w_full()
            .text_sm()
            .line_height(gpui::rems(1.25))
            .overflow_hidden();
        element.style().refine(&self.style);
        element.children(self.children)
    }
}

/// A group of header rows separated from the body by a bottom border.
#[derive(IntoElement)]
#[must_use]
pub struct TableHeader {
    ix: usize,
    style: StyleRefinement,
    rows: Vec<TableRow>,
}

impl Default for TableHeader {
    fn default() -> Self {
        Self::new()
    }
}

impl TableHeader {
    /// Create an empty header section.
    pub fn new() -> Self {
        Self {
            ix: 0,
            style: StyleRefinement::default(),
            rows: Vec::new(),
        }
    }

    /// Append a row of column headings.
    pub fn child(mut self, row: TableRow) -> Self {
        self.rows.push(row);
        self
    }
}

styled_parent!(TableHeader);

impl TableSection for TableHeader {
    fn rows(&self) -> &[TableRow] {
        &self.rows
    }

    fn start_at(mut self, first_row: usize) -> Self {
        self.ix = first_row;
        self
    }
}

impl RenderOnce for TableHeader {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut element = semantics::row_group(("table-header", self.ix))
            .w_full()
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(cx.theme().foreground)
            .border_b_1()
            .border_color(cx.theme().border);
        element.style().refine(&self.style);
        element.children(section_rows(self.rows, self.ix))
    }
}

/// A group of body rows.
#[derive(IntoElement)]
#[must_use]
pub struct TableBody {
    ix: usize,
    style: StyleRefinement,
    rows: Vec<TableRow>,
}

impl Default for TableBody {
    fn default() -> Self {
        Self::new()
    }
}

impl TableBody {
    /// Create an empty body section.
    pub fn new() -> Self {
        Self {
            ix: 0,
            style: StyleRefinement::default(),
            rows: Vec::new(),
        }
    }

    /// Append a body row.
    pub fn child(mut self, row: TableRow) -> Self {
        self.rows.push(row);
        self
    }

    /// Append body rows in display order.
    pub fn children(mut self, rows: impl IntoIterator<Item = TableRow>) -> Self {
        self.rows.extend(rows);
        self
    }
}

styled_parent!(TableBody);

impl TableSection for TableBody {
    fn rows(&self) -> &[TableRow] {
        &self.rows
    }

    fn start_at(mut self, first_row: usize) -> Self {
        self.ix = first_row;
        self
    }
}

impl RenderOnce for TableBody {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let mut element = semantics::row_group(("table-body", self.ix)).w_full();
        element.style().refine(&self.style);
        element.children(section_rows(self.rows, self.ix))
    }
}

/// A row of cells with a separator between adjacent rows.
#[derive(IntoElement)]
#[must_use]
pub struct TableRow {
    ix: usize,
    ruled: bool,
    id: Option<ElementId>,
    style: StyleRefinement,
    cells: Vec<AnyElement>,
}

impl Default for TableRow {
    fn default() -> Self {
        Self::new()
    }
}

impl TableRow {
    /// Create an empty row.
    pub fn new() -> Self {
        Self {
            ix: 0,
            ruled: false,
            id: None,
            style: StyleRefinement::default(),
            cells: Vec::new(),
        }
    }

    /// Set a stable identity for a row that can move within the table.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Append a cell and assign its column index.
    pub fn child(mut self, cell: impl TableCellElement) -> Self {
        let ix = self.cells.len();
        self.cells.push(cell.column_index(ix).into_any_element());
        self
    }

    /// Append cells in column order.
    pub fn children<C: TableCellElement>(mut self, cells: impl IntoIterator<Item = C>) -> Self {
        for cell in cells {
            self = self.child(cell);
        }
        self
    }
}

styled_parent!(TableRow);

fn section_rows(rows: Vec<TableRow>, first_row: usize) -> impl Iterator<Item = TableRow> {
    rows.into_iter().enumerate().map(move |(i, mut row)| {
        row.ix = first_row + i;
        row.ruled = i > 0;
        row
    })
}

impl RenderOnce for TableRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.unwrap_or_else(|| ("table-row", self.ix).into());
        let hover = cx.theme().muted.opacity(0.5);
        let mut element = semantics::row(id, self.ix)
            .w_full()
            .flex()
            .border_color(cx.theme().border)
            .hover(|style| style.bg(hover))
            .when(self.ruled, |r| r.border_t_1());
        element.style().refine(&self.style);
        element.children(self.cells)
    }
}

macro_rules! cell {
    ($t:ident, $base:ident, $id:literal, $header:literal, $doc:literal) => {
        #[doc = $doc]
        #[derive(IntoElement)]
        pub struct $t {
            ix: usize,
            right: bool,
            style: StyleRefinement,
            children: Vec<AnyElement>,
        }

        impl Default for $t {
            fn default() -> Self {
                Self::new()
            }
        }

        impl $t {
            /// Create an empty cell whose width can be set with GPUI styles.
            pub fn new() -> Self {
                Self {
                    ix: 0,
                    right: false,
                    style: StyleRefinement::default(),
                    children: Vec::new(),
                }
            }

            /// Align the cell content to the right.
            pub fn text_right(mut self) -> Self {
                self.right = true;
                self
            }
        }

        styled_parent!($t);

        impl ParentElement for $t {
            fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
                self.children.extend(elements);
            }
        }

        impl TableCellElement for $t {
            fn column_index(mut self, ix: usize) -> Self {
                self.ix = ix;
                self
            }
        }

        impl RenderOnce for $t {
            fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
                let mut element = semantics::$base(($id, self.ix), self.ix)
                    .flex()
                    .items_center()
                    .min_w_0()
                    .overflow_hidden()
                    // Cells without explicit widths share the available space.
                    .when(self.style.size.width.is_none(), |c| {
                        c.flex_shrink_1().flex_basis(relative(1.))
                    })
                    .when_else(
                        $header,
                        |c| {
                            c.h(cx.theme().metrics().table_header_height)
                                .px(cx.theme().space().s8)
                        },
                        |c| c.p(cx.theme().space().s8),
                    )
                    .when(self.right, |c| c.justify_end());
                element.style().refine(&self.style);
                element.children(self.children)
            }
        }
    };
}

cell!(
    TableHead,
    column_header,
    "table-head",
    true,
    "A column's title in the header."
);
cell!(TableCell, cell, "table-cell", false, "A row's cell.");

/// Set a minimum cell width and optionally share extra space with other growing cells.
pub fn column_width<E: Styled>(e: E, width: impl Into<Pixels>, grows: bool) -> E {
    let width = width.into();
    let e = e.w(width).min_w(width);
    if grows { e.flex_grow(1.) } else { e.flex_none() }
}

/// Create a table with a minimum width, typically the sum of its column widths.
pub fn with_min_width(min_width: impl Into<Pixels>) -> Table {
    Table::new().min_w(min_width.into())
}

/// Create an empty header section.
pub fn header() -> TableHeader {
    TableHeader::new()
}

/// Create a row sized to its cells. Use `.min_h(...)` to reserve extra room.
pub fn row() -> TableRow {
    TableRow::new()
}

/// Keep the horizontal scrollbar visible when columns overflow. The ID preserves the offset.
pub fn horizontal_scroll(id: impl Into<ElementId>, table: impl IntoElement, window: &mut Window) -> Div {
    let id: ElementId = id.into();
    let scroll = window.with_global_id(id.clone(), |id, window| {
        window.with_element_state(id, |previous: Option<ScrollHandle>, _| {
            let scroll = previous.unwrap_or_default();
            (scroll.clone(), scroll)
        })
    });
    div()
        .relative()
        .w_full()
        .child(
            div()
                .id(id.clone())
                .w_full()
                .overflow_x_scroll()
                // Leave vertical gestures to the containing page.
                .restrict_scroll_to_axis()
                .track_scroll(&scroll)
                // Reserve space for the bar when the previous layout overflowed.
                .when(scroll.max_offset().x > px(0.), |d| d.pb(scrollbar::HORIZONTAL_ROOM))
                .child(table),
        )
        .child(
            div()
                .absolute()
                .inset_0()
                .id((id, "bar"))
                .child(scrollbar::horizontal(&scroll, px(0.), None)),
        )
}

#[cfg(test)]
mod tests {
    use super::{TableRow, section_rows};

    #[test]
    fn basic_rows_fit_their_header_or_body_cells() {
        use super::{Table, TableBody, TableCell, TableHead, header, row};
        use gpui::{Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px};

        struct Sample;
        impl Render for Sample {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .w(px(240.))
                    .child(
                        Table::new()
                            .child(header().child(row().child(TableHead::new().child("Name"))))
                            .child(TableBody::new().child(row().child(TableCell::new().child("File")))),
                    )
                    .on_children_prepainted(|tables, _, _| {
                        // Header, divider and one line of text with 8 px padding on each side.
                        assert_eq!(tables[0].size.height, px(40. + 1. + 20. + 16.));
                    })
            }
        }
        let mut app = crate::tests::themed_app();
        let (_, cx) = app.add_window_view(|_, _| Sample);
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    #[test]
    fn changing_numbers_keeps_column_edges_and_inherited_font_features() {
        use super::{Column, DataTable, Table, TableBody, TableCell, new, row, set_rows};
        use crate::ActiveTheme as _;
        use gpui::*;

        struct Sample {
            value: usize,
            table: Entity<DataTable<usize>>,
        }

        fn marker(name: &'static str) -> impl IntoElement {
            let probe = canvas(
                |_, w, cx| assert_eq!(w.text_style().font_features, cx.theme().font().features),
                |_, _, _, _| {},
            );
            div()
                .debug_selector(move || name.into())
                .size(px(8.))
                .child(probe.size_full())
        }

        impl Render for Sample {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                div()
                    .w(px(240.))
                    .h(px(200.))
                    .font_features(cx.theme().font().features.clone())
                    .child(
                        Table::new().child(
                            TableBody::new().child(
                                row()
                                    .child(TableCell::new().text_right().child(self.value.to_string()))
                                    .child(TableCell::new().child(marker("basic"))),
                            ),
                        ),
                    )
                    .child(self.table.clone())
            }
        }

        let mut app = crate::tests::themed_app();
        let (view, cx) = app.add_window_view(|_, cx| {
            let columns = vec![
                Column::new("Count", 120., |v: &usize, _| v.to_string().into_any_element()).right(),
                Column::new("Next", 120., |_, _| marker("data").into_any_element()),
            ];
            let table = new(columns, ("Empty", None), cx);
            set_rows(&table, vec![0], cx);
            Sample { value: 0, table }
        });
        let mut measure = |value, theme: &str| {
            cx.update(|w, cx| {
                treen_theme::apply(theme, cx).unwrap();
                view.update(cx, |sample, cx| {
                    sample.value = value;
                    set_rows(&sample.table, vec![value], cx);
                    cx.notify();
                });
                w.draw(cx).clear(cx);
            });
            ["basic", "data"].map(|name| cx.debug_bounds(name).unwrap().left())
        };
        let start = measure(0, "{}");
        for theme in ["{}", r#"{"tokens":{"font":{"features":{"tnum":1,"liga":0}}}}"#] {
            for value in [9, 10, 11, 88, 99, 100, 999, 1000, usize::MAX] {
                assert_eq!(measure(value, theme), start, "{value}");
            }
        }
    }

    #[test]
    fn row_numbers_continue_after_the_header_but_borders_restart() {
        let mut rows = section_rows(vec![TableRow::new(), TableRow::new()], 1);
        let first = rows.next().unwrap();
        let next = rows.next().unwrap();
        assert_eq!((first.ix, first.ruled), (1, false));
        assert_eq!((next.ix, next.ruled), (2, true));
    }
}
