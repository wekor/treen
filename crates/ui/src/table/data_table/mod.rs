//! Column definitions, table state and public update operations.

mod actions;
mod layout;
mod page;
mod view;

pub use actions::{
    ACTIONS_WIDTH, RowAction, actions, actions_title, chevron_column, expand_icon, next_sort, sort_button,
    sort_by_figure,
};

use std::cell::Cell;
use std::rc::Rc;

use gpui::*;
use treen_base::VirtualList;

use self::page::Page;
use super::scrollbar;
use crate::ActiveTheme as _;

type SortHandler<K> = Rc<dyn Fn(K, &mut App)>;
/// Rows also carry the data revision that was visible when drawn.
type RowClickHandler = Rc<dyn Fn(usize, u64, &mut Window, &mut App)>;
type RowId<T> = Rc<dyn Fn(&T) -> ElementId>;

// Only interactive tables need a focus target or an active row.
struct RowNavigation {
    focus: FocusHandle,
    active: usize,
    reveal: bool,
    click: RowClickHandler,
}

impl RowNavigation {
    fn remap<T>(&mut self, before: &[T], after: &[T], key: Option<&RowId<T>>) {
        let next = key.and_then(|key| {
            let id = key(before.get(self.active)?);
            // Avoid scanning a large table when a refresh preserves the order.
            if after.get(self.active).is_some_and(|row| key(row) == id) {
                return Some(self.active);
            }
            after.iter().position(|row| key(row) == id)
        });
        let active = next.unwrap_or(0);
        self.reveal |= active != self.active;
        self.active = active;
    }
}

type CellRenderer<T> = Rc<dyn Fn(&T, &mut App) -> AnyElement>;
type RowAnimationKey<T> = Rc<dyn Fn(&T) -> Option<u64>>;
type SelectionPredicate<T> = Rc<dyn Fn(&T, &App) -> bool>;
type HeaderRenderer = Rc<dyn Fn(&mut App) -> AnyElement>;

/// A column defines how to lay out, render and optionally sort a field of each row.
pub struct Column<T, K = usize> {
    sort_id: Option<K>,
    title: SharedString,
    /// Width of the content and title including cell padding.
    width: Pixels,
    right: bool,
    center: bool,
    fixed: bool,
    in_total: bool,
    sortable: bool,
    pinned: bool,
    head: Option<HeaderRenderer>,
    cell: CellRenderer<T>,
}

impl<T> Column<T> {
    /// Sort by column position with [new]. Use [Column::sortable_by] for stable keys.
    pub fn sortable(mut self) -> Self {
        self.sortable = true;
        self
    }
}

impl<T, K> Column<T, K> {
    /// Create a column with a minimum width including padding and a renderer for each visible cell.
    /// Untitled columns keep their width when the table has extra space.
    pub fn new(
        title: impl Into<SharedString>,
        width: impl Into<Pixels>,
        cell: impl Fn(&T, &mut App) -> AnyElement + 'static,
    ) -> Self {
        let title: SharedString = title.into();
        Self {
            fixed: title.is_empty(),
            title,
            width: width.into(),
            right: false,
            center: false,
            in_total: true,
            sortable: false,
            sort_id: None,
            pinned: false,
            head: None,
            cell: Rc::new(cell),
        }
    }

    /// Exclude this column from the distribution of extra horizontal space.
    pub fn fixed(mut self) -> Self {
        self.fixed = true;
        self
    }

    /// Keep the trailing column visible while the other columns scroll horizontally.
    pub fn pinned(mut self) -> Self {
        self.pinned = true;
        self
    }

    /// Skip this cell in the totals row.
    pub fn no_total(mut self) -> Self {
        self.in_total = false;
        self
    }

    /// Bind this header and its sort arrow to a stable ID, independent of title and position.
    /// Use [new_with_ids] to sort by an enum, string or other application key.
    pub fn sortable_by(mut self, id: K) -> Self {
        self.sortable = true;
        self.sort_id = Some(id);
        self
    }

