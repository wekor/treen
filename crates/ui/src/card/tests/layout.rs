use super::*;

fn mark(id: &'static str) -> gpui::Div {
    div().debug_selector(move || id.into()).h(px(16.))
}

#[test]
fn a_paged_table_fills_the_space_between_the_title_and_footer() {
    use crate::table::{self, Column, DataTable};
    struct Files(gpui::Entity<DataTable<usize>>);
    impl Render for Files {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(340.)).h(px(240.)).child(
                Card::new()
                    .h_full()
                    .title_slot(mark("title"))
                    .child(table::view(&self.0))
                    .footer(mark("pager").w(px(40.))),
            )
        }
    }

    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, cx| {
        let name = Column::new("Name", px(100.), |_: &usize, _| mark("file").into_any_element())
            .head(|_| mark("heading").into_any_element());
        let table = table::new(vec![name], ("Empty", None), cx);
        table::set_paged(&table, cx);
        table::set_page_rows(&table, 1, vec![1], cx);
        Files(table)
    });
    let inset = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        cx.theme().space().lg
    });
    let title = cx.debug_bounds("title").unwrap();
    let pager = cx.debug_bounds("pager").unwrap();
    for id in ["heading", "file"] {
        let cell = cx
            .debug_bounds(id)
            .expect("the paged table must have a visible viewport");
        assert!(cell.top() >= title.bottom() && cell.bottom() < pager.top());
    }
    assert_eq!(pager.bottom(), px(240.) - inset);
}

#[test]
fn a_scrolling_column_keeps_card_heights_unless_shrinking_is_requested() {
    struct List(gpui::ScrollHandle);
    impl Render for List {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let card = |id| Card::new().id(id).h(px(100.)).child("Item");
            crate::v_flex()
                .id("list")
                .h(px(150.))
                .overflow_y_scroll()
                .track_scroll(&self.0)
                .child(card("first"))
                .child(card("second"))
                .child(card("shrink").flex_shrink_1().min_h(px(40.)))
        }
    }
    let mut app = themed_app();
    let scroll = gpui::ScrollHandle::new();
    let (_, cx) = app.add_window_view(|_, _| List(scroll.clone()));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let height = |i| scroll.bounds_for_item(i).unwrap().size.height;
    assert_eq!([height(0), height(1), height(2)], [px(100.), px(100.), px(40.)]);
    assert_eq!(scroll.max_offset().y, px(90.));
}

#[test]
fn content_alignment_keeps_the_heading_and_footer_stacked() {
    struct Report;
    impl Render for Report {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().child(
                Card::new()
                    .w(px(300.))
                    .title_slot(mark("title"))
                    .content_style(|s| s.flex_row().items_center().justify_between())
                    .child(mark("name").w(px(60.)))
                    .child(mark("size").size(px(32.)))
                    .footer(
                        crate::h_flex()
                            .w_full()
                            .justify_between()
                            .child(mark("count").w(px(40.)))
                            .child(mark("pages").w(px(80.))),
                    ),
            )
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Report);
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let [title, name, size, count, pages] =
        ["title", "name", "size", "count", "pages"].map(|id| cx.debug_bounds(id).unwrap());
    assert!(title.bottom() < size.top() && size.bottom() < pages.top());
    assert_eq!(name.center().y, size.center().y);
    assert_eq!((name.left(), size.right()), (title.left(), title.right()));
    assert_eq!((count.left(), pages.right()), (title.left(), title.right()));
    assert_eq!(count.top(), pages.top());
}
