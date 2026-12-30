use super::*;
use crate::tests::dispatch_swipe;

#[test]
fn submenus_use_the_larger_gpui_shadow_below_the_same_outer_ring() {
    use crate::ActiveTheme as _;

    let mut app = themed_app();
    app.add_empty_window().update(|window, cx| {
        let menu = PopupMenu::build(window, cx, |menu, _, _| {
            menu.item(submenu("Share", |child, _, _| child.item(item("Link"))))
        });
        menu.update(cx, |menu, cx| {
            let open = menu.state().activate(0, 0, false);
            menu.apply(open, None, window, cx);
            for (depth, blur) in [(0, [3., 2.]), (1, [7.5, 3.])] {
                let mut panel = menu.panel(depth, div().id(("menu", depth)), window, cx);
                let layers = panel.style().box_shadow.as_deref().unwrap();
                let [far, near, ring] = layers else {
                    panic!("expected two shadows and a ring")
                };
                assert_eq!([far.blur_radius, near.blur_radius], blur.map(px));
                assert_eq!(ring.spread_radius, px(1.));
                assert_eq!(ring.color, cx.theme().foreground.opacity(0.1));
                if depth == 0 {
                    assert_eq!(layers, crate::surface_shadow(cx));
                }
            }
        });
    });
}

#[test]
fn root_and_submenu_keep_their_own_scroll_handles_and_share_focus() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let menu = PopupMenu::build(window, cx, |root, _, _| {
            let focus = root.state().focus().clone();
            root.state().levels()[0].scroll.set_offset(point(px(0.), px(-8.)));
            root.item(submenu("Share", move |child, _, _| {
                assert_eq!(child.state().focus(), &focus);
                child.state().levels()[0].scroll.set_offset(point(px(0.), px(-16.)));
                child.item(item("Link")).separator()
            }))
            .separator()
        });
        menu.update(cx, |menu, cx| {
            let open = menu.state().activate(0, 0, false);
            menu.apply(open, None, window, cx);
            assert_eq!(menu.minimum_width(0, window), px(128.));
            assert_eq!(menu.minimum_width(1, window), px(96.));
            menu.presentation = crate::menu::Presentation::Context;
            assert_eq!(menu.minimum_width(0, window), px(144.));
            assert_eq!(menu.minimum_width(1, window), px(144.));
            let levels = menu.state().levels();
            assert_eq!(levels.len(), 2);
            assert_eq!(levels[0].scroll.offset().y, px(-8.));
            assert_eq!(levels[1].scroll.offset().y, px(-16.));
            assert_eq!(levels[0].panel.entries.len(), 1);
            assert_eq!(levels[1].panel.entries.len(), 1);
        });
    });
}

#[test]
fn menu_dimensions_use_the_last_configured_values() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let menu = PopupMenu::build(window, cx, |m, _, _| {
            m.min_width(px(140.))
                .min_width(px(180.))
                .max_height(px(300.))
                .max_height(px(240.))
        });
        assert_eq!(menu.read(cx).state().levels()[0].panel.min_w, Some(px(180.)));
        assert_eq!(menu.read(cx).state().levels()[0].panel.max_h, Some(px(240.)));
    });
}

#[test]
fn horizontal_swipes_do_not_scroll_a_height_limited_menu() {
    use gpui::{HeadlessAppContext, NoopTextSystem, px, size};
    use std::sync::Arc;

    let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
    let handle = app
        .open_window(size(px(240.), px(320.)), |w, cx| {
            crate::surface::ensure_app(cx);
            PopupMenu::build(w, cx, |mut menu, _, _| {
                for i in 0..16 {
                    menu = menu.item(PopupMenuItem::new(i.to_string()));
                }
                menu.max_height(px(120.))
            })
        })
        .unwrap();
    handle
        .update(&mut app, |menu, w, cx| {
            let scroll = menu.state().levels()[0].scroll.clone();
            assert!(scroll.max_offset().y > px(48.));
            let at = scroll.bounds().center();
            dispatch_swipe(at, -48., 0., w, cx);
            assert_eq!(scroll.offset().y, px(0.));
            dispatch_swipe(at, 0., -48., w, cx);
            assert_eq!(scroll.offset().y, px(-48.));
        })
        .unwrap();
}

#[test]
fn menu_icons_follow_the_theme_and_respect_explicit_sizes() {
    use crate::{Icon, IconName, Sizable as _};

    struct Menu(Entity<PopupMenu>);

    impl Render for Menu {
        fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            window.set_rem_size(px(20.));
            self.0.clone()
        }
    }

    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|window, cx| {
        Menu(PopupMenu::build(window, cx, |menu, _, _| {
            let item = |name: &'static str| PopupMenuItem::element(move |_, _| div().debug_selector(|| name.into()));
            menu.item(item("default").icon(IconName::Check))
                .item(item("custom").icon(Icon::new(IconName::Check).with_size(px(12.))))
        }))
    });
    for (json, difference) in [("{}", 8.), (r#"{"tokens":{"icon":{"i16":20}}}"#, 13.)] {
        cx.update(|window, cx| {
            treen_theme::apply(json, cx).unwrap();
            window.draw(cx).clear(cx);
        });
        let mut start = |name| cx.debug_bounds(name).unwrap().left();
        assert_eq!(start("default") - start("custom"), px(difference));
    }
}