    /// The configured sort key, if any. Positional keys are assigned by [new].
    pub fn sort_id(&self) -> Option<&K> {
        self.sort_id.as_ref()
    }

    /// Draws `head` in the header in place of the title.
    pub fn head(mut self, head: impl Fn(&mut App) -> AnyElement + 'static) -> Self {
        self.head = Some(Rc::new(head));
        self
    }

    /// Align the heading and cells to the right.
    pub fn right(mut self) -> Self {
        self.right = true;
        self
    }

    /// Center the heading and the cells in this column.
    pub fn center(mut self) -> Self {
        self.center = true;
        self
    }
}

impl<T: 'static, K> Column<T, K> {
    /// Reuse this column for a different row type. Draw unmatched rows with `other`.
    pub fn map_row<U>(
        self,
        pick: impl Fn(&U) -> Option<&T> + 'static,
        other: impl Fn(&U, &mut App) -> AnyElement + 'static,
    ) -> Column<U, K> {
        let cell = self.cell;
        Column {
            title: self.title,
            width: self.width,
            right: self.right,
            center: self.center,
            fixed: self.fixed,
            in_total: self.in_total,
            sortable: self.sortable,
            sort_id: self.sort_id,
            pinned: self.pinned,
            head: self.head,
            cell: Rc::new(move |u: &U, cx: &mut App| match pick(u) {
                Some(t) => cell(t, cx),
                None => other(u, cx),
            }),
        }
    }
}

/// A data-driven table rendered as a GPUI entity. Each column draws one cell per visible row.
///
/// ```no_run
/// use gpui::{App, Entity, IntoElement, SharedString, px};
/// # use treen_ui as treen;
/// use treen::table::{self, Column, DataTable};
///
/// fn names(items: Vec<SharedString>, cx: &mut App) -> Entity<DataTable<SharedString>> {
///     let name = Column::new("Name", px(200.), |name: &SharedString, _| name.clone().into_any_element());
///     let table = table::new(vec![name], ("No results", None), cx);
///     table::set_paged(&table, cx);
///     table::set_rows(&table, items, cx);
///     table
/// }
/// ```
pub struct DataTable<T: 'static, K: 'static = usize> {
    items: Vec<T>,
    revision: u64,
    cols: Vec<Column<T, K>>,
    empty: (SharedString, Option<SharedString>),
    navigation: Option<RowNavigation>,
    row_id: Option<RowId<T>>,
    total: Option<(SharedString, T)>,
    sort: Option<(K, bool)>,
    on_sort: Option<SortHandler<K>>,
    row_animation_key: Option<RowAnimationKey<T>>,
    selection_predicate: Option<SelectionPredicate<T>>,
    loading: bool,
    // A placeholder request expires after one render, even if loading fails.
    skeleton_rows: Cell<usize>,
    skeleton_requested: Cell<bool>,
    density: RowDensity,
    viewport: Viewport,
    room: Rc<Cell<Pixels>>,
    /// All visible rows and the header follow the same horizontal offset.
    x: ScrollHandle,
    swipe: OngoingScroll,
}

/// Which themed row height to use for the table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RowDensity {
    /// Use the normal row height.
    #[default]
    Regular,
    /// Use the compact row height.
    Compact,
}

/// Who owns vertical scrolling and whether the header scrolls with the rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewportMode {
    /// Size to the contents. The enclosing page owns vertical scrolling.
    #[default]
    Embedded,
    /// A bounded panel with a fixed header and virtualized rows.
    Fit,
    /// A page of results with a scrolling header above a fixed pager.
    Paged,
}

enum Viewport {
    /// The enclosing page owns vertical scrolling.
    Embedded,
    /// A bounded panel with a fixed header and uniform rows.
    Fit(VirtualList),
    /// One page of results. The header scrolls with the rows above a fixed pager.
    Paged(Page),
}

