use super::*;

fn with_click_listeners(app: &mut TestAppContext) -> (gpui::Entity<Controls>, &mut VisualTestContext) {
    let (view, cx) = setup(app, false);
    cx.update(|w, cx| {
        view.update(cx, |s, cx| {
            s.observe_clicks = true;
            cx.notify();
        });
        w.draw(cx).clear(cx);
    });
    (view, cx)
}

#[test]
fn adding_a_click_listener_preserves_the_change_and_stops_the_row() {
    for (x, control) in [(60., "checkbox"), (100., "switch")] {
        let mut app = TestAppContext::single();
        let (view, cx) = with_click_listeners(&mut app);
        cx.simulate_click(point(px(x), px(20.)), Modifiers::default());
        cx.update(|w, cx| {
            let values = &view.read(cx).values;
            assert_eq!(values.events, [control, "click"]);
            assert_eq!(values.parent, 0);
            w.draw(cx).clear(cx);
        });
        press(cx, "space");
        press(cx, "enter");
        cx.update(|_, cx| {
            let values = &view.read(cx).values;
            assert_eq!(values.events, [control, "click", control, "click", control, "click"]);
            assert_eq!(values.parent, 0);
        });
    }
}

#[test]
fn mixed_becomes_checked_and_toggles_do_not_trigger_the_row() {
    let mut app = TestAppContext::single();
    let (view, cx) = setup(&mut app, false);
    cx.simulate_click(point(px(60.), px(20.)), Modifiers::default());
    cx.update(|w, cx| {
        assert_eq!(view.read(cx).values.check, Some(true));
        w.draw(cx).clear(cx);
    });
    press(cx, "space");
    cx.simulate_click(point(px(100.), px(20.)), Modifiers::default());
    cx.update(|_, cx| {
        let values = &view.read(cx).values;
        assert_eq!(values.check, Some(false));
        assert!(values.switch);
        assert_eq!(values.parent, 0);
    });
}

#[test]
fn releasing_outside_a_toggle_does_not_click_the_row() {
    let mut app = TestAppContext::single();
    let (view, cx) = with_click_listeners(&mut app);
    for x in [60., 100.] {
        cx.simulate_mouse_down(point(px(x), px(20.)), MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(point(px(150.), px(20.)), MouseButton::Left, Modifiers::default());
    }
    cx.update(|_, cx| {
        let values = &view.read(cx).values;
        assert!(values.events.is_empty());
        assert_eq!(values.check, None);
        assert!(!values.switch);
        assert_eq!(values.parent, 0);
    });
    cx.simulate_click(point(px(150.), px(20.)), Modifiers::default());
    cx.update(|_, cx| assert_eq!(view.read(cx).values.parent, 1));
}

#[test]
fn right_clicks_on_toggles_still_reach_the_row_context_menu() {
    let mut app = TestAppContext::single();
    let (view, cx) = with_click_listeners(&mut app);
    for x in [60., 100.] {
        let position = point(px(x), px(20.));
        cx.simulate_mouse_down(position, MouseButton::Right, Modifiers::default());
        cx.simulate_mouse_up(position, MouseButton::Right, Modifiers::default());
    }
    cx.update(|_, cx| {
        let values = &view.read(cx).values;
        assert_eq!(values.context_menus, 2);
        assert!(values.events.is_empty());
        assert_eq!(values.check, None);
        assert!(!values.switch);
    });
}

#[test]
fn cancelling_a_press_discards_both_callbacks() {
    let mut app = TestAppContext::single();
    let (view, cx) = with_click_listeners(&mut app);
    for x in [60., 100.] {
        let position = point(px(x), px(20.));
        cx.simulate_mouse_down(position, MouseButton::Left, Modifiers::default());
        temporarily_disable(&view, cx);
        cx.simulate_mouse_up(position, MouseButton::Left, Modifiers::default());
    }
    cx.update(|_, cx| {
        let values = &view.read(cx).values;
        assert!(values.events.is_empty());
        assert_eq!(values.parent, 0);
    });
}

#[test]
fn only_passive_indicators_leave_the_click_to_the_row() {
    #[derive(Default)]
    struct Row {
        clicks: usize,
        parent: usize,
    }

    impl Render for Row {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .id("row")
                .flex()
                .on_click(cx.listener(|this, _, _, _| this.parent += 1))
                .child(checkbox("passive", false, false, None).size(px(40.)))
                .child(
                    switch("active", false, None)
                        .size(px(40.))
                        .on_click(cx.listener(|this, _, _, _| this.clicks += 1)),
                )
        }
    }

    let mut app = TestAppContext::single();
    let (view, cx) = app.add_window_view(|_, _| Row::default());
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.simulate_click(point(px(20.), px(20.)), Modifiers::default());
    cx.update(|_, cx| assert_eq!(view.read(cx).parent, 1));
    cx.simulate_click(point(px(60.), px(20.)), Modifiers::default());
    cx.update(|_, cx| {
        let row = view.read(cx);
        assert_eq!((row.clicks, row.parent), (1, 1));
    });
}
