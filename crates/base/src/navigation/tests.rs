use super::{Entry, NavigationItem, tab_list, virtual_navigation};
use crate::{
    combo_box,
    test_support::{accessibility_nodes, press, supports_action},
};
use gpui::{
    Context, FocusHandle, InteractiveElement, IntoElement, ListOffset, ListState, Modifiers, ParentElement, Pixels,
    Render, StatefulInteractiveElement, Styled, TestAppContext, Window, div, point, px,
};
use std::rc::Rc;

#[test]
fn tab_stop_prefers_enabled_focus_then_the_active_page_then_the_first_enabled_row() {
    let mut entry = Entry::default();
    let mut item = NavigationItem::new("page");
    item.active = true;
    item.disabled = true;
    entry.visit(0, &item, true);
    assert_eq!(entry.tab_stop(), None);
    item.active = false;
    item.disabled = false;
    entry.visit(2, &item, false);
    entry.visit(3, &item, false);
    assert_eq!(entry.tab_stop(), Some(2));
    item.active = true;
    entry.visit(4, &item, false);
    entry.visit(5, &item, false);
    assert_eq!(entry.tab_stop(), Some(4));
    item.active = false;
    entry.visit(6, &item, true);
    assert_eq!(entry.tab_stop(), Some(6));
}

struct Pages {
    items: Rc<[NavigationItem]>,
    height: Pixels,
    width: Pixels,
    scroll: Option<ListState>,
}

impl Render for Pages {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let height = self.height;
        let (list, scroll) = virtual_navigation(
            "pages".into(),
            self.items.clone(),
            None,
            height,
            w,
            cx,
            move |item, _, _| item.clone().control().h(height),
        );
        self.scroll = Some(scroll);
        list.w(self.width).h(px(120.))
    }
}

#[test]
fn virtual_navigation_sizes_the_scrollbar_on_first_show_and_after_replacing_rows() {
    let mut app = TestAppContext::single();
    let (view, cx) = app.add_window_view(|_, _| Pages {
        items: Rc::from([]),
        height: px(20.),
        width: Pixels::ZERO,
        scroll: None,
    });
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let scroll = view.read(cx).scroll.clone().unwrap();
        // A mounted list can still have zero width while its sidebar is hidden.
        for (width, count) in [(0., 100usize), (200., 120), (200., 50), (160., 80)] {
            view.update(cx, |pages, cx| {
                pages.items = (0..count).map(NavigationItem::new).collect();
                pages.width = px(width);
                cx.notify();
            });
            w.draw(cx).clear(cx);
            assert_eq!(scroll.max_offset_for_scrollbar().y, px(count as f32 * 20. - 120.));
            scroll.scroll_to_reveal_item(count - 1);
            w.refresh();
            w.draw(cx).clear(cx);
            let last = scroll.bounds_for_item(count - 1).unwrap();
            assert_eq!(last.bottom(), scroll.viewport_bounds().bottom());
        }
    });
}

#[test]
fn changing_row_height_preserves_the_anchor_and_offscreen_focus() {
    let mut app = TestAppContext::single();
    let (view, cx) = app.add_window_view(|_, _| Pages {
        items: (0..100usize).map(NavigationItem::new).collect(),
        height: px(20.),
        width: px(200.),
        scroll: None,
    });
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let scroll = view.read(cx).scroll.clone().unwrap();
        assert_eq!(scroll.max_offset_for_scrollbar().y, px(1880.));
        w.focus_next(cx);
        w.draw(cx).clear(cx);
        let focus = w.focused(cx).unwrap();
        scroll.scroll_to(ListOffset {
            item_ix: 20,
            offset_in_item: px(4.),
        });
        w.refresh();
        w.draw(cx).clear(cx);
        for height in [40., 16., 20.] {
            view.update(cx, |pages, cx| {
                pages.height = px(height);
                cx.notify();
            });
            w.draw(cx).clear(cx);
            assert_eq!(scroll.max_offset_for_scrollbar().y, px(100. * height - 120.));
            assert_eq!(scroll.logical_scroll_top().item_ix, 20);
            assert_eq!(scroll.logical_scroll_top().offset_in_item, px(4.));
            assert!(focus.is_focused(w));
        }
    });
}

