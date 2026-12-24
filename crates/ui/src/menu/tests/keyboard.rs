use gpui::ClickEvent;
use treen_base::LayoutDirection;

use super::*;

#[test]
fn arrow_keys_enter_and_leave_submenus_and_a_nested_command_closes_the_whole_menu() {
    for (rtl, open, close) in [(false, "right", "left"), (true, "left", "right")] {
        let mut app = themed_app();
        let (menu, hits, cx) = open_nested(&mut app);
        cx.update(|_, cx| {
            let direction = if rtl {
                LayoutDirection::Rtl
            } else {
                LayoutDirection::Ltr
            };
            direction.set_global(cx);
        });
        let state = |cx: &mut VisualTestContext| {
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
                let menu = menu.read(cx);
                let selected: Vec<_> = menu.state().levels().iter().map(|level| level.selected).collect();
                (menu.state().active_depth(), selected)
            })
        };
        // A leaf has nothing to open, and the root has no parent to return to.
        press(cx, "down");
        press(cx, open);
        press(cx, close);
        assert_eq!(state(cx), (0, vec![Some(0)]), "rtl {rtl}");
        press(cx, "down");
        press(cx, open);
        // The first available item is highlighted, past the disabled one.
        assert_eq!(state(cx), (1, vec![Some(1), Some(1)]), "rtl {rtl}");
        cx.update(|window, _| {
            let nodes = accessibility_nodes(window);
            let item = |label: &str| {
                nodes
                    .values()
                    .find(|n| n["aria"]["role"] == "MenuItem" && n["aria"]["label"] == label)
                    .unwrap_or_else(|| panic!("{label} should be exposed"))
            };
            assert_eq!(item("Share")["aria"]["expanded"], true);
            let can_click = |label| {
                item(label)["aria"]["on_action"]
                    .as_array()
                    .is_some_and(|actions| actions.iter().any(|a| a == "Click"))
            };
            assert!(can_click("Share"));
            assert!(can_click("Link"));
            assert!(!can_click("Email"));
            assert_active(window, "Link");
            assert_eq!(nodes.values().filter(|n| n["aria"]["role"] == "Menu").count(), 2);
        });
        press(cx, close);
        assert_eq!(state(cx), (0, vec![Some(1)]), "rtl {rtl}");
        // Enter and Space open a submenu as the arrow does.
        press(cx, "enter");
        press(cx, "down");
        press(cx, "space");
        assert_eq!(state(cx), (2, vec![Some(1), Some(2), Some(0)]), "rtl {rtl}");
        cx.update(|window, _| assert_active(window, "Deep"));
        press(cx, close);
        assert_eq!(state(cx), (1, vec![Some(1), Some(2)]), "rtl {rtl}");
        press(cx, "up");
        assert_eq!(hits.get(), 0);
        press(cx, "enter");
        assert_eq!(hits.get(), 1);
        cx.update(|_, cx| assert!(menu.read(cx).state().is_dismissed()));
    }
}

#[test]
fn escape_returns_to_each_trigger_and_an_empty_submenu_stays_closed() {
    let mut app = themed_app();
    let (menu, _, cx) = open_nested(&mut app);
    for key in ["down", "down", "down", "right"] {
        press(cx, key);
    }
    cx.update(|_, cx| {
        let menu = menu.read(cx);
        assert_eq!(
            (
                menu.state().levels().len(),
                menu.state().active_depth(),
                menu.state().levels()[0].open
            ),
            (1, 0, None)
        );
        assert_eq!(menu.state().levels()[0].selected, Some(2));
    });
    for key in ["up", "right", "down", "right"] {
        press(cx, key);
    }
    cx.update(|_, cx| {
        assert_eq!(
            (
                menu.read(cx).state().levels().len(),
                menu.read(cx).state().active_depth()
            ),
            (3, 2)
        )
    });
    for (depth, trigger) in [(1, "More"), (0, "Share")] {
        press(cx, "escape");
        cx.update(|window, cx| {
            let menu = menu.read(cx);
            assert!(!menu.state().is_dismissed());
            assert_eq!(
                (menu.state().levels().len(), menu.state().active_depth()),
                (depth + 1, depth)
            );
            assert_eq!(menu.state().levels()[depth].open, None);
            assert_active(window, trigger);
        });
    }
    press(cx, "escape");
    cx.update(|_, cx| assert!(menu.read(cx).state().is_dismissed()));
}

