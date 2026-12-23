use crate::test_support::accessibility_nodes;
use crate::{VirtualList, table};
use gpui::{
    Context, IntoElement, ParentElement, Render, StatefulInteractiveElement, Styled, TestAppContext, Window, point, px,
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