#[test]
fn tab_navigation_respects_keys_handled_by_a_child() {
    struct Tabs;

    impl Render for Tabs {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let (list, tabs) = tab_list("tabs".into(), Some(0), &[false; 2], |d| *d, window, cx);
            list.flex().children(tabs.map(|tab| {
                tab.size(px(40.)).on_key_down(|event, window, _| {
                    if event.keystroke.key == "right" {
                        window.prevent_default();
                    }
                })
            }))
        }
    }

    let mut app = TestAppContext::single();
    let (_, cx) = app.add_window_view(|_, _| Tabs);
    let first = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.focus_next(cx);
        w.focused(cx).unwrap()
    });
    for key in ["down", "shift-left", "right"] {
        press(cx, key);
        cx.update(|w, _| assert!(first.is_focused(w), "{key} moved focus"));
    }
    // An unhandled arrow still wraps to the other tab.
    press(cx, "left");
    cx.update(|w, cx| assert!(w.focused(cx).is_some() && !first.is_focused(w)));
    press(cx, "home");
    cx.update(|w, _| assert!(first.is_focused(w)));
}

#[test]
fn changing_tab_availability_and_count_preserves_focus_and_updates_key_navigation() {
    struct Tabs {
        disabled: Vec<bool>,
        picks: Vec<usize>,
    }

    impl Render for Tabs {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let (list, tabs) = tab_list("tabs".into(), Some(0), &self.disabled, |d| *d, window, cx);
            list.flex().children(tabs.enumerate().map(|(index, tab)| {
                tab.size(px(40.))
                    .on_click(cx.listener(move |this, _, _, _| this.picks.push(index)))
            }))
        }
    }

    let mut app = TestAppContext::single();
    let (view, cx) = app.add_window_view(|_, _| Tabs {
        disabled: vec![false; 3],
        picks: Vec::new(),
    });
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.focus_next(cx);
    });
    let mut expected = Vec::new();
    for (disabled, key, target) in [
        (vec![false, true, false], "right", 2),
        (vec![false; 3], "left", 1),
        (vec![false; 2], "right", 0),
        (vec![false, false, true, false], "end", 3),
    ] {
        cx.update(|w, cx| {
            let focus = w.focused(cx).unwrap();
            view.update(cx, |tabs, cx| {
                tabs.disabled = disabled;
                cx.notify();
            });
            w.draw(cx).clear(cx);
            assert!(focus.is_focused(w));
        });
        press(cx, key);
        cx.update(|_, cx| assert_eq!(view.read(cx).picks, expected));
        press(cx, "enter");
        expected.push(target);
        cx.update(|_, cx| assert_eq!(view.read(cx).picks, expected));
    }
}

struct Filters {
    field: FocusHandle,
    open: bool,
    disabled: bool,
}

impl Render for Filters {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (list, tabs) = tab_list("tabs".into(), Some(0), &[false, true, false], |d| *d, window, cx);
        let tabs = tabs
            .zip(["First", "Blocked", "Last"])
            .map(|(tab, name)| tab.size(px(40.)).accessibility_label(name).on_click(|_, _, _| {}));
        let field = combo_box("field", &self.field, self.open, self.disabled, |_, _, _| {});
        div()
            .child(list.flex().children(tabs))
            .child(field.aria_label("Filter").size(px(40.)))
    }
}

#[test]
fn a_tab_list_takes_one_stop_and_disabled_tabs_cannot_steal_focus() {
    let mut app = TestAppContext::single();
    let (view, cx) = app.add_window_view(|_, cx| Filters {
        field: cx.focus_handle(),
        open: false,
        disabled: false,
    });
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.focus_next(cx);
        assert!(!view.read(cx).field.is_focused(w));
        w.focus_next(cx);
        assert!(view.read(cx).field.is_focused(w));
    });
    cx.simulate_click(point(px(60.), px(20.)), Modifiers::default());
    cx.update(|w, cx| assert!(view.read(cx).field.is_focused(w)));
}