#[test]
fn keyboard_selection_is_visible_with_an_explicit_or_automatic_height_limit() {
    for limit in [Some(px(70.)), None] {
        let mut app = themed_app();
        let (menu, cx) = mount(&mut app, |w, cx| {
            PopupMenu::build(w, cx, |m, _, _| {
                m.item(submenu("Folder", move |mut m, _, _| {
                    if let Some(h) = limit {
                        m = m.max_height(h);
                    }
                    for i in 0..8 {
                        m = m.item(PopupMenuItem::new(format!("Disabled {i}")).disabled(true));
                    }
                    m = m.item(item("First"));
                    for i in 0..64 {
                        m = m.item(PopupMenuItem::new(format!("Option {i}")));
                    }
                    m.item(item("Last"))
                }))
            })
        });
        press(cx, "down");
        for (key, expected) in [("right", "First"), ("end", "Last"), ("home", "First")] {
            press(cx, key);
            let row = cx.debug_bounds(expected).unwrap();
            cx.update(|window, cx| {
                let viewport = menu.read(cx).state().levels()[1].scroll.bounds();
                assert!(viewport.top() >= px(0.) && viewport.bottom() <= window.viewport_size().height);
                assert!(
                    row.top() >= viewport.top() && row.bottom() <= viewport.bottom(),
                    "{row:?} in {viewport:?}"
                );
                assert_active(window, expected);
            });
        }
    }
}

#[test]
fn scrolling_the_parent_trigger_out_of_view_closes_its_submenu() {
    let mut app = themed_app();
    let (menu, cx) = mount(&mut app, |w, cx| {
        PopupMenu::build(w, cx, |m, _, _| {
            let mut root = m
                .max_height(px(100.))
                .item(submenu("Parent", |m, _, _| m.item(item("Child"))));
            for i in 0..20 {
                root = root.item(PopupMenuItem::new(format!("Next {i}")));
            }
            root
        })
    });
    press(cx, "down");
    press(cx, "right");
    assert!(cx.debug_bounds("Child").is_some());
    cx.update(|w, cx| {
        let at = menu.read(cx).state().levels()[0].scroll.bounds().center();
        dispatch_swipe(at, 0., -180., w, cx);
        w.refresh();
        w.draw(cx).clear(cx);
    });
    wait(cx, 0);
    cx.update(|w, cx| {
        let menu = menu.read(cx);
        assert!(menu.state().levels()[0].scroll.offset().y < px(-100.));
        assert_eq!((menu.state().levels().len(), menu.state().active_depth()), (1, 0));
        assert_eq!(menu.state().levels()[0].open, None);
        assert!(menu.state().focus().is_focused(w));
    });
    assert!(cx.debug_bounds("Child").is_none());
}

#[test]
fn context_submenus_flip_at_the_window_edge_and_remain_clickable() {
    struct Host;
    impl Render for Host {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().size_full().children(context_menus(window, cx))
        }
    }
    let mut app = themed_app();
    app.update(|cx| cx.set_reduce_motion(true));
    let (_, cx) = app.add_window_view(|_, _| Host);
    let hits = Rc::new(Cell::new(0));
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let room = window.viewport_size();
        let at = point(room.width - px(20.), room.height - px(80.));
        let menu = nested(window, cx, hits.clone());
        open_context_menu(at, menu, window, cx);
        window.draw(cx).clear(cx);
    });
    rest(cx, "Share", 110);
    let share = cx.debug_bounds("Share").unwrap();
    let link = cx.debug_bounds("Link").unwrap();
    assert!(link.right() < share.left());
    cx.simulate_click(link.center(), Modifiers::default());
    assert_eq!(hits.get(), 1);
}

#[test]
fn scrolling_during_a_press_cannot_activate_a_different_command_at_the_same_position() {
    use gpui::MouseButton;

    let mut app = themed_app();
    let hit = Rc::new(Cell::new(None));
    let (menu, cx) = mount(&mut app, |w, cx| {
        PopupMenu::build(w, cx, |mut m, _, _| {
            for i in 0..15 {
                let hit = hit.clone();
                m = m.item(PopupMenuItem::new(format!("Command {i}")).on_click(move |_, _, _| hit.set(Some(i))));
            }
            m.max_height(px(100.))
        })
    });
    let at = cx.update(|_, cx| {
        let scroll = &menu.read(cx).state().levels()[0].scroll;
        scroll.bounds_for_item(0).unwrap().center()
    });
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    cx.update(|w, cx| {
        dispatch_swipe(at, 0., -100., w, cx);
        w.refresh();
        w.draw(cx).clear(cx);
    });
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    assert_eq!(hit.get(), None);
    cx.simulate_click(at, Modifiers::default());
    assert!(hit.get().is_some_and(|ix| ix > 0));
}
