use super::*;

struct LongNavigation {
    pages: Rc<[SidebarItem]>,
    scroll: crate::VirtualSidebarScrollHandle,
    active: Option<usize>,
    opened: Vec<usize>,
    collapsed: bool,
}

impl LongNavigation {
    fn new(cx: &mut Context<Self>) -> Self {
        let pages = (0..500usize)
            .map(|i| {
                SidebarItem::new(i, format!("Page {i}"))
                    .icon(IconName::Folder)
                    .active(i == 400)
                    .disabled(matches!(i, 0 | 401 | 499))
                    .on_click(cx.listener(move |s, _, _, _| s.opened.push(i)))
            })
            .collect();
        Self {
            pages,
            scroll: Default::default(),
            active: None,
            opened: Vec::new(),
            collapsed: false,
        }
    }
}

impl Render for LongNavigation {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Sidebar::virtualized("projects", self.pages.clone())
            .track_scroll(&self.scroll)
            .when_some(self.active, |s, index| s.active_index(index))
            .accessibility_label("Projects")
            .collapsed(self.collapsed)
            .h(px(222.))
            .footer(
                Sidebar::toggle_button("toggle", self.collapsed).on_click(cx.listener(|s, _, _, cx| {
                    s.collapsed = !s.collapsed;
                    cx.notify();
                })),
            )
    }
}

#[test]
fn virtual_sidebar_reveals_host_requests_once_without_moving_focus() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, cx| {
        let view = LongNavigation::new(cx);
        view.scroll.scroll_to_item(400);
        view
    });
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        let scroll = view.read(cx).scroll.clone();
        w.draw(cx).clear(cx);
        let initial = mounted_pages(w);
        assert!(initial.contains(&399) && initial.contains(&400));
        let state = scroll.list_state().unwrap();
        state.scroll_to(Default::default());
        w.refresh();
        w.draw(cx).clear(cx);
        assert!(mounted_pages(w).contains(&0));
        scroll.scroll_to_item(499);
        w.refresh();
        w.draw(cx).clear(cx);
        assert!(mounted_pages(w).contains(&499));
        assert!(w.focused(cx).is_none());
        scroll.scroll_to_item(500);
        w.refresh();
        w.draw(cx).clear(cx);
        assert!(mounted_pages(w).contains(&499));
    });
}

fn mounted_pages(window: &Window) -> Vec<usize> {
    let mut pages: Vec<_> = accessibility_nodes(window)
        .values()
        .filter_map(|n| n["aria"]["label"].as_str()?.strip_prefix("Page ")?.parse().ok())
        .collect();
    pages.sort_unstable();
    pages
}

#[test]
fn virtual_navigation_enters_at_the_active_page_and_reveals_offscreen_targets() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, cx| LongNavigation::new(cx));
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let pages = mounted_pages(w);
        assert!(pages.contains(&0) && pages.len() < 10, "{pages:?}");
        w.focus_next(cx);
        w.draw(cx).clear(cx);
        let pages = mounted_pages(w);
        assert!(pages.contains(&399) && pages.contains(&400), "{pages:?}");
        let nodes = accessibility_nodes(w);
        let current = nodes
            .values()
            .map(|node| &node["aria"])
            .find(|a| a["selected"] == true)
            .unwrap();
        assert_eq!(current["position_in_set"], 401);
        assert_eq!(current["size_of_set"], 500);
    });
    press(cx, "enter");
    press(cx, "down");
    press(cx, "ctrl-down");
    press(cx, "space");
    press(cx, "end");
    cx.update(|w, cx| {
        let pages = mounted_pages(w);
        assert!(pages.contains(&497) && pages.contains(&498), "{pages:?}");
        assert_eq!(view.read(cx).opened, [400, 402]);
    });
    press(cx, "enter");
    press(cx, "down");
    press(cx, "space");
    press(cx, "up");
    press(cx, "enter");
    press(cx, "home");
    press(cx, "enter");
    cx.update(|w, cx| {
        assert_eq!(view.read(cx).opened, [400, 402, 498, 1, 498, 1]);
        w.focus_next(cx);
    });
    press(cx, "space");
    cx.update(|_, cx| assert!(view.read(cx).collapsed));
}