#[test]
fn accessibility_actions_follow_tab_and_combo_box_state() {
    for (open, disabled) in [(false, false), (true, false), (true, true)] {
        let mut app = TestAppContext::single();
        let (_, cx) = app.add_window_view(|_, cx| Filters {
            field: cx.focus_handle(),
            open,
            disabled,
        });
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            let find = |name: &str| nodes.values().map(|n| &n["aria"]).find(|n| n["label"] == name).unwrap();
            assert!(nodes.values().any(|n| n["aria"]["role"] == "TabList"));
            assert_eq!(find("First")["role"], "Tab");
            assert_eq!(find("First")["selected"], true);
            assert_eq!(find("Last")["selected"], false);
            assert!(supports_action(find("Last"), "Click"));
            assert!(!supports_action(find("Blocked"), "Click"));
            assert_eq!(find("Filter")["role"], "ComboBox");
            assert_eq!(find("Filter")["expanded"], open && !disabled);
            assert_eq!(supports_action(find("Filter"), "Click"), !disabled);
            assert_eq!(supports_action(find("Filter"), "Expand"), !open && !disabled);
            assert_eq!(supports_action(find("Filter"), "Collapse"), open && !disabled);
        });
    }
}

#[test]
fn virtual_navigation_keeps_a_focused_child_operable_after_scrolling() {
    struct Actions {
        items: Rc<[NavigationItem]>,
        child: FocusHandle,
        scroll: Option<ListState>,
        clicks: Rc<std::cell::Cell<usize>>,
    }
    impl Render for Actions {
        fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let child = self.child.clone();
            let clicks = self.clicks.clone();
            let (root, list) = virtual_navigation(
                "actions".into(),
                self.items.clone(),
                None,
                px(20.),
                w,
                cx,
                move |item, _, _| {
                    let row = item.clone().container().h(px(20.));
                    if item.id != gpui::ElementId::from(2usize) {
                        return row;
                    }
                    let clicks = clicks.clone();
                    row.child(
                        crate::Pressable::new("action")
                            .track_focus(&child)
                            .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                    )
                },
            );
            self.scroll = Some(list);
            root.w(px(200.)).h(px(120.))
        }
    }
    for autofocus in [false, true] {
        let mut app = TestAppContext::single();
        let (view, cx) = app.add_window_view(|w, cx| {
            let child = cx.focus_handle();
            if autofocus {
                child.focus(w, cx);
            }
            Actions {
                items: (0..100usize).map(NavigationItem::new).collect(),
                child,
                scroll: None,
                clicks: Rc::default(),
            }
        });
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            if !autofocus {
                // Focus and scroll before GPUI has drawn the focused child.
                view.read(cx).child.clone().focus(w, cx);
            }
            let scroll = view.read(cx).scroll.clone().unwrap();
            scroll.scroll_to(ListOffset {
                item_ix: 50,
                offset_in_item: px(4.),
            });
            w.refresh();
            w.draw(cx).clear(cx);
        });
        press(cx, "enter");
        cx.update(|w, cx| {
            let state = view.read(cx);
            assert!(state.child.is_focused(w));
            assert_eq!(state.clicks.get(), 1);
            let rows = state.scroll.as_ref().unwrap();
            assert_eq!(rows.logical_scroll_top().item_ix, 50);
            assert_eq!(rows.logical_scroll_top().offset_in_item, px(4.));
            assert_eq!(rows.max_offset_for_scrollbar().y, px(1880.));
        });
    }
}

#[test]
fn virtual_navigation_keeps_the_full_scroll_range_through_keyboard_jumps() {
    let mut app = TestAppContext::single();
    let (view, cx) = app.add_window_view(|_, _| Pages {
        items: (0..1000usize).map(NavigationItem::new).collect(),
        height: px(20.),
        width: px(200.),
        scroll: None,
    });
    let scroll = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.focus_next(cx);
        w.draw(cx).clear(cx);
        view.read(cx).scroll.clone().unwrap()
    });
    for (key, index) in [("end", 999), ("up", 998), ("home", 0), ("down", 1), ("end", 999)] {
        press(cx, key);
        assert_eq!(scroll.max_offset_for_scrollbar().y, px(19880.));
        let row = scroll.bounds_for_item(index).unwrap();
        assert!(row.top() >= scroll.viewport_bounds().top());
        assert!(row.bottom() <= scroll.viewport_bounds().bottom());
    }
}
