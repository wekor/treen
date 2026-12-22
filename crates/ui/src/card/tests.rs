use super::Card;
use crate::{
    ActiveTheme as _, Button, LayoutDirection, Sizable as _,
    tests::{accessibility_nodes, press, themed_app},
};
use gpui::{
    ClickEvent, Context, InteractiveElement, IntoElement, Modifiers, MouseButton, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, div, point, px,
};

mod layout;

fn fill_at(window: &Window, at: gpui::Point<gpui::Pixels>) -> Option<gpui::Hsla> {
    let point = at.scale(window.scale_factor());
    window
        .painted_quads()
        .into_iter()
        .rfind(|q| q.bounds.contains(&point) && q.content_mask.bounds.contains(&point))
        .and_then(|q| q.background.as_solid())
}

#[test]
fn repeated_cards_keep_their_text_and_caller_styles() {
    struct Reports;
    impl Render for Reports {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().children(["draft", "sent"].map(|id| {
                Card::new()
                    .id(id)
                    .w(px(180.))
                    .bg(cx.theme().success)
                    .title(String::from("Report"))
                    .description(id)
            }))
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Reports);
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.refresh();
        w.draw(cx).clear(cx);
        assert!(
            w.painted_quads()
                .iter()
                .any(|q| q.background.as_solid() == Some(cx.theme().success))
        );
        let nodes = accessibility_nodes(w);
        assert!(!nodes.values().any(|n| n["aria"]["role"] == "Button"));
        for (text, count) in [("Report", 2), ("draft", 1), ("sent", 1)] {
            assert_eq!(
                nodes
                    .values()
                    .filter(|n| n["aria"]["role"] == "Label" && n["aria"]["value"] == text)
                    .count(),
                count,
                "{text}"
            );
        }
    });
}

#[test]
fn a_custom_shadow_keeps_the_themed_border_and_caller_overrides_win() {
    struct Cards;
    impl Render for Cards {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(200.))
                .child(Card::new().shadow(crate::soft_shadow(cx)).title("Report"))
                .child(Card::new().border_color(cx.theme().success).title("Ready"))
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Cards);
    cx.update(|w, cx| {
        let mut config = treen_theme::ThemeConfig::default();
        let color = config.colors.destructive;
        config.colors.border = color;
        config.resolve().unwrap().install(cx);
        w.draw(cx).clear(cx);
        let quads = w.painted_quads();
        for expected in [color, cx.theme().success] {
            assert!(
                quads
                    .iter()
                    .any(|q| { q.border_color == expected && q.border_widths.left.as_f32() == w.scale_factor() })
            );
        }
    });
}

#[test]
fn body_and_footer_share_the_card_surface_and_insets() {
    struct Cards;
    impl Render for Cards {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let body = |id: &'static str| div().debug_selector(move || id.into()).w_full().h_1();
            div()
                .flex()
                .flex_col()
                .w(px(200.))
                .child(
                    Card::new()
                        .bg(cx.theme().success)
                        .child(body("regular"))
                        .footer(body("footer")),
                )
                .child(Card::new().small().child(body("small")))
                .child(Card::new().px(px(5.)).child(body("custom")))
                .child(Card::new().border_0().child(body("borderless")))
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Cards);
    let space = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        cx.theme().space()
    });
    for (id, inset) in [
        ("regular", space.lg),
        ("footer", space.lg),
        ("small", space.md),
        ("custom", px(6.)),
        ("borderless", space.lg),
    ] {
        let bounds = cx.debug_bounds(id).unwrap();
        assert_eq!(bounds.origin.x, inset, "{id}");
        assert_eq!(bounds.size.width, px(200.) - inset * 2., "{id}");
    }
    let footer = cx.debug_bounds("footer").unwrap();
    assert_eq!(footer.top() - cx.debug_bounds("regular").unwrap().bottom(), space.lg);
    cx.update(|w, cx| assert_eq!(fill_at(w, footer.center()), Some(cx.theme().success)));
}

