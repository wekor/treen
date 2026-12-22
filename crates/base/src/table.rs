//! Table semantics shared by static and virtualized layouts.
//! Indices are zero-based. Counts include the header and all off-screen rows.

use crate::Step;
use gpui::{
    Action, App, Div, ElementId, FocusHandle, InteractiveElement, KeyBinding, Role, Stateful,
    StatefulInteractiveElement, Window, div,
};

const CONTEXT: &str = "TreenTableRows";

/// Navigation within the data rows, excluding the header and totals.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = treen, no_json)]
pub enum RowCommand {
    /// Move the active row without activating it.
    Move(Step),
    /// Invoke the active row's command.
    Activate,
}

pub(super) fn bind_keys(cx: &mut App) {
    use RowCommand::{Activate, Move};
    cx.bind_keys([
        KeyBinding::new("up", Move(Step::Previous), Some(CONTEXT)),
        KeyBinding::new("down", Move(Step::Next), Some(CONTEXT)),
        KeyBinding::new("home", Move(Step::First), Some(CONTEXT)),
        KeyBinding::new("end", Move(Step::Last), Some(CONTEXT)),
        KeyBinding::new("enter", Activate, Some(CONTEXT)),
        KeyBinding::new("space", Activate, Some(CONTEXT)),
    ]);
}

/// Give a table one Tab stop for row actions. Cell controls keep their own keys.
pub fn navigable(
    table: Stateful<Div>,
    focus: &FocusHandle,
    handle: impl Fn(RowCommand, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let focus = focus.clone().tab_stop(true);
    table
        .track_focus(&focus)
        .key_context(CONTEXT)
        .on_action(move |command: &RowCommand, window, cx| {
            if focus.is_focused(window) {
                handle(*command, window, cx);
            } else {
                cx.propagate();
            }
        })
}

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

#[cfg(test)]
mod tests {
    use crate::test_support::accessibility_nodes;
    use crate::{VirtualList, table};
    use gpui::{
        Context, IntoElement, ParentElement, Render, StatefulInteractiveElement, Styled, TestAppContext, Window, point,
        px,
    };

    #[test]
    fn offscreen_rows_count_toward_the_table_and_keep_their_logical_indices() {
        struct Records(VirtualList);

        impl Render for Records {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let list = self.0.render("records", 100_000, |i, _, _| {
                    table::row(("record", i), i + 1)
                        .w_full()
                        .h(px(40.))
                        .child(table::cell("value", 0).aria_label(format!("Record {i}")).size_full())
                });
                table::table("table", 100_001, 1)
                    .child(table::row_group("header").child(
                        table::row("head", 0).child(table::column_header("column", 0).aria_label("Device").h(px(40.))),
                    ))
                    .child(list.h(px(80.)).w(px(240.)))
            }
        }

        let mut app = TestAppContext::single();
        let (view, cx) = app.add_window_view(|_, _| Records(VirtualList::uniform()));
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            view.read(cx).0.scroll().set_offset(point(px(0.), px(-3_999_920.)));
            w.refresh();
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            let aria = |role: &'static str| nodes.values().map(|n| &n["aria"]).filter(move |n| n["role"] == role);
            let table = aria("Table").next().unwrap();
            assert_eq!(table["row_count"], 100_001);
            assert_eq!(table["column_count"], 1);
            assert_eq!(aria("ColumnHeader").next().unwrap()["label"], "Device");
            assert!(aria("Row").any(|r| r["row_index"] == 100_000));
            assert_eq!(aria("Cell").count(), 2);
            assert!(aria("Cell").any(|c| c["label"] == "Record 99999" && c["column_index"] == 0));
        });
    }
}