impl<T: 'static, K: 'static> DataTable<T, K> {
    /// Return the number of data rows, excluding the header and totals.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Return whether the table has no data rows.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    fn shows_skeleton(&self) -> bool {
        self.loading || self.skeleton_rows.get() > 0
    }

    fn rendered_row_count(&self) -> usize {
        // Explicit placeholders take precedence before the first page arrives.
        if self.skeleton_rows.get() > 0 {
            return self.skeleton_rows.get();
        }
        if self.loading {
            return self.items.len().max(1);
        }
        self.items.len() + usize::from(self.total.is_some() && !self.items.is_empty())
    }
}

/// Build a table with positional sort keys. Supply data with [set_rows].
pub fn new<T: 'static>(
    mut cols: Vec<Column<T>>,
    empty: (impl Into<SharedString>, Option<SharedString>),
    cx: &mut App,
) -> Entity<DataTable<T>> {
    for (index, column) in cols.iter_mut().enumerate() {
        if column.sortable {
            column.sort_id.get_or_insert(index);
        }
    }
    new_with_ids(cols, empty, cx)
}

/// Build a table whose sortable columns have unique, stable IDs.
/// Both [on_sort] and [set_sort] use the key type supplied to [Column::sortable_by].
///
/// # Panics
/// Panics if a sortable column lacks an ID or two columns use the same ID.
pub fn new_with_ids<T: 'static, K: PartialEq + 'static>(
    cols: Vec<Column<T, K>>,
    empty: (impl Into<SharedString>, Option<SharedString>),
    cx: &mut App,
) -> Entity<DataTable<T, K>> {
    for (index, column) in cols.iter().enumerate().filter(|(_, c)| c.sortable) {
        assert!(column.sort_id.is_some(), "use sortable_by for keyed columns");
        assert!(
            !cols[..index].iter().any(|c| c.sort_id == column.sort_id),
            "duplicate column sort ID"
        );
    }
    cx.new(|_| DataTable {
        items: vec![],
        revision: 0,
        cols,
        empty: (empty.0.into(), empty.1),
        navigation: None,
        row_id: None,
        total: None,
        sort: None,
        on_sort: None,
        row_animation_key: None,
        selection_predicate: None,
        loading: false,
        skeleton_rows: Cell::new(0),
        skeleton_requested: Cell::new(false),
        density: RowDensity::Regular,
        viewport: Viewport::Embedded,
        room: Rc::default(),
        x: ScrollHandle::new(),
        swipe: OngoingScroll::default(),
    })
}

/// Render the table in its configured viewport.
pub fn view<T: 'static, K: Clone + PartialEq + 'static>(table: &Entity<DataTable<T, K>>) -> AnyElement {
    table.clone().into_any_element()
}

/// Render at least one placeholder row using the current column layout and row height.
pub fn skeleton<T: 'static, K: Clone + PartialEq + 'static>(
    of: &Entity<DataTable<T, K>>,
    n: usize,
    cx: &App,
) -> AnyElement {
    let rows = of.read(cx);
    rows.skeleton_rows.set(n.max(1));
    rows.skeleton_requested.set(true);
    view(of)
}

/// Notify the view only if the update changed its state.
fn change<T: 'static, K: 'static>(
    table: &Entity<DataTable<T, K>>,
    cx: &mut App,
    change: impl FnOnce(&mut DataTable<T, K>) -> bool,
) {
    table.update(cx, |t, cx| {
        if change(t) {
            cx.notify();
        }
    });
}

/// Show placeholders while the next set of rows is loading.
pub fn set_loading<T: 'static, K: 'static>(table: &Entity<DataTable<T, K>>, loading: bool, cx: &mut App) {
    change(table, cx, |t| std::mem::replace(&mut t.loading, loading) != loading);
}

/// Replace all data rows and invalidate clicks from the previous revision.
pub fn set_rows<T: 'static, K: 'static>(table: &Entity<DataTable<T, K>>, items: Vec<T>, cx: &mut App) {
    replace_rows(table, items, None, cx);
}

/// Replace one page of results. Refreshing that same page preserves both scroll positions.
pub fn set_page_rows<T: 'static, K: 'static>(
    table: &Entity<DataTable<T, K>>,
    index: usize,
    items: Vec<T>,
    cx: &mut App,
) {
    replace_rows(table, items, Some(index), cx);
}

