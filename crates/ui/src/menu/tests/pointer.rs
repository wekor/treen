use super::*;

#[test]
fn resting_on_an_item_opens_its_submenu_beside_it_and_resting_elsewhere_closes_it() {
    let mut app = themed_app();
    let (menu, hits, cx) = open_nested(&mut app);
    let levels = |cx: &mut VisualTestContext| cx.update(|_, cx| menu.read(cx).state().levels().len());
    rest(cx, "Share", 50);
    assert_eq!(levels(cx), 1, "the submenu waits for the pointer to rest");
    rest(cx, "Share", 60);
    assert_eq!(levels(cx), 2);
    // The parent keeps the keyboard until the pointer or an arrow key enters the submenu.
    cx.update(|_, cx| {
        assert_eq!(
            (
                menu.read(cx).state().active_depth(),
                menu.read(cx).state().levels()[1].selected
            ),
            (0, None)
        )
    });
    let (share, link) = (cx.debug_bounds("Share").unwrap(), cx.debug_bounds("Email").unwrap());
    assert!(link.left() > share.right());
    assert!(
        (link.top() - share.top()).abs() < px(1.),
        "{link:?} lines up with {share:?}"
    );
    rest(cx, "More", 110);
    assert_eq!(levels(cx), 3);
    cx.update(|_, cx| assert_eq!(menu.read(cx).state().active_depth(), 1));
    // Returning to a sibling closes the deeper level, and to another root item closes all.
    rest(cx, "Link", 110);
    assert_eq!(levels(cx), 2);
    rest(cx, "Edit", 110);
    assert_eq!(levels(cx), 1);
    rest(cx, "Share", 110);
    let at = cx.debug_bounds("Link").unwrap().center();
    cx.simulate_click(at, Modifiers::default());
    assert_eq!(hits.get(), 1);
    cx.update(|_, cx| assert!(menu.read(cx).state().is_dismissed()));
}

#[test]
fn entering_an_empty_submenu_cancels_its_pending_hover_build() {
    let mut app = themed_app();
    let builds = Rc::new(Cell::new(0));
    let count = builds.clone();
    let (menu, cx) = mount(&mut app, |w, cx| {
        PopupMenu::build(w, cx, |menu, _, _| {
            menu.item(submenu("Empty", move |child, _, _| {
                count.set(count.get() + 1);
                child
            }))
        })
    });
    rest(cx, "Empty", 50);
    press(cx, "right");
    assert_eq!(builds.get(), 1);
    wait(cx, 110);
    assert_eq!(builds.get(), 1);
    cx.update(|_, cx| assert_eq!(menu.read(cx).state().levels().len(), 1));
}

#[test]
fn the_pointer_can_cross_other_items_on_its_way_to_an_open_submenu() {
    let mut app = themed_app();
    let (menu, _, cx) = open_nested(&mut app);
    let state = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            (
                menu.read(cx).state().levels().len(),
                menu.read(cx).state().levels()[0].selected,
            )
        })
    };
    let share = cx.debug_bounds("Share").unwrap().center();
    let below = cx.debug_bounds("Empty").unwrap().center();
    cx.simulate_mouse_move(share, None, Modifiers::default());
    wait(cx, 110);
    assert_eq!(state(cx), (2, Some(1)));
    // Down and toward the submenu: the item below is crossed, not chosen.
    let crossing = point(cx.debug_bounds("Email").unwrap().left() - px(24.), below.y);
    cx.simulate_mouse_move(crossing, None, Modifiers::default());
    wait(cx, 200);
    assert_eq!(state(cx), (2, Some(1)));
    // Arriving in the submenu keeps it open after the grace period.
    let link = cx.debug_bounds("Link").unwrap().center();
    cx.simulate_mouse_move(link, None, Modifiers::default());
    wait(cx, 400);
    assert_eq!(state(cx), (2, Some(1)));
    cx.update(|_, cx| assert_eq!(menu.read(cx).state().levels()[1].selected, Some(1)));

    // Resting on the crossed item instead chooses it and closes the submenu.
    cx.simulate_mouse_move(share, None, Modifiers::default());
    cx.simulate_mouse_move(crossing, None, Modifiers::default());
    wait(cx, 310);
    assert_eq!(state(cx).1, Some(2));
    wait(cx, 110);
    assert_eq!(state(cx), (1, Some(2)));

    // Moving straight down, away from the submenu, chooses the item at once.
    cx.simulate_mouse_move(share, None, Modifiers::default());
    wait(cx, 110);
    assert_eq!(state(cx), (2, Some(1)));
    cx.simulate_mouse_move(share, None, Modifiers::default());
    cx.simulate_mouse_move(point(share.x, below.y), None, Modifiers::default());
    assert_eq!(state(cx).1, Some(2));
}

