use super::*;

#[derive(Default)]
struct Workspace {
    rail: bool,
    controlled: Option<bool>,
    disabled: bool,
    reordered: bool,
    guides: Option<bool>,
    requests: Vec<bool>,
    clicks: Vec<&'static str>,
    scroll: ScrollHandle,
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = |name: &'static str| {
            SidebarItem::new(name, name)
                .active(name == "Drafts")
                .on_click(cx.listener(move |this, _, _, _| this.clicks.push(name)))
        };
        let files = page("Files")
            .disabled(self.disabled)
            .when_some(self.controlled, |row, open| row.expanded(open))
            .on_expanded_change(cx.listener(|this, &open, _, _| this.requests.push(open)))
            .child(page("Drafts").badge("3"))
            .children([page("Published")]);
        let mut children = [page("Locked").disabled(true), files, page("Notes")];
        if self.reordered {
            children.rotate_right(1);
        }
        Sidebar::new("workspace")
            .collapsed(self.rail)
            .when_some(self.guides, |sidebar, show| sidebar.indent_guides(show))
            .track_scroll(&self.scroll)
            .h(px(360.))
            .item(page("Home"))
            .group(
                "Team",
                [SidebarItem::new("Project", "Project")
                    .default_expanded(true)
                    .children(children)],
            )
            .child(div().h(px(10.)))
            .item(page("Settings"))
            .footer(page("Help").into_button(self.rail, cx))
    }
}

fn node(w: &Window, label: &str) -> serde_json::Value {
    accessibility_nodes(w)
        .into_values()
        .find(|n| n["aria"]["label"] == label)
        .map(|n| n["aria"].clone())
        .unwrap_or_default()
}

#[test]
fn arrows_visit_visible_enabled_relatives_and_tab_leaves_the_whole_tree() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Workspace::default());
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert!(accessibility_nodes(w).values().any(|n| n["aria"]["role"] == "Tree"));
        assert_eq!(node(w, "Team")["role"], "Heading");
        let files = node(w, "Files");
        assert_eq!(files["role"], "TreeItem");
        assert_eq!(files["level"], 2);
        assert_eq!(files["position_in_set"], 2);
        assert_eq!(files["size_of_set"], 3);
        assert_eq!(files["selected"], false);
        assert_eq!(files["expanded"], false);
        assert!(files["on_action"].as_array().unwrap().iter().any(|a| a == "Expand"));
        assert!(node(w, "Drafts").is_null());
        w.focus_next(cx);
    });
    // The closest visible ancestor of the current page is the entry point.
    press(cx, "enter");
    press(cx, "ctrl-right");
    press(cx, "left");
    press(cx, "right");
    press(cx, "right");
    cx.update(|w, cx| {
        assert_eq!(view.read(cx).clicks, ["Files"]);
        assert_eq!(view.read(cx).requests, [true]);
        let files = node(w, "Files");
        assert_eq!(files["expanded"], true);
        assert!(files["on_action"].as_array().unwrap().iter().any(|a| a == "Collapse"));
        let drafts = node(w, "Drafts");
        assert_eq!(drafts["level"], 3);
        assert_eq!(drafts["selected"], true);
        assert_eq!(drafts["description"], "3");
        assert!(drafts["expanded"].is_null());
    });
    for key in [
        "right", "enter", "down", "space", "left", "left", "down", "enter", "end", "enter",
    ] {
        press(cx, key);
    }
    cx.update(|w, cx| {
        let state = view.read(cx);
        assert_eq!(state.clicks, ["Files", "Drafts", "Published", "Notes", "Settings"]);
        assert_eq!(state.requests, [true, false]);
        assert!(node(w, "Published").is_null());
        w.focus_next(cx);
    });
    press(cx, "space");
    cx.update(|_, cx| assert_eq!(view.read(cx).clicks.last(), Some(&"Help")));
}

#[test]
fn chevron_and_destination_clicks_are_independent_and_disabled_together() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Workspace::default());
    cx.simulate_accessibility_activation();
    let (row, caret) = cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let bounds = view.read(cx).scroll.bounds_for_item(4).unwrap();
        (bounds.center(), point(bounds.right() - px(18.), bounds.center().y))
    });
    // A press on the chevron must not arm the destination, even if released on its label.
    cx.simulate_mouse_down(caret, gpui::MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(row, Some(gpui::MouseButton::Left), Modifiers::default());
    cx.simulate_mouse_up(row, gpui::MouseButton::Left, Modifiers::default());
    cx.update(|_, cx| {
        assert!(view.read(cx).clicks.is_empty());
        assert!(view.read(cx).requests.is_empty());
    });
    // Disabling the row cancels an unfinished press, even if it is enabled again before release.
    cx.simulate_mouse_down(caret, gpui::MouseButton::Left, Modifiers::default());
    for disabled in [true, false] {
        cx.update(|w, cx| {
            view.update(cx, |this, cx| {
                this.disabled = disabled;
                cx.notify();
            });
            w.draw(cx).clear(cx);
        });
    }
    cx.simulate_mouse_up(caret, gpui::MouseButton::Left, Modifiers::default());
    cx.simulate_click(row, Modifiers::default());
    cx.simulate_click(caret, Modifiers::default());
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert_eq!(view.read(cx).clicks, ["Files"]);
        assert_eq!(view.read(cx).requests, [true]);
        assert_eq!(node(w, "Files")["expanded"], true);
        view.update(cx, |this, cx| {
            this.disabled = true;
            cx.notify();
        });
        w.draw(cx).clear(cx);
        let disabled = node(w, "Files");
        assert!(
            disabled["on_action"]
                .as_array()
                .into_iter()
                .flatten()
                .all(|a| a == "Focus")
        );
    });
    cx.simulate_click(caret, Modifiers::default());
    cx.simulate_click(row, Modifiers::default());
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert_eq!(view.read(cx).clicks, ["Files"]);
        assert_eq!(view.read(cx).requests, [true]);
        assert_eq!(node(w, "Drafts")["selected"], true);
    });
}