fn replace_rows<T: 'static, K: 'static>(
    table: &Entity<DataTable<T, K>>,
    items: Vec<T>,
    page: Option<usize>,
    cx: &mut App,
) {
    table.update(cx, |t, cx| {
        if let (Some(index), Viewport::Paged(viewport)) = (page, &mut t.viewport) {
            viewport.show_page(index);
        }
        t.skeleton_rows.set(0);
        t.revision = t.revision.wrapping_add(1);
        if let Some(nav) = &mut t.navigation {
            nav.remap(&t.items, &items, t.row_id.as_ref());
        }
        t.items = items;
        cx.notify();
    });
}

/// Update the title of a column by its zero-based position.
pub fn set_column_title<T: 'static, K: 'static>(
    table: &Entity<DataTable<T, K>>,
    col_ix: usize,
    title: impl Into<SharedString>,
    cx: &mut App,
) {
    let title = title.into();
    change(table, cx, |t| {
        t.cols
            .get_mut(col_ix)
            .is_some_and(|c| std::mem::replace(&mut c.title, title.clone()) != title)
    });
}

/// Update the minimum width of a column by its zero-based position.
pub fn set_column_width<T: 'static, K: 'static>(
    table: &Entity<DataTable<T, K>>,
    col_ix: usize,
    width: impl Into<Pixels>,
    cx: &mut App,
) {
    let width = width.into();
    change(table, cx, |t| {
        t.cols
            .get_mut(col_ix)
            .is_some_and(|c| std::mem::replace(&mut c.width, width) != width)
    });
}

/// Change the row height without replacing the scroll state.
pub fn set_density<T: 'static, K: 'static>(table: &Entity<DataTable<T, K>>, density: RowDensity, cx: &mut App) {
    change(table, cx, |t| std::mem::replace(&mut t.density, density) != density);
}

/// Use the compact row height from the active theme.
pub fn set_compact<T: 'static, K: 'static>(table: &Entity<DataTable<T, K>>, cx: &mut App) {
    set_density(table, RowDensity::Compact, cx);
}

/// Switch scrolling modes. Applying the same mode keeps the current page and scroll position.
pub fn set_viewport<T: 'static, K: 'static>(table: &Entity<DataTable<T, K>>, mode: ViewportMode, cx: &mut App) {
    table.update(cx, |t, cx| {
        t.viewport = match (mode, &t.viewport) {
            (ViewportMode::Embedded, Viewport::Embedded)
            | (ViewportMode::Fit, Viewport::Fit(_))
            | (ViewportMode::Paged, Viewport::Paged(_)) => return,
            (ViewportMode::Embedded, _) => Viewport::Embedded,
            (ViewportMode::Fit, _) => Viewport::Fit(VirtualList::uniform()),
            (ViewportMode::Paged, _) => Viewport::Paged(Page::new(t.row_height(cx.theme()))),
        };
        cx.notify();
    });
}

/// Keep the header fixed and scroll the rows within the available height.
pub fn set_fit<T: 'static, K: 'static>(table: &Entity<DataTable<T, K>>, cx: &mut App) {
    set_viewport(table, ViewportMode::Fit, cx);
}

/// Fill the space above a pager. The table owns both axes and scrolls its header with its rows.
pub fn set_paged<T: 'static, K: 'static>(table: &Entity<DataTable<T, K>>, cx: &mut App) {
    set_viewport(table, ViewportMode::Paged, cx);
}

/// Set the label in the first cell and render totals in the remaining eligible columns.
/// Pass `None` to remove the totals row.
pub fn set_total_row<T: 'static, K: 'static>(
    table: &Entity<DataTable<T, K>>,
    total: Option<(SharedString, T)>,
    cx: &mut App,
) {
    change(table, cx, |t| {
        t.total = total;
        true
    });
}