#[test]
fn section_styles_keep_the_heading_and_footer_inset_around_full_width_content() {
    struct Report;
    impl Render for Report {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let strip = |id: &'static str| div().debug_selector(move || id.into()).w_full().h(px(8.));
            div().child(
                Card::new()
                    .w(px(260.))
                    .gap_0()
                    .title_slot(strip("title"))
                    .action(strip("action").w(px(16.)))
                    .header_style(|s| s.border_b_1().border_color(cx.theme().success))
                    .header_style(|s| s.pb(px(6.)))
                    .content_style(|s| s.px_0().gap(px(3.)))
                    .child(strip("first"))
                    .child(strip("second"))
                    .footer(strip("footer"))
                    .footer_style(|s| s.px(px(12.)).border_t_1())
                    .px(px(20.)),
            )
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Report);
    let (header, inset) = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let rule = w
            .painted_quads()
            .into_iter()
            .find(|q| q.border_color == cx.theme().success)
            .unwrap();
        (
            rule.bounds.map(|v| px(v.as_f32() / w.scale_factor())),
            cx.theme().space().lg,
        )
    });
    let title = cx.debug_bounds("title").unwrap();
    let action = cx.debug_bounds("action").unwrap();
    let first = cx.debug_bounds("first").unwrap();
    let second = cx.debug_bounds("second").unwrap();
    let footer = cx.debug_bounds("footer").unwrap();
    assert_eq!((title.left(), action.right()), (px(21.), px(239.)));
    assert_eq!(title.top(), inset);
    assert_eq!(header.bottom() - title.bottom(), px(7.));
    assert_eq!((header.left(), header.right()), (px(1.), px(259.)));
    assert_eq!((first.left(), first.right()), (header.left(), header.right()));
    assert_eq!(first.top(), header.bottom());
    assert_eq!(second.top() - first.bottom(), px(3.));
    assert_eq!(footer.top() - second.bottom(), inset + px(1.));
    assert_eq!((footer.left(), footer.right()), (px(13.), px(247.)));
}

#[test]
fn missing_sections_leave_no_gap_and_body_children_keep_the_card_gap() {
    struct Cards;
    impl Render for Cards {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let strip = |id: &'static str| div().debug_selector(move || id.into()).h(px(8.));
            crate::v_flex()
                .w(px(200.))
                .child(
                    Card::new()
                        .header_style(|s| s.border_b_1())
                        .content_style(|s| s.p_0())
                        .footer_style(|s| s.border_t_1())
                        .gap(px(5.))
                        .child(strip("first"))
                        .child(strip("second")),
                )
                .child(Card::new().p_0().title_slot(strip("next")))
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Cards);
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let first = cx.debug_bounds("first").unwrap();
    let second = cx.debug_bounds("second").unwrap();
    let next = cx.debug_bounds("next").unwrap();
    assert_eq!(first.origin, point(px(1.), px(1.)));
    assert_eq!(first.right(), px(199.));
    assert_eq!(second.top() - first.bottom(), px(5.));
    assert_eq!(next.top() - second.bottom(), px(2.));
    assert_eq!((next.left(), next.right()), (first.left(), first.right()));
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

#[test]
fn the_cover_reaches_the_corners_while_custom_captions_keep_their_insets() {
    use gpui::{ImageSource, ObjectFit, StyledImage, img};
    struct Banner(ImageSource);
    impl Render for Banner {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let strip = |id: &'static str| div().debug_selector(move || id.into()).h(px(20.));
            Card::new()
                .cover(
                    img(self.0.clone())
                        .h(px(60.))
                        .object_fit(ObjectFit::Cover)
                        .debug_selector(|| "cover".into())
                        .bg(cx.theme().success),
                )
                .title_slot(strip("title"))
                .description_slot(strip("description"))
                .w(px(240.))
                .rounded(px(8.))
                .pl(px(10.))
                .pr(px(18.))
                .gap(px(6.))
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, cx| {
        let source =
            br#"<svg xmlns="http://www.w3.org/2000/svg" width="160" height="90"><rect width="160" height="90"/></svg>"#;
        Banner(cx.svg_renderer().render_single_frame(source, 1.).unwrap().into())
    });
    let spacing = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert!(w.painted_quads().iter().any(|q| {
            let r = q.corner_radii.map(|r| px(r.as_f32() / w.scale_factor()));
            q.background.as_solid() == Some(cx.theme().success)
                && (r.top_left, r.top_right) == (px(7.), px(7.))
                && (r.bottom_left, r.bottom_right) == (px(0.), px(0.))
        }));
        cx.theme().space().xs
    });
    let cover = cx.debug_bounds("cover").unwrap();
    let title = cx.debug_bounds("title").unwrap();
    let description = cx.debug_bounds("description").unwrap();
    assert_eq!((cover.left(), cover.top(), cover.right()), (px(1.), px(1.), px(239.)));
    assert_eq!(cover.size.height, px(60.));
    assert_eq!(title.top() - cover.bottom(), px(6.));
    assert_eq!(description.top() - title.bottom(), spacing);
    for caption in [title, description] {
        assert_eq!((caption.left(), caption.right()), (px(11.), px(221.)));
    }
}

