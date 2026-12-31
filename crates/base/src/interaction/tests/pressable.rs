use super::*;

#[test]
fn a_container_respects_claimed_presses_and_exposes_only_enabled_actions() {
    #[derive(Default)]
    struct Row {
        disabled: bool,
        count: usize,
    }
    impl Render for Row {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mut clicks = crate::ClickHandlers::default();
            clicks.push(cx.listener(|row, _, _, _| row.count += 1));
            Pressable::container("row", clicks)
                .accessibility_label("Row")
                .disabled(self.disabled)
                .w(px(120.))
                .h(px(40.))
                .child(
                    div()
                        .size(px(40.))
                        .on_mouse_down(MouseButton::Left, |_, w, _| w.prevent_default()),
                )
        }
    }
    let mut app = TestAppContext::single();
    let (row, cx) = app.add_window_view(|_, _| Row::default());
    cx.simulate_accessibility_activation();
    for disabled in [false, true, false] {
        cx.update(|w, cx| {
            row.update(cx, |row, cx| {
                row.disabled = disabled;
                row.count = 0;
                cx.notify();
            });
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            let node = nodes.values().find(|n| n["aria"]["label"] == "Row").unwrap();
            assert_eq!(supports_action(&node["aria"], "Click"), !disabled);
        });
        cx.simulate_mouse_down(point(px(20.), px(20.)), MouseButton::Left, Modifiers::default());
        cx.update(|w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        });
        cx.simulate_mouse_up(point(px(20.), px(20.)), MouseButton::Left, Modifiers::default());
        cx.update(|_, cx| assert_eq!(row.read(cx).count, 0));
        cx.simulate_click(point(px(80.), px(20.)), Modifiers::default());
        cx.update(|_, cx| assert_eq!(row.read(cx).count, usize::from(!disabled)));
    }
}

#[test]
fn reading_focus_before_layout_keeps_the_same_target_as_lazy_binding() {
    struct Page {
        read_early: bool,
    }

    impl Render for Page {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mut button = Pressable::new("save");
            if self.read_early {
                assert!(button.focus_handle(window, cx).is_focused(window));
            }
            // Match Button's direct render. Returning Pressable here would
            // introduce a separate GPUI namespace after the early read.
            gpui::RenderOnce::render(button, window, cx)
        }
    }

    let mut app = TestAppContext::single();
    let (page, cx) = app.add_window_view(|_, _| Page { read_early: false });
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.focus_next(cx);
        let focus = w.focused(cx).unwrap();
        for read_early in [true, false, true] {
            page.update(cx, |page, cx| {
                page.read_early = read_early;
                cx.notify();
            });
            w.draw(cx).clear(cx);
            assert!(focus.is_focused(w));
        }
    });
}

#[test]
fn a_control_keeps_its_own_focus_when_disabled_and_reenabled() {
    let mut app = TestAppContext::single();
    let (view, cx) = setup(&mut app, false);
    cx.simulate_click(point(px(60.), px(20.)), Modifiers::default());
    let focus = cx.update(|w, cx| w.focused(cx).unwrap());
    temporarily_disable(&view, cx);
    press(cx, "space");
    cx.update(|w, cx| {
        assert!(focus.is_focused(w));
        assert_eq!(view.read(cx).values.check, Some(false));
        assert_eq!(view.read(cx).values.parent, 0);
    });
}

#[test]
fn disabling_between_mouse_down_and_up_cancels_only_that_press() {
    let mut app = TestAppContext::single();
    let (view, cx) = setup(&mut app, false);
    let position = point(px(20.), px(20.));
    cx.simulate_mouse_down(position, MouseButton::Left, Modifiers::default());
    temporarily_disable(&view, cx);
    cx.simulate_mouse_up(position, MouseButton::Left, Modifiers::default());
    cx.update(|_, cx| assert_eq!(view.read(cx).values.button, 0));
    cx.simulate_click(position, Modifiers::default());
    cx.update(|_, cx| assert_eq!(view.read(cx).values.button, 1));
}

#[test]
fn disabling_between_key_down_and_up_cancels_the_press_without_losing_focus() {
    let mut app = TestAppContext::single();
    let (view, cx) = setup(&mut app, false);
    focus_button(&view, cx);
    let keystroke = key_down(cx, "space");
    temporarily_disable(&view, cx);
    cx.simulate_event(KeyUpEvent { keystroke });
    cx.update(|w, cx| {
        assert!(view.read(cx).focus.is_focused(w));
        assert_eq!(view.read(cx).values.button, 0);
    });
    press(cx, "space");
    cx.update(|_, cx| assert_eq!(view.read(cx).values.button, 1));
}