#[test]
fn a_press_inside_a_submenu_keeps_the_dropdown_open_and_a_press_outside_closes_it() {
    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(
                Button::new("trigger")
                    .label("Menu")
                    .debug_selector(|| "trigger".into())
                    .dropdown_menu(move |menu, _, _| {
                        menu.item(submenu("Share", move |menu, _, _| {
                            menu.item(item("Email").disabled(true)).item(item("Link"))
                        }))
                    }),
            )
        }
    }
    let mut app = themed_app();
    app.update(|cx| cx.set_reduce_motion(true));
    let (_, cx) = app.add_window_view(|_, _| Host);
    cx.simulate_accessibility_activation();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let items = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let nodes = accessibility_nodes(window);
            nodes.values().filter(|n| n["aria"]["role"] == "MenuItem").count()
        })
    };
    let at = cx.debug_bounds("trigger").unwrap().center();
    cx.simulate_click(at, Modifiers::default());
    assert_eq!(items(cx), 1);
    let share = cx.debug_bounds("Share").unwrap().center();
    cx.simulate_mouse_move(share, None, Modifiers::default());
    wait(cx, 110);
    assert_eq!(items(cx), 3);
    // A disabled item runs nothing, so only the outside-press rule could close the menu.
    let email = cx.debug_bounds("Email").unwrap();
    assert!(email.left() > cx.debug_bounds("Share").unwrap().right());
    cx.simulate_click(email.center(), Modifiers::default());
    assert_eq!(items(cx), 3);
    cx.simulate_click(point(px(600.), px(500.)), Modifiers::default());
    assert_eq!(items(cx), 0);
}

#[test]
fn leaving_before_the_delay_cancels_opening_even_after_reentering() {
    let mut app = themed_app();
    let (menu, _, cx) = open_nested(&mut app);
    let outside = point(px(590.), px(470.));
    rest(cx, "Share", 80);
    cx.simulate_mouse_move(outside, None, Modifiers::default());
    wait(cx, 120);
    cx.update(|_, cx| assert_eq!(menu.read(cx).state().levels().len(), 1));
    rest(cx, "Share", 70);
    cx.simulate_mouse_move(outside, None, Modifiers::default());
    wait(cx, 10);
    rest(cx, "Share", 50);
    cx.update(|_, cx| assert_eq!(menu.read(cx).state().levels().len(), 1));
    wait(cx, 60);
    cx.update(|_, cx| assert_eq!(menu.read(cx).state().levels().len(), 2));
}

#[test]
fn hovering_the_keyboard_selection_can_open_and_reopen_it() {
    let mut app = themed_app();
    let (menu, _, cx) = open_nested(&mut app);
    for key in ["down", "down"] {
        press(cx, key);
    }
    rest(cx, "Share", 110);
    cx.update(|_, cx| assert_eq!(menu.read(cx).state().levels().len(), 2));
    press(cx, "right");
    press(cx, "left");
    wait(cx, 110);
    cx.update(|_, cx| assert_eq!(menu.read(cx).state().levels().len(), 1));
    rest(cx, "Share", 110);
    cx.update(|_, cx| assert_eq!(menu.read(cx).state().levels().len(), 2));
}