/// Replace the empty state message without changing its optional hint.
pub fn set_empty_message<T: 'static, K: 'static>(
    table: &Entity<DataTable<T, K>>,
    empty: impl Into<SharedString>,
    cx: &mut App,
) {
    let empty = empty.into();
    change(table, cx, |t| {
        let changed = t.empty.0 != empty;
        if changed {
            t.empty.0 = empty;
        }
        changed
    });
}

/// Evaluate the selection predicate for each visible data row.
pub fn set_selection_predicate<T: 'static, K: 'static>(
    table: &Entity<DataTable<T, K>>,
    f: impl Fn(&T, &App) -> bool + 'static,
    cx: &mut App,
) {
    table.update(cx, |t, cx| {
        t.selection_predicate = Some(Rc::new(f));
        cx.notify();
    });
}

/// Animate a row on entry when the supplied key changes. Return None for a settled row.
pub fn set_row_animation_key<T: 'static, K: 'static>(
    table: &Entity<DataTable<T, K>>,
    f: impl Fn(&T) -> Option<u64> + 'static,
    cx: &mut App,
) {
    table.update(cx, |t, cx| {
        t.row_animation_key = Some(Rc::new(f));
        cx.notify();
    });
}

/// Use unique row IDs to retain keyboard focus and cell state when data is reordered.
/// Without a key, replacing the rows restarts navigation at the first data row.
pub fn set_row_id<T: 'static, K: 'static>(
    table: &Entity<DataTable<T, K>>,
    id: impl Fn(&T) -> ElementId + 'static,
    cx: &mut App,
) {
    table.update(cx, |t, cx| {
        t.row_id = Some(Rc::new(id));
        cx.notify();
    });
}

/// Activate a row by click, Enter or Space. Arrow keys, Home and End only move focus.
/// Nested controls can stop propagation and handle their own commands.
pub fn on_row_click<T: Clone + 'static, V: 'static, K: 'static>(
    table: &Entity<DataTable<T, K>>,
    cx: &mut Context<V>,
    f: impl Fn(&mut V, &T, &mut Window, &mut Context<V>) + 'static,
) {
    let (view, rows) = (cx.weak_entity(), table.downgrade());
    table.update(cx, |t, cx| {
        let click: RowClickHandler = Rc::new(move |ix, revision, window, cx| {
            // A click can still be delivered to the previous frame after the rows change.
            let Some(rows) = rows.upgrade() else { return };
            let table = rows.read(cx);
            if table.revision != revision || table.shows_skeleton() {
                return;
            }
            let Some(item) = table.items.get(ix).cloned() else {
                return;
            };
            rows.update(cx, |table, cx| {
                if let Some(nav) = &mut table.navigation {
                    nav.active = ix;
                    nav.reveal = false;
                    nav.focus.focus(window, cx);
                    cx.notify();
                }
            });
            view.update(cx, |this, cx| f(this, &item, window, cx)).ok();
        });
        if let Some(nav) = &mut t.navigation {
            nav.click = click;
        } else {
            t.navigation = Some(RowNavigation {
                focus: cx.focus_handle(),
                active: 0,
                reveal: false,
                click,
            });
        }
        cx.notify();
    });
}

/// Handle a sortable column's ID (or its index for a positional column).
pub fn on_sort<T: 'static, V: 'static, K: 'static>(
    table: &Entity<DataTable<T, K>>,
    cx: &mut Context<V>,
    f: impl Fn(&mut V, K, &mut Context<V>) + 'static,
) {
    let view = cx.weak_entity();
    table.update(cx, |t, cx| {
        t.on_sort = Some(Rc::new(move |key, cx| {
            view.update(cx, |this, cx| f(this, key, cx)).ok();
        }));
        cx.notify();
    });
}

/// Show the direction for a sort key, with `true` for descending. Use `None` to clear the arrow.
pub fn set_sort<T: 'static, K: PartialEq + 'static>(
    table: &Entity<DataTable<T, K>>,
    sort: Option<(K, bool)>,
    cx: &mut App,
) {
    table.update(cx, |t, cx| {
        if t.sort != sort {
            t.sort = sort;
            cx.notify();
        }
    });
}

#[cfg(test)]
mod tests;