#[test]
fn tab_order_respects_custom_indices_and_skips_disabled_and_opted_out_controls() {
    struct Group([FocusHandle; 4]);

    impl Render for Group {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let [last, first, skipped, disabled] = &self.0;
            div()
                .tab_group()
                .child(Pressable::new("last").track_focus(last).tab_index(4))
                .child(Pressable::new("first").tab_index(1).track_focus(first))
                .child(Pressable::new("skip").track_focus(skipped).tab_index(2).tab_stop(false))
                .child(
                    Pressable::new("disabled")
                        .track_focus(disabled)
                        .tab_index(3)
                        .disabled(true),
                )
        }
    }

    let mut app = TestAppContext::single();
    let (group, cx) = app.add_window_view(|_, cx| Group(std::array::from_fn(|_| cx.focus_handle())));
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let [last, first, skipped, _] = group.read(cx).0.clone();
        w.focus_next(cx);
        assert!(first.is_focused(w));
        w.focus_next(cx);
        assert!(last.is_focused(w));
        w.focus_prev(cx);
        assert!(first.is_focused(w));
        skipped.focus(w, cx);
        assert!(skipped.is_focused(w));
        w.focus_next(cx);
        assert!(last.is_focused(w));
    });
}

#[test]
fn keyboard_activates_once_and_disabling_a_focused_control_blocks_activation() {
    let mut app = TestAppContext::single();
    let (view, cx) = setup(&mut app, false);
    focus_button(&view, cx);
    press(cx, "enter");
    press(cx, "space");
    cx.update(|w, cx| {
        assert_eq!(view.read(cx).values.button, 2);
        view.update(cx, |s, cx| {
            s.disabled = true;
            cx.notify();
        });
        w.draw(cx).clear(cx);
    });
    press(cx, "enter");
    cx.update(|_, cx| assert_eq!(view.read(cx).values.button, 2));
}

#[test]
fn accessibility_exposes_roles_values_and_only_enabled_actions() {
    for disabled in [false, true] {
        let mut app = TestAppContext::single();
        let (_, cx) = setup(&mut app, disabled);
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            for (label, role, toggled) in [
                ("Submit", "Button", None),
                ("Select all", "CheckBox", Some("Mixed")),
                ("Sync", "Switch", Some("False")),
            ] {
                let node = nodes
                    .values()
                    .map(|n| &n["aria"])
                    .find(|n| n["label"] == label)
                    .unwrap_or_else(|| panic!("Missing {label} in {nodes:?}"));
                assert_eq!(node["role"], role);
                assert_eq!(node["toggled"].as_str(), toggled);
                if label == "Submit" {
                    assert_eq!(node["description"], "Submit the form");
                }
                assert_eq!(supports_action(node, "Click"), !disabled, "{label}");
            }
        });
    }
}

#[test]
fn moving_focus_cancels_an_unfinished_key_press() {
    let mut app = TestAppContext::single();
    let (view, cx) = setup(&mut app, false);
    focus_button(&view, cx);
    let keystroke = key_down(cx, "space");
    cx.update(|w, cx| {
        w.focus_next(cx);
        w.draw(cx).clear(cx);
    });
    cx.simulate_event(KeyUpEvent { keystroke });
    cx.update(|_, cx| {
        assert_eq!(view.read(cx).values.button, 0);
        assert_eq!(view.read(cx).values.check, None);
    });
    press(cx, "space");
    cx.update(|_, cx| assert_eq!(view.read(cx).values.check, Some(true)));
}

#[test]
fn disabled_controls_block_pointer_activation_including_parent_rows() {
    let mut app = TestAppContext::single();
    let (view, cx) = setup(&mut app, true);
    for x in [20., 60., 100.] {
        let at = point(px(x), px(20.));
        cx.simulate_click(at, Modifiers::default());
        cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
        cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
    }
    cx.update(|_, cx| {
        let values = &view.read(cx).values;
        assert_eq!(values.button, 0);
        assert_eq!(values.check, None);
        assert!(!values.switch);
        assert_eq!(values.parent, 0);
        assert_eq!(values.context_menus, 3);
    });
}
