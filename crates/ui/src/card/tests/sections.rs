use super::*;

#[test]
fn spacing_changes_the_inset_and_gap_independently_of_the_title_size() {
    struct Cards;
    impl Render for Cards {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let line = |id: &'static str| div().debug_selector(move || id.into()).child("Report");
            let report = |card: Card, title, body| card.id(title).title_slot(line(title)).child(line(body));
            crate::v_flex()
                .w(px(200.))
                .child(report(Card::new(), "title", "body"))
                .child(report(Card::new().small(), "small", "small-body"))
                .child(report(Card::new().spacing(px(12.)), "tight", "tight-body"))
                .child(report(Card::new().small().spacing(px(24.)), "wide", "wide-body"))
                .child(report(Card::new().spacing(px(24.)).small(), "reverse", "reverse-body"))
                .child(report(
                    Card::new().p_0().gap_0().spacing(px(24.)),
                    "flush",
                    "flush-body",
                ))
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Cards);
    let space = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        cx.theme().space()
    });
    let mut bounds = |id| cx.debug_bounds(id).unwrap();
    let regular = bounds("title").size.height;
    let small = bounds("small").size.height;
    let body_height = bounds("body").size.height;
    assert!(small < regular);
    for (title, body, spacing, height) in [
        ("title", "body", space.s16, regular),
        ("small", "small-body", space.s12, small),
        ("tight", "tight-body", px(12.), regular),
        ("wide", "wide-body", px(24.), small),
        ("reverse", "reverse-body", px(24.), small),
        ("flush", "flush-body", px(0.), regular),
    ] {
        let heading = bounds(title);
        let content = bounds(body);
        assert_eq!((heading.left(), content.left()), (spacing, spacing), "{title}");
        assert_eq!(content.top() - heading.bottom(), spacing, "{title}");
        assert_eq!(heading.size.height, height, "{title}");
        assert_eq!(content.size.height, body_height, "{body}");
    }
}

#[test]
fn footer_shares_the_card_background_and_body_inset() {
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
        ("regular", space.s16),
        ("footer", space.s16),
        ("small", space.s12),
        ("custom", px(5.)),
        ("borderless", space.s16),
    ] {
        let bounds = cx.debug_bounds(id).unwrap();
        assert_eq!(bounds.origin.x, inset, "{id}");
        assert_eq!(bounds.size.width, px(200.) - inset * 2., "{id}");
    }
    let footer = cx.debug_bounds("footer").unwrap();
    assert_eq!(footer.top() - cx.debug_bounds("regular").unwrap().bottom(), space.s16);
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
                    .footer_style(|s| s.px(px(12.)).pt(px(6.)).bg(cx.theme().muted))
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
            cx.theme().space().s16,
        )
    });
    let title = cx.debug_bounds("title").unwrap();
    let action = cx.debug_bounds("action").unwrap();
    let first = cx.debug_bounds("first").unwrap();
    let second = cx.debug_bounds("second").unwrap();
    let footer = cx.debug_bounds("footer").unwrap();
    assert_eq!((title.left(), action.right()), (px(20.), px(240.)));
    assert_eq!(title.top(), inset);
    assert_eq!(header.bottom() - title.bottom(), px(7.));
    assert_eq!((header.left(), header.right()), (px(0.), px(260.)));
    assert_eq!((first.left(), first.right()), (header.left(), header.right()));
    assert_eq!(first.top(), header.bottom());
    assert_eq!(second.top() - first.bottom(), px(3.));
    assert_eq!(footer.top() - second.bottom(), px(6.));
    assert_eq!((footer.left(), footer.right()), (px(12.), px(248.)));
    cx.update(|w, cx| assert_eq!(fill_at(w, footer.center()), Some(cx.theme().muted)));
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
                        .footer_style(|s| s.pt_2())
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
    assert_eq!(first.origin, point(px(0.), px(0.)));
    assert_eq!(first.right(), px(200.));
    assert_eq!(second.top() - first.bottom(), px(5.));
    assert_eq!(next.top() - second.bottom(), px(0.));
    assert_eq!((next.left(), next.right()), (first.left(), first.right()));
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
                && (r.top_left, r.top_right) == (px(8.), px(8.))
                && (r.bottom_left, r.bottom_right) == (px(0.), px(0.))
        }));
        cx.theme().space().s4
    });
    let cover = cx.debug_bounds("cover").unwrap();
    let title = cx.debug_bounds("title").unwrap();
    let description = cx.debug_bounds("description").unwrap();
    assert_eq!((cover.left(), cover.top(), cover.right()), (px(0.), px(0.), px(240.)));
    assert_eq!(cover.size.height, px(60.));
    assert_eq!(title.top() - cover.bottom(), px(6.));
    assert_eq!(description.top() - title.bottom(), spacing);
    for caption in [title, description] {
        assert_eq!((caption.left(), caption.right()), (px(10.), px(222.)));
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