#[test]
fn headings_and_body_follow_theme_changes_with_or_without_activation() {
    struct Reports;
    impl Render for Reports {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let line = |id: &'static str| div().debug_selector(move || id.into()).child("Report");
            let card = |title, body| {
                Card::new()
                    .id(title)
                    .title_slot(line(title))
                    .description_slot(line(body))
            };
            div()
                .w(px(240.))
                .child(card("title", "description"))
                .child(card("interactive-title", "interactive-description").on_click(|_, _, _| {}))
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Reports);
    for (h4, expected) in [(1., 24.), (1.75, 28.)] {
        cx.update(|w, cx| {
            let mut config = treen_theme::ThemeConfig::from_json(
                r#"{"tokens":{"font":{"body_line_height":2},"typography":{"leading_snug":1.5}}}"#,
            )
            .unwrap();
            config.tokens.typography.h4.line_height = h4;
            config.resolve().unwrap().install(cx);
            w.refresh();
            w.draw(cx).clear(cx);
        });
        for id in ["title", "interactive-title"] {
            assert_eq!(cx.debug_bounds(id).unwrap().size.height, px(expected), "{id}");
        }
        for id in ["description", "interactive-description"] {
            assert_eq!(cx.debug_bounds(id).unwrap().size.height, px(28.), "{id}");
        }
    }
}

#[test]
fn actions_follow_the_app_direction_unless_overridden() {
    struct Cards;
    impl Render for Cards {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mark = |id: &'static str| div().debug_selector(move || id.into()).size(px(20.));
            div()
                .w(px(200.))
                .child(
                    Card::new()
                        .title("Report")
                        .action(mark("action"))
                        .footer(mark("footer")),
                )
                .child(Card::new().direction(LayoutDirection::Rtl).action(mark("rtl")))
                .child(Card::new().direction(LayoutDirection::Ltr).footer(mark("ltr")))
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Cards);
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        cx.update(|_, cx| direction.set_global(cx));
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let [left, right, action, footer] =
            ["rtl", "ltr", "action", "footer"].map(|id| cx.debug_bounds(id).unwrap().center().x);
        assert!(left < px(100.) && right > px(100.));
        assert_eq!(action, if direction.is_rtl() { left } else { right });
        assert_eq!(footer, action);
    }
}