#[test]
fn virtual_navigation_preserves_identity_across_reorder_collapse_and_disable() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, cx| LongNavigation::new(cx));
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        w.draw(cx).clear(cx);
        w.focus_next(cx);
        w.draw(cx).clear(cx);
    });
    press(cx, "end");
    cx.update(|w, cx| {
        let focus = w.focused(cx).unwrap();
        view.update(cx, |s, cx| {
            s.collapsed = true;
            Rc::make_mut(&mut s.pages).reverse();
            cx.notify();
        });
        w.draw(cx).clear(cx);
        assert!(focus.is_focused(w));
        let pages = mounted_pages(w);
        assert!(pages.contains(&497) && pages.contains(&498), "{pages:?}");
    });
    press(cx, "enter");
    cx.update(|w, cx| {
        view.update(cx, |s, cx| {
            let rows = Rc::make_mut(&mut s.pages);
            rows[1] = rows[1].clone().disabled(true);
            cx.notify();
        });
        w.draw(cx).clear(cx);
    });
    press(cx, "enter");
    press(cx, "down");
    press(cx, "space");
    cx.update(|_, cx| assert_eq!(view.read(cx).opened, [498, 497]));
}

#[test]
fn virtual_navigation_keeps_a_scrolled_out_button_operable_without_snapping_back() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, cx| LongNavigation::new(cx));
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.focus_next(cx);
        w.draw(cx).clear(cx);
    });
    press(cx, "home");
    let keystroke = key_down(cx, "space");
    cx.simulate_event(ScrollEvent {
        position: point(px(40.), px(52.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-400.))),
        ..Default::default()
    });
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let pages = mounted_pages(w);
        assert!(!pages.contains(&0) && pages.iter().any(|&i| i > 10), "{pages:?}");
    });
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
    press(cx, "enter");
    cx.update(|w, cx| {
        assert_eq!(view.read(cx).opened, [1, 1]);
        assert!(!mounted_pages(w).contains(&0));
    });
    press(cx, "home");
    cx.update(|w, _| assert!(mounted_pages(w).contains(&2)));
}

#[test]
fn virtual_navigation_keeps_a_pending_activation_when_the_theme_changes_row_height() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, cx| LongNavigation::new(cx));
    let focus = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.focus_next(cx);
        w.draw(cx).clear(cx);
        w.focused(cx).unwrap()
    });
    let keystroke = key_down(cx, "space");
    for height in [48., 28.] {
        cx.update(|w, cx| {
            let mut config = treen_theme::ThemeConfig::default();
            config.tokens.control.md.height = px(height);
            config.resolve().unwrap().install(cx);
            w.draw(cx).clear(cx);
            assert!(focus.is_focused(w));
            assert!(view.read(cx).opened.is_empty());
        });
    }
    cx.simulate_event(gpui::KeyUpEvent { keystroke });
    cx.update(|_, cx| assert_eq!(view.read(cx).opened, [400]));
}

#[test]
fn virtual_navigation_skips_an_empty_or_disabled_list_and_respects_controlled_selection() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, cx| LongNavigation::new(cx));
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        view.update(cx, |s, cx| {
            s.active = Some(490);
            cx.notify();
        });
        w.draw(cx).clear(cx);
        w.focus_next(cx);
        w.draw(cx).clear(cx);
        let nodes = accessibility_nodes(w);
        let selected = nodes
            .values()
            .map(|n| &n["aria"])
            .filter(|a| a["selected"] == true)
            .map(|a| a["label"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(selected, ["Page 490"]);
    });
    press(cx, "space");
    cx.update(|_, cx| assert_eq!(view.read(cx).opened, [490]));
    for count in [1, 0] {
        cx.update(|w, cx| {
            view.update(cx, |s, cx| {
                s.pages = s.pages[..count].to_vec().into();
                cx.notify();
            });
            w.draw(cx).clear(cx);
            assert_eq!(mounted_pages(w).len(), count);
            w.blur(cx);
            w.focus_next(cx);
            w.draw(cx).clear(cx);
        });
        press(cx, "enter");
        cx.update(|_, cx| {
            assert_eq!(view.read(cx).opened, [490]);
            assert_eq!(view.read(cx).collapsed, count == 1);
        });
    }
}