#[test]
fn a_disabled_submenu_is_skipped_by_keyboard_search_and_pointer() {
    let mut app = themed_app();
    let (menu, cx) = mount(&mut app, |w, cx| {
        PopupMenu::build(w, cx, |m, _, _| {
            m.item(
                submenu("Share", |_, _, _| panic!("disabled submenu was built"))
                    .icon(crate::IconName::Copy)
                    .disabled(true),
            )
            .item(item("Edit"))
        })
    });
    press(cx, "down");
    press(cx, "s");
    press(cx, "right");
    cx.update(|w, _| {
        assert_active(w, "Edit");
        let nodes = accessibility_nodes(w);
        let share = nodes.values().find(|node| node["aria"]["label"] == "Share").unwrap();
        assert_eq!(share["aria"]["expanded"], false);
        assert!(
            !share["aria"]["on_action"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v == "Click"))
        );
    });
    rest(cx, "Share", 120);
    let at = cx.debug_bounds("Share").unwrap().center();
    cx.simulate_click(at, Modifiers::default());
    press(cx, "enter");
    cx.update(|_, cx| {
        let menu = menu.read(cx);
        assert!(!menu.state().is_dismissed());
        assert_eq!(menu.state().levels().len(), 1);
        assert_eq!(menu.state().levels()[0].selected, None);
    });
}

#[test]
fn a_submenu_rebuilds_only_when_reopened_and_reads_the_latest_state() {
    let mut app = themed_app();
    let builds = Rc::new(Cell::new(0));
    let calls = builds.clone();
    let (_, cx) = mount(&mut app, |w, cx| {
        PopupMenu::build(w, cx, |m, _, _| {
            m.item(submenu("Actions", move |m, _, _| {
                calls.set(calls.get() + 1);
                m.item(PopupMenuItem::new(format!("Action {}", calls.get())))
            }))
        })
    });
    assert_eq!(builds.get(), 0);
    rest(cx, "Actions", 110);
    press(cx, "right");
    cx.update(|w, _| assert_active(w, "Action 1"));
    press(cx, "escape");
    press(cx, "right");
    cx.update(|w, _| assert_active(w, "Action 2"));
    assert_eq!(builds.get(), 2);
}

#[test]
fn typing_skips_disabled_commands_and_cycles_without_activating_until_enter() {
    let mut app = themed_app();
    let hits = Rc::new(Cell::new(0));
    let count = hits.clone();
    let (menu, cx) = mount(&mut app, |w, cx| {
        PopupMenu::build(w, cx, |m, _, _| {
            m.item(PopupMenuItem::new("Build").disabled(true))
                .separator()
                .item(PopupMenuItem::new("Back"))
                .item(
                    PopupMenuItem::element(|_, _| div())
                        .accessibility_label("Browse")
                        .on_click(move |_, _, _| count.set(count.get() + 1)),
                )
                .item(PopupMenuItem::new("Rename"))
                .item(PopupMenuItem::new("  ändern"))
        })
    });
    for (key, expected) in [
        ("ctrl-b", None),
        ("alt-b", None),
        ("fn-b", None),
        ("cmd-shift-b", None),
        ("shift-b", Some(2)),
        ("b", Some(3)),
        ("b", Some(2)),
        ("r", Some(3)),
    ] {
        press(cx, key);
        cx.update(|_, cx| assert_eq!(menu.read(cx).state().levels()[0].selected, expected, "{key}"));
    }
    cx.executor().advance_clock(Duration::from_millis(500));
    press(cx, "r");
    cx.update(|_, cx| assert_eq!(menu.read(cx).state().levels()[0].selected, Some(4)));
    let mut keystroke = gpui::Keystroke::parse("q").unwrap();
    keystroke.key_char = Some("Ä".into());
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke,
        is_held: false,
        prefer_character_input: false,
    });
    cx.update(|_, cx| assert_eq!(menu.read(cx).state().levels()[0].selected, Some(5)));
    press(cx, "b");
    cx.update(|_, cx| assert_eq!(menu.read(cx).state().levels()[0].selected, Some(2)));
    press(cx, "r");
    assert_eq!(hits.get(), 0);
    press(cx, "enter");
    assert_eq!(hits.get(), 1);
}

