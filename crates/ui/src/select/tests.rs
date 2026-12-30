use super::{Select, SelectItem, SelectState};
use gpui::{AppContext, SharedString, px};

#[test]
fn a_deferred_child_menu_can_be_clicked_in_both_nesting_orders() {
    use super::SelectableItem;
    use crate::Button;
    use crate::menu::{DropdownMenu, PopupMenuItem};
    use crate::tests::{press, themed_app};
    use gpui::{
        AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement, Modifiers, MouseButton,
        ParentElement as _, Render, Styled as _, Window, div,
    };
    use std::{cell::Cell, rc::Rc};

    #[derive(Clone)]
    struct Item(Option<Rc<Cell<usize>>>);
    impl SelectableItem for Item {
        type Value = ();
        fn value(&self) -> &() {
            &()
        }
        fn label(&self) -> SharedString {
            "Option".into()
        }
        fn render_item(&self, _: &App) -> Option<AnyElement> {
            let Some(hits) = self.0.clone() else {
                return Some(
                    div()
                        .size(px(16.))
                        .debug_selector(|| "target".into())
                        .into_any_element(),
                );
            };
            Some(
                Button::new("inside")
                    .label("Command")
                    .debug_selector(|| "inner".into())
                    .dropdown_menu(move |menu, _, _| {
                        let hits = hits.clone();
                        menu.item(
                            PopupMenuItem::element(|_, _| div().size(px(16.)).debug_selector(|| "target".into()))
                                .on_click(move |_, _, _| hits.set(hits.get() + 1)),
                        )
                    })
                    .into_any_element(),
            )
        }
    }
    struct Host {
        select: Entity<SelectState<Item>>,
        select_first: bool,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let select = self.select.clone();
            div().p(px(20.)).child(if self.select_first {
                div()
                    .w(px(220.))
                    .debug_selector(|| "outer".into())
                    .child(Select::new(&select))
                    .into_any_element()
            } else {
                Button::new("outer")
                    .label("Menu")
                    .debug_selector(|| "outer".into())
                    .dropdown_menu(move |menu, _, _| {
                        let select = select.clone();
                        menu.item(PopupMenuItem::element(move |_, _| {
                            div()
                                .w(px(180.))
                                .debug_selector(|| "inner".into())
                                .child(Select::new(&select))
                        }))
                    })
                    .into_any_element()
            })
        }
    }
    for select_first in [true, false] {
        let mut app = themed_app();
        app.update(|cx| cx.set_reduce_motion(true));
        let hits = Rc::new(Cell::new(0));
        let (host, cx) = app.add_window_view(|_, cx| Host {
            select: cx.new(|cx| SelectState::new(vec![Item(select_first.then(|| hits.clone()))], None, cx)),
            select_first,
        });
        let draw = |w: &mut Window, cx: &mut App| {
            w.refresh();
            w.draw(cx).clear(cx);
        };
        cx.update(draw);
        for id in ["outer", "inner", "target"] {
            let at = cx
                .debug_bounds(id)
                .unwrap_or_else(|| panic!("missing {id}, select first: {select_first}"))
                .center();
            cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
            cx.update(draw);
            cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
            cx.update(draw);
        }
        cx.update(|_, cx| {
            let state = host.read(cx).select.read(cx);
            assert_eq!(state.is_open(), select_first);
            assert_eq!(state.selected_index(), (!select_first).then_some(0));
            assert_eq!(hits.get(), usize::from(select_first));
        });
        assert!(cx.debug_bounds("target").is_none());
        assert!(cx.debug_bounds("inner").is_some());
        press(cx, "escape");
        cx.update(draw);
        assert!(cx.debug_bounds("inner").is_none());
    }
}

#[test]
fn disabling_the_trigger_cancels_an_unfinished_click() {
    use crate::tests::themed_app;
    use gpui::{Context, Entity, IntoElement, Modifiers, Render, Window, point};

    struct Host {
        state: Entity<SelectState>,
        disabled: bool,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Select::new(&self.state).disabled(self.disabled)
        }
    }

    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, cx| Host {
        state: cx.new(|cx| SelectState::new(vec![SelectItem::new("a", "Alpha")], None, cx)),
        disabled: false,
    });
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let position = point(px(60.), px(16.));
    crate::tests::click_across_disable(cx, &view, position, |host, disabled, _| host.disabled = disabled);
    cx.update(|_, cx| assert!(!view.read(cx).state.read(cx).is_open()));
    cx.simulate_click(position, Modifiers::default());
    cx.update(|_, cx| assert!(view.read(cx).state.read(cx).is_open()));
}

