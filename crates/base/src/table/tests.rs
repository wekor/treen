use crate::test_support::accessibility_nodes;
use crate::{VirtualList, table};
use gpui::{
    Context, IntoElement, ParentElement, Render, StatefulInteractiveElement, Styled, TestAppContext, Window, point, px,
};

#[test]
fn sort_cycles_per_column_and_restarts_when_the_key_changes() {
    let descending = table::next_sort(None, "amount");
    assert_eq!(descending, Some(("amount", true)));
    let ascending = table::next_sort(descending, "amount");
    assert_eq!(ascending, Some(("amount", false)));
    assert_eq!(table::next_sort(ascending, "amount"), None);
    assert_eq!(table::next_sort(ascending, "date"), Some(("date", true)));
}

#[test]
fn numeric_sort_preserves_ties_and_keeps_missing_values_last() {
    let values = [None, Some(8.), Some(3.), Some(8.), None];
    let mut rows = [0, 1, 2, 3, 4];
    table::sort_by_figure(&mut rows, |&i| values[i], true);
    assert_eq!(rows, [1, 3, 2, 0, 4]);
    table::sort_by_figure(&mut rows, |&i| values[i], false);
    assert_eq!(rows, [2, 1, 3, 0, 4]);
}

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