#[test]
fn hovering_a_disabled_item_clears_the_previous_command() {
    let mut app = themed_app();
    let (menu, hits, cx) = open_nested(&mut app);
    rest(cx, "Share", 110);
    rest(cx, "Link", 0);
    rest(cx, "Email", 0);
    press(cx, "enter");
    assert_eq!(hits.get(), 0);
    cx.update(|_, cx| {
        let menu = menu.read(cx);
        assert!(!menu.state().is_dismissed());
        assert_eq!(menu.state().levels()[1].selected, None);
    });
    press(cx, "down");
    press(cx, "enter");
    assert_eq!(hits.get(), 1);
}

#[test]
fn returning_to_a_trigger_closes_only_its_deeper_descendants() {
    let mut app = themed_app();
    let (menu, _, cx) = open_nested(&mut app);
    rest(cx, "Share", 110);
    rest(cx, "More", 110);
    assert!(cx.debug_bounds("Deep").is_some());
    rest(cx, "Share", 110);
    cx.update(|window, cx| {
        let menu = menu.read(cx);
        assert_eq!(menu.state().levels().len(), 2);
        assert_eq!(menu.state().levels()[1].open, None);
        assert_active(window, "Share");
    });
    press(cx, "escape");
    cx.update(|_, cx| {
        assert_eq!(menu.read(cx).state().levels().len(), 1);
        assert!(!menu.read(cx).state().is_dismissed());
    });
}

#[test]
fn clicking_a_trigger_opens_immediately_and_preserves_the_diagonal_path() {
    let mut app = themed_app();
    let (menu, hits, cx) = open_nested(&mut app);
    let share = cx.debug_bounds("Share").unwrap().center();
    cx.simulate_click(share, Modifiers::default());
    wait(cx, 0);
    let crossing = point(
        cx.debug_bounds("Email").unwrap().left() - px(24.),
        cx.debug_bounds("Empty").unwrap().center().y,
    );
    cx.simulate_mouse_move(crossing, None, Modifiers::default());
    wait(cx, 180);
    cx.update(|_, cx| assert_eq!(menu.read(cx).state().levels()[0].open, Some(1)));
    let link = cx.debug_bounds("Link").unwrap().center();
    cx.simulate_click(link, Modifiers::default());
    assert_eq!(hits.get(), 1);
}

#[test]
fn pressing_and_releasing_on_different_commands_does_not_activate_either() {
    use gpui::MouseButton;
    let mut app = themed_app();
    let (menu, hits, cx) = open_nested(&mut app);
    rest(cx, "Share", 110);
    let link = cx.debug_bounds("Link").unwrap().center();
    let more = cx.debug_bounds("More").unwrap().center();
    for (down, up) in [(link, more), (more, link)] {
        cx.simulate_mouse_down(down, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(up, MouseButton::Left, Modifiers::default());
        wait(cx, 0);
        cx.update(|_, cx| {
            let menu = menu.read(cx);
            assert_eq!(menu.state().levels().len(), 2);
            assert!(!menu.state().is_dismissed());
        });
    }
    assert_eq!(hits.get(), 0);
}

#[test]
fn a_click_on_a_disabled_child_does_not_leave_the_previous_command_armed() {
    let mut app = themed_app();
    let (menu, hits, cx) = open_nested(&mut app);
    for key in ["down", "down", "right"] {
        press(cx, key);
    }
    let at = cx.debug_bounds("Email").unwrap().center();
    cx.simulate_click(at, Modifiers::default());
    press(cx, "enter");
    assert_eq!(hits.get(), 0);
    cx.update(|_, cx| assert!(!menu.read(cx).state().is_dismissed()));
}

#[test]
fn keyboard_navigation_cancels_a_pending_hover_and_searches_only_the_active_panel() {
    let mut app = themed_app();
    let (menu, _, cx) = open_nested(&mut app);
    rest(cx, "Share", 80);
    press(cx, "d");
    wait(cx, 130);
    cx.update(|w, cx| {
        assert_active(w, "Delete");
        assert_eq!(menu.read(cx).state().levels().len(), 1);
    });
    for key in ["s", "right", "m", "d"] {
        press(cx, key);
    }
    cx.update(|w, _| assert_active(w, "More"));
    press(cx, "right");
    cx.update(|w, _| assert_active(w, "Deep"));
}