#[test]
fn plain_menu_typing_reveals_rows_and_only_confirmation_changes_the_value() {
    use crate::tests::{press, themed_app};
    use gpui::{Context, Entity, IntoElement, Render, Window};

    struct Host(Entity<SelectState>);
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Select::new(&self.0)
        }
    }

    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, cx| {
        Host(cx.new(|cx| {
            let mut items = vec![SelectItem::new("a", "Alpha"), SelectItem::new("b", "Back")];
            items.extend((0..40).map(|n| SelectItem::new(n.to_string(), "Item")));
            items.push(SelectItem::new("c", "Browse"));
            SelectState::with_value(items, Some("a"), cx)
        }))
    });
    let state = cx.update(|w, cx| {
        let state = view.read(cx).0.clone();
        w.draw(cx).clear(cx);
        state.update(cx, |s, cx| s.open_menu(w, cx));
        w.draw(cx).clear(cx);
        state
    });
    for (key, row) in [("ctrl-b", 0), ("shift-b", 1), ("r", 42)] {
        press(cx, key);
        cx.update(|_, cx| {
            let menu = state.read(cx);
            assert_eq!(menu.highlighted_index(), Some(row), "{key}");
            assert_eq!(menu.selected_index(), Some(0));
            assert!(menu.is_open());
        });
    }
    cx.update(|_, cx| assert!(state.read(cx).scroll().offset().y < px(0.)));
    press(cx, "escape");
    press(cx, "enter");
    press(cx, "b");
    press(cx, "enter");
    cx.update(|_, cx| {
        let menu = state.read(cx);
        assert_eq!(menu.selected_index(), Some(1));
        assert!(!menu.is_open());
    });
}

#[test]
fn changing_the_search_hint_preserves_the_active_editor_and_query() {
    use crate::tests::{accessibility_nodes, themed_app};
    use gpui::{Context, Entity, Focusable as _, IntoElement, Render, Window};

    struct Host {
        field: Entity<SelectState>,
        hint: &'static str,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Select::new(&self.field).search_placeholder(self.hint)
        }
    }

    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, cx| Host {
        field: cx.new(|cx| SelectState::with_value(vec![SelectItem::new("a", "Alpha")], None, cx).searchable(true)),
        hint: "Search teams",
    });
    cx.simulate_accessibility_activation();
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        w.draw(cx).clear(cx);
        let field = view.read(cx).field.clone();
        field.update(cx, |s, cx| s.open_menu(w, cx));
        w.draw(cx).clear(cx);
        let input = field.read(cx).search_input().unwrap().clone();
        input.update(cx, |s, cx| s.set_value("Al", w, cx));
        view.update(cx, |v, cx| {
            v.hint = "Filter teams";
            cx.notify();
        });
        w.refresh();
        w.draw(cx).clear(cx);
        assert_eq!(field.read(cx).search_input(), Some(&input));
        assert_eq!(input.read(cx).value().as_ref(), "Al");
        assert!(input.focus_handle(cx).is_focused(w));
        assert!(
            accessibility_nodes(w)
                .values()
                .any(|n| n["aria"]["label"] == "Filter teams")
        );
    });
}

#[test]
fn composing_a_query_does_not_filter_navigate_or_dismiss_the_menu() {
    use crate::tests::{press, themed_app};
    use gpui::{Context, Entity, EntityInputHandler as _, IntoElement, Render, Window};

    struct Host(Entity<SelectState>);
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Select::new(&self.0)
        }
    }

    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, cx| {
        Host(cx.new(|cx| {
            let items = vec![SelectItem::new("a", "Alpha"), SelectItem::new("b", "Beta")];
            SelectState::with_value(items, Some("a"), cx).searchable(true)
        }))
    });
    let (state, input) = cx.update(|w, cx| {
        let state = view.read(cx).0.clone();
        w.draw(cx).clear(cx);
        state.update(cx, |s, cx| s.open_menu(w, cx));
        w.draw(cx).clear(cx);
        let input = state.read(cx).search_input().unwrap().clone();
        input.update(cx, |s, cx| s.replace_and_mark_text_in_range(None, "bet", None, w, cx));
        w.draw(cx).clear(cx);
        (state, input)
    });
    press(cx, "down");
    press(cx, "enter");
    cx.update(|_, cx| {
        assert!(input.read(cx).is_composing());
        let menu = state.read(cx);
        assert!(menu.is_open());
        assert_eq!(menu.highlighted_index(), Some(0));
        assert_eq!(menu.filtered_indices(), [0, 1]);
    });
    press(cx, "escape");
    cx.update(|w, cx| {
        assert!(state.read(cx).is_open());
        assert!(!input.read(cx).is_composing());
        input.update(cx, |s, cx| {
            s.replace_and_mark_text_in_range(None, "bet", None, w, cx);
            s.unmark_text(w, cx);
        });
    });
    cx.update(|_, cx| assert_eq!(state.read(cx).filtered_indices(), [1]));
    press(cx, "enter");
    cx.update(|_, cx| {
        let menu = state.read(cx);
        assert!(!menu.is_open());
        assert_eq!(menu.selected_index(), Some(1));
    });
}