#[test]
fn a_narrow_header_keeps_its_action_and_custom_accessible_name() {
    struct Report;
    impl Render for Report {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Card::new()
                .w(px(160.))
                .accessibility_label("View report")
                .title_slot(div().child("A weekly report with a long title"))
                .action(div().debug_selector(|| "mark".into()).size(px(24.)))
                .child(div().debug_selector(|| "body".into()).w_full().h_1())
                .on_click(|_, _, _| {})
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Report);
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert!(
            accessibility_nodes(w)
                .values()
                .any(|n| { n["aria"]["role"] == "Button" && n["aria"]["label"] == "View report" })
        );
    });
    let mark = cx.debug_bounds("mark").unwrap();
    let body = cx.debug_bounds("body").unwrap();
    assert_eq!(mark.size.width, px(24.));
    assert_eq!(mark.right(), body.right());
    assert!(mark.bottom() < body.origin.y);
}

#[test]
fn static_cards_leave_primary_presses_to_their_parent() {
    #[derive(Default)]
    struct Row(Vec<&'static str>);
    impl Render for Row {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let button = |id: &'static str| {
                Button::new(id)
                    .label(id)
                    .debug_selector(move || id.into())
                    .on_click(cx.listener(move |this, _, _, _| this.0.push(id)))
            };
            div()
                .id("row")
                .w(px(240.))
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, _| this.0.push("down")))
                .on_click(cx.listener(|this, _, _, _| this.0.push("row")))
                .child(
                    Card::new()
                        .title("Report")
                        .action(button("save"))
                        .footer(button("share")),
                )
        }
    }
    let mut app = themed_app();
    let (row, cx) = app.add_window_view(|_, _| Row::default());
    cx.update(|w, cx| w.draw(cx).clear(cx));
    for id in ["save", "share"] {
        let at = cx.debug_bounds(id).unwrap().center();
        cx.simulate_click(at, Modifiers::default());
    }
    let blank = point(px(32.), cx.debug_bounds("share").unwrap().center().y);
    cx.simulate_click(blank, Modifiers::default());
    cx.update(|_, cx| {
        assert_eq!(
            row.read(cx).0,
            ["down", "save", "row", "down", "share", "row", "down", "row"]
        )
    });
}

#[test]
fn a_full_width_footer_stays_full_width_and_handles_its_own_click() {
    struct Report(bool);
    impl Render for Report {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            Card::new()
                .w(px(240.))
                .title("Report")
                .on_click(|_, _, _| panic!("unexpected card click"))
                .child(div().debug_selector(|| "content".into()).w_full().h_1())
                .footer(
                    div()
                        .id("footer")
                        .debug_selector(|| "footer".into())
                        .w_full()
                        .h_6()
                        .on_click(cx.listener(|this, _, _, _| this.0 = true)),
                )
        }
    }
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Report(false));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let footer = cx.debug_bounds("footer").unwrap();
    assert_eq!(footer.size.width, cx.debug_bounds("content").unwrap().size.width);
    cx.simulate_click(footer.center(), Modifiers::default());
    cx.update(|_, cx| assert!(view.read(cx).0));
}