#[test]
fn menu_actions_use_the_target_binding_and_run_once_after_restoring_focus() {
    use crate::{Kbd, menu::ContextMenuExt as _};
    use gpui::*;
    actions!(menu_test, [Inspect]);

    struct Host(FocusHandle, FocusHandle, usize);
    impl Render for Host {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .child(
                    div()
                        .id("editor")
                        .key_context("Editor")
                        .track_focus(&self.0)
                        .on_action(cx.listener(|host, _: &Inspect, window, _| {
                            assert!(host.0.is_focused(window));
                            host.2 += 1;
                        }))
                        .context_menu(|m, _, _| {
                            m.item(
                                PopupMenuItem::new("Disabled")
                                    .disabled(true)
                                    .on_click(|_, _, _| panic!("disabled handler ran")),
                            )
                            .item(
                                PopupMenuItem::new("Inspect")
                                    .on_click(|_, _, _| panic!("replaced handler ran"))
                                    .action(Inspect),
                            )
                            .item(PopupMenuSub::new("Tools", |m, _, _| {
                                m.item(PopupMenuItem::new("Details").action(Inspect))
                            }))
                        }),
                )
                .child(div().id("viewer").key_context("Viewer").track_focus(&self.1))
                .children(context_menus(window, cx))
        }
    }
    let mut app = themed_app();
    let (host, cx) = app.add_window_view(|_, cx| Host(cx.focus_handle(), cx.focus_handle(), 0));
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        cx.bind_keys([KeyBinding::new("i", Inspect, Some("Editor"))]);
        let editor = host.read(cx).0.clone();
        editor.focus(w, cx);
        w.draw(cx).clear(cx);
        assert_eq!(Kbd::shortcut_for(&Inspect, &editor, w, cx).as_deref(), Some("I"));
        assert!(Kbd::shortcut_for(&Inspect, &host.read(cx).1, w, cx).is_none());
        cx.bind_keys([KeyBinding::new("g i", Inspect, Some("Editor"))]);
        assert_eq!(Kbd::shortcut_for(&Inspect, &editor, w, cx).as_deref(), Some("G I"));
    });
    for (count, label, keys) in [(1, "Inspect", &[][..]), (2, "Details", &["down", "right"][..])] {
        press(cx, "shift-f10");
        for key in keys {
            press(cx, key);
        }
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            assert_active(w, label);
            let nodes = accessibility_nodes(w);
            let item = |name: &str| {
                nodes
                    .values()
                    .find(|n| n["aria"]["role"] == "MenuItem" && n["aria"]["label"] == name)
                    .unwrap_or_else(|| panic!("missing menu item {name}"))
            };
            assert_eq!(item(label)["aria"]["keyboard_shortcut"], "G I");
            assert!(item("Tools")["aria"]["keyboard_shortcut"].is_null());
        });
        press(cx, "enter");
        cx.update(|_, cx| assert_eq!(host.read(cx).2, count));
    }
    cx.update(|w, cx| {
        cx.clear_key_bindings();
        assert!(Kbd::shortcut_for(&Inspect, &host.read(cx).0, w, cx).is_none());
    });
}

#[test]
fn a_click_after_keyboard_confirmation_cannot_repeat_the_action() {
    use std::cell::RefCell;

    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let actions = Rc::new(RefCell::new(Vec::new()));
        let received = actions.clone();
        let payload = String::from("One");
        let menu = PopupMenu::build(window, cx, |m, _, _| {
            m.item(PopupMenuItem::new("One").on_click(move |_, _, _| received.borrow_mut().push(payload)))
        });
        menu.update(cx, |m, cx| {
            m.apply(m.state().activate(0, 0, true), None, window, cx);
            m.apply(
                m.state().activate(0, 0, false),
                Some(&ClickEvent::default()),
                window,
                cx,
            );
        });
        assert_eq!(actions.borrow().as_slice(), ["One"]);
    });
}