#[test]
fn menu_size_does_not_enable_search_and_confirmation_returns_the_value() {
    use crate::tests::{press, themed_app};
    use gpui::{Context, Entity, IntoElement, Render, Window};

    struct Host {
        state: Entity<SelectState>,
        confirmed: Vec<SharedString>,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let menu = Select::new(&self.state).large_menu();
            assert_eq!(menu.menu_max_height, px(420.));
            menu
        }
    }
    let mut app = themed_app();
    let (page, cx) = app.add_window_view(|window, cx| {
        let options = vec![SelectItem::new("a", "Same"), SelectItem::new("b", "Same")];
        let state =
            SelectState::with_value(options, Some("b"), cx).on_confirm(window, cx, |page: &mut Host, value, _, _| {
                page.confirmed.push(value.clone())
            });
        Host {
            state,
            confirmed: Vec::new(),
        }
    });
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let state = page.read(cx).state.clone();
        assert!(state.read(cx).search_input().is_none());
        assert_eq!(state.read(cx).selected_index(), Some(1));
        state.update(cx, |s, cx| s.open_menu(window, cx));
        window.draw(cx).clear(cx);
    });
    press(cx, "up");
    press(cx, "enter");
    cx.update(|_, cx| {
        assert_eq!(page.read(cx).confirmed.as_slice(), ["a"]);
        assert!(!page.read(cx).state.read(cx).is_open());
    });
}

#[test]
fn same_rows_do_not_reset_a_manually_scrolled_menu_to_the_highlight() {
    use crate::tests::themed_app;
    use gpui::{Context, Entity, IntoElement, Render, Window, point};
    struct Host(Entity<SelectState>);
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Select::new(&self.0).menu_max_height(px(100.))
        }
    }
    let mut app = themed_app();
    let rows = || (0..100).map(|id| SelectItem::new(id.to_string(), "Row")).collect();
    let (view, cx) = app.add_window_view(|_, cx| Host(cx.new(|cx| SelectState::new(rows(), None, cx))));
    cx.update(|w, cx| {
        let state = view.read(cx).0.clone();
        w.draw(cx).clear(cx);
        state.update(cx, |s, cx| s.open_menu(w, cx));
        w.draw(cx).clear(cx);
        let scroll = state.read(cx).scroll();
        scroll.set_offset(point(px(0.), px(-353.)));
        w.refresh();
        w.draw(cx).clear(cx);
        assert_eq!(scroll.offset().y, px(-353.));
        state.update(cx, |s, cx| s.set_items(rows(), w, cx));
        w.refresh();
        w.draw(cx).clear(cx);
        assert_eq!(scroll.offset().y, px(-353.));
        assert_eq!(state.read(cx).highlighted_index(), Some(0));
    });
}

#[test]
fn retained_selection_labels_follow_the_refreshed_menu_order() {
    let mut app = gpui::TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let rows = || vec![SelectItem::new("a", "Alpha"), SelectItem::new("b", "Beta")];
        let state = cx.new(|cx| {
            SelectState::with_values(rows(), &["a", "b"], cx).missing_selection(super::MissingSelection::Retain)
        });
        state.update(cx, |s, cx| {
            s.set_items(vec![SelectItem::new("b", "Bee")], window, cx);
            assert_eq!(Select::selected_label(s).as_deref(), Some("Bee, Alpha"));
            s.set_items(rows(), window, cx);
            assert_eq!(Select::selected_label(s).as_deref(), Some("Alpha, Beta"));
        });
    });
}
