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

#[test]
fn a_scroll_view_can_reach_the_right_edge_without_moving_the_title() {
    struct List(gpui::ScrollHandle);
    impl Render for List {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Card::new()
                .w(px(240.))
                .h(px(160.))
                .title_slot(div().debug_selector(|| "title".into()).h(px(20.)))
                .content_style(|s| s.pr_0())
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .child(
                            div()
                                .id("list")
                                .size_full()
                                .overflow_y_scroll()
                                .track_scroll(&self.0)
                                .child(div().h(px(600.))),
                        )
                        .child(crate::Scrollbar::vertical(&self.0).auto_hide(false)),
                )
        }
    }
    let mut app = themed_app();
    let scroll = gpui::ScrollHandle::new();
    let (_, cx) = app.add_window_view(|_, _| List(scroll.clone()));
    let inset = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        cx.theme().space().lg
    });
    let title = cx.debug_bounds("title").unwrap();
    let list = scroll.bounds();
    assert_eq!((title.left(), title.right()), (inset, px(240.) - inset));
    assert_eq!((list.left(), list.right()), (inset, px(239.)));
    assert_eq!((list.top(), list.bottom()), (title.bottom() + inset, px(160.) - inset));
    assert!(scroll.max_offset().y > px(40.));
    cx.simulate_event(gpui::ScrollEvent {
        position: list.center(),
        delta: gpui::ScrollDelta::Pixels(point(px(0.), -px(40.))),
        touch_phase: gpui::TouchPhase::Started,
        ..Default::default()
    });
    cx.update(|w, cx| {
        w.refresh();
        w.draw(cx).clear(cx);
    });
    assert_eq!(scroll.offset().y, -px(40.));
    assert_eq!(cx.debug_bounds("title").unwrap(), title);
}

#[test]
fn tables_share_the_card_surface_and_leave_paging_to_the_footer() {
    use crate::{
        Pagination,
        table::{self, Column, DataTable, Table, TableBody, TableCell, TableHead},
    };
    use gpui::Entity;

    fn marker(name: &'static str) -> gpui::Div {
        div().debug_selector(move || name.into()).size(px(8.))
    }

    struct Report {
        data: Entity<DataTable<usize>>,
        page: usize,
    }
    impl Render for Report {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let summary = Table::new()
                .child(table::header().child(table::row().child(TableHead::new().child(marker("heading")))))
                .child(TableBody::new().child(table::row().child(TableCell::new().child(marker("cell")))));
            let pager = Pagination::new("pages")
                .current_page(self.page)
                .total_pages(2)
                .on_page_change(cx.listener(|this, &page, _, cx| {
                    this.page = page;
                    cx.notify();
                }));
            Card::new()
                .w(px(480.))
                .content_style(|s| s.px_0())
                .child(summary)
                .child(table::view(&self.data))
                .footer(div().debug_selector(|| "pager".into()).child(pager))
        }
    }

    let mut app = themed_app();
    let (report, cx) = app.add_window_view(|_, cx| {
        let column = Column::new("Name", px(100.), |_: &usize, _| marker("data-cell").into_any_element())
            .head(|_| marker("data-heading").into_any_element());
        let data = table::new(vec![column], ("Empty", None), cx);
        table::set_rows(&data, vec![1], cx);
        Report { data, page: 1 }
    });
    cx.update(|w, cx| {
        treen_theme::ThemeConfig::for_mode(treen_theme::ThemeAppearance::Dark)
            .resolve()
            .unwrap()
            .install(cx);
        w.draw(cx).clear(cx);
    });
    for id in ["heading", "cell", "data-heading", "data-cell"] {
        let bounds = cx.debug_bounds(id).unwrap();
        cx.update(|w, cx| {
            assert_eq!(bounds.left(), px(1.) + cx.theme().space().sm, "{id}");
            assert_eq!(fill_at(w, bounds.center()), Some(cx.theme().card), "{id}");
        });
    }
    let row = cx.debug_bounds("data-cell").unwrap().center();
    cx.simulate_mouse_move(row, None, Modifiers::default());
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert_eq!(fill_at(w, row), Some(cx.theme().muted.opacity(0.5)));
    });
    let pager = cx.debug_bounds("pager").unwrap();
    cx.simulate_click(point(pager.right() - px(12.), pager.center().y), Modifiers::default());
    cx.update(|_, cx| assert_eq!(report.read(cx).page, 2));
}