#[test]
fn pressing_a_body_button_never_starts_a_card_click() {
    #[derive(Default)]
    struct Report(Vec<&'static str>);
    impl Render for Report {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let record = |name| cx.listener(move |this, _: &ClickEvent, _, _| this.0.push(name));
            Card::new()
                .w(px(240.))
                .title("Report")
                .on_click(record("open"))
                .child(
                    div().child(
                        Button::new("edit")
                            .label("Edit")
                            .on_click(record("edit"))
                            .debug_selector(|| "edit".into()),
                    ),
                )
                .child(div().debug_selector(|| "body".into()).h(px(32.)))
                .footer(
                    Button::new("send")
                        .label("Send")
                        .on_click(record("send"))
                        .debug_selector(|| "send".into()),
                )
        }
    }
    let mut app = themed_app();
    let (report, cx) = app.add_window_view(|_, _| Report::default());
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let [edit, body, send] = ["edit", "body", "send"].map(|id| cx.debug_bounds(id).unwrap().center());
    cx.simulate_click(edit, Modifiers::default());
    cx.update(|_, cx| assert_eq!(report.read(cx).0, ["edit"]));
    for start in [edit, send] {
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(body, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(body, MouseButton::Left, Modifiers::default());
    }
    cx.update(|_, cx| assert_eq!(report.read(cx).0, ["edit"]));
    cx.simulate_click(body, Modifiers::default());
    cx.simulate_click(point(px(32.), send.y), Modifiers::default());
    cx.update(|_, cx| assert_eq!(report.read(cx).0, ["edit", "open", "open"]));
}

#[test]
fn all_registered_handlers_run_in_order_for_pointer_and_keyboard() {
    #[derive(Default)]
    struct Report(Vec<&'static str>);
    impl Render for Report {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            Card::new()
                .title("Report")
                .on_click(cx.listener(|this, _, _, _| this.0.push("first")))
                .id("report")
                .on_click(cx.listener(|this, _, _, _| this.0.push("second")))
                .child(div().debug_selector(|| "body".into()).size(px(40.)))
        }
    }
    let mut app = themed_app();
    let (report, cx) = app.add_window_view(|_, _| Report::default());
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let at = cx.debug_bounds("body").unwrap().center();
    cx.simulate_click(at, Modifiers::default());
    press(cx, "enter");
    cx.update(|_, cx| assert_eq!(report.read(cx).0, ["first", "second", "first", "second"]));
}

#[test]
fn card_activation_and_nested_controls_are_independent() {
    #[derive(Default)]
    struct Report(Vec<&'static str>);
    impl Render for Report {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let record = |event| cx.listener(move |this, _: &ClickEvent, _, _| this.0.push(event));
            Card::new()
                .title("Open report")
                .description("Three changes")
                .on_click(record("open"))
                .id("report")
                .w(px(240.))
                .child(div().debug_selector(|| "body".into()).size(px(40.)))
                .action(
                    Button::new("save")
                        .debug_selector(|| "action".into())
                        .label("Save")
                        .on_click(record("save")),
                )
                .footer(
                    Button::new("share")
                        .debug_selector(|| "footer".into())
                        .label("Share")
                        .on_click(record("share")),
                )
        }
    }
    let mut app = themed_app();
    let (report, cx) = app.add_window_view(|_, _| Report::default());
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let nodes = accessibility_nodes(w);
        assert!(
            nodes
                .values()
                .any(|n| n["aria"]["label"] == "Open report" && n["aria"]["description"] == "Three changes")
        );
        for name in ["Open report", "Save", "Share"] {
            assert!(
                nodes
                    .values()
                    .any(|n| n["aria"]["role"] == "Button" && n["aria"]["label"] == name),
                "{name}"
            );
        }
        w.focus_next(cx);
    });
    press(cx, "enter");
    cx.update(|w, cx| w.focus_next(cx));
    press(cx, "enter");
    cx.update(|w, cx| w.focus_next(cx));
    press(cx, "space");
    cx.update(|_, cx| assert_eq!(report.read(cx).0, ["open", "save", "share"]));
    let body = cx.debug_bounds("body").unwrap();
    let save = cx.debug_bounds("action").unwrap();
    let share = cx.debug_bounds("footer").unwrap();
    assert_eq!(share.right(), save.right());
    assert!(save.bottom() <= body.origin.y && body.bottom() <= share.origin.y);
    cx.simulate_click(body.center(), Modifiers::default());
    let card_focus = cx.update(|w, cx| w.focused(cx).expect("card focus"));
    cx.simulate_click(save.center(), Modifiers::default());
    cx.simulate_click(share.center(), Modifiers::default());
    cx.update(|w, cx| {
        assert_eq!(report.read(cx).0, ["open", "save", "share", "open", "save", "share"]);
        // Pointer activation of a button leaves keyboard focus where it was.
        assert!(card_focus.is_focused(w));
    });
    press(cx, "space");
    cx.update(|_, cx| assert_eq!(report.read(cx).0.last(), Some(&"open")));
}