#[test]
fn folding_ancestors_and_switching_to_the_rail_preserve_nested_expansion_by_id() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Workspace::default());
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        w.draw(cx).clear(cx);
        w.focus_next(cx);
    });
    press(cx, "right");
    press(cx, "right");
    let draft = cx.update(|w, cx| {
        let draft = w.focused(cx).unwrap();
        view.update(cx, |this, cx| {
            this.reordered = true;
            cx.notify();
        });
        w.draw(cx).clear(cx);
        assert!(draft.is_focused(w));
        assert_eq!(node(w, "Files")["expanded"], true);
        assert_eq!(node(w, "Files")["position_in_set"], 3);
        draft
    });
    press(cx, "enter");
    for rail in [true, false] {
        cx.update(|w, cx| {
            view.update(cx, |this, cx| {
                this.rail = rail;
                cx.notify();
            });
            w.draw(cx).clear(cx);
            assert!(!draft.is_focused(w));
            assert_eq!(node(w, "Drafts").is_null(), rail);
            assert_eq!(view.read(cx).scroll.bounds_for_item(5).is_none(), rail);
            assert_eq!(view.read(cx).clicks, ["Drafts"]);
        });
    }
    // Focus moved to Project, which has no separate page action.
    press(cx, "space");
    cx.update(|w, _| {
        assert_eq!(node(w, "Project")["expanded"], false);
        assert!(node(w, "Files").is_null());
    });
    press(cx, "enter");
    cx.update(|w, cx| {
        assert_eq!(node(w, "Files")["expanded"], true);
        assert_eq!(node(w, "Drafts")["selected"], true);
        assert_eq!(view.read(cx).requests, [true]);
    });
}

#[test]
fn indent_guides_are_opt_in_and_follow_the_leading_edge() {
    use crate::LayoutDirection::{Ltr, Rtl};

    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Workspace {
        controlled: Some(true),
        ..Default::default()
    });
    for direction in [Ltr, Rtl] {
        for (show, count) in [(None, 0), (Some(true), 2), (Some(false), 0)] {
            cx.update(|w, cx| {
                direction.set_global(cx);
                view.update(cx, |this, cx| {
                    this.guides = show;
                    cx.notify();
                });
                w.draw(cx).clear(cx);
                let draft = view.read(cx).scroll.bounds_for_item(5).unwrap();
                let guides = w
                    .painted_quads()
                    .iter()
                    .filter(|quad| {
                        let rect = quad.bounds.map(|p| px(p.as_f32() / w.scale_factor()));
                        if quad.background.as_solid() == Some(cx.theme().sidebar_border)
                            && rect.size.width == px(1.)
                            && draft.contains(&rect.center())
                        {
                            assert_eq!(rect.center().x > draft.center().x, direction.is_rtl());
                            return true;
                        }
                        false
                    })
                    .count();
                assert_eq!(guides, count);
            });
        }
    }
}

#[test]
fn horizontal_arrows_follow_right_to_left_layout() {
    let mut app = themed_app();
    app.update(|cx| crate::LayoutDirection::Rtl.set_global(cx));
    let (view, cx) = app.add_window_view(|_, _| Workspace::default());
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.focus_next(cx);
    });
    for key in ["left", "left", "enter", "right", "right", "enter"] {
        press(cx, key);
    }
    cx.update(|_, cx| {
        assert_eq!(view.read(cx).clicks, ["Drafts", "Files"]);
        assert_eq!(view.read(cx).requests, [true, false]);
    });
}

#[test]
fn controlled_expansion_can_be_rejected_and_hiding_a_row_returns_focus_without_activation() {
    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Workspace {
        controlled: Some(true),
        ..Default::default()
    });
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.focus_next(cx);
        w.draw(cx).clear(cx);
    });
    let key = key_down(cx, "space");
    cx.update(|w, cx| {
        view.update(cx, |this, cx| {
            this.controlled = Some(false);
            cx.notify();
        });
        w.draw(cx).clear(cx);
        assert!(node(w, "Drafts").is_null());
    });
    cx.simulate_event(gpui::KeyUpEvent { keystroke: key });
    press(cx, "right");
    press(cx, "right");
    press(cx, "enter");
    cx.update(|w, cx| {
        assert_eq!(view.read(cx).clicks, ["Files"]);
        assert_eq!(view.read(cx).requests, [true, true]);
        assert_eq!(node(w, "Files")["expanded"], false);
        view.update(cx, |this, cx| {
            this.controlled = Some(true);
            cx.notify();
        });
        w.draw(cx).clear(cx);
        assert_eq!(node(w, "Drafts")["level"], 3);
        assert_eq!(view.read(cx).requests, [true, true]);
    });
}
