use super::*;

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
