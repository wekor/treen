use super::{Select, SelectItem, SelectState};
use gpui::{AppContext, SharedString, TestAppContext, px};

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
            assert_eq!(state.open, select_first);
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
    cx.update(|_, cx| assert!(!view.read(cx).state.read(cx).open));
    cx.simulate_click(position, Modifiers::default());
    cx.update(|_, cx| assert!(view.read(cx).state.read(cx).open));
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
            assert_eq!(menu.highlighted_index, Some(row), "{key}");
            assert_eq!(menu.selected_index(), Some(0));
            assert!(menu.open);
        });
    }
    cx.update(|_, cx| assert!(state.read(cx).list.scroll().offset().y < px(0.)));
    press(cx, "escape");
    press(cx, "enter");
    press(cx, "b");
    press(cx, "enter");
    cx.update(|_, cx| {
        let menu = state.read(cx);
        assert_eq!(menu.selected_index(), Some(1));
        assert!(!menu.open);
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
        let input = state.read(cx).search_input.as_ref().unwrap().0.clone();
        input.update(cx, |s, cx| s.replace_and_mark_text_in_range(None, "bet", None, w, cx));
        w.draw(cx).clear(cx);
        (state, input)
    });
    press(cx, "down");
    press(cx, "enter");
    cx.update(|_, cx| {
        assert!(input.read(cx).is_composing());
        let menu = state.read(cx);
        assert!(menu.open);
        assert_eq!(menu.highlighted_index, Some(0));
        assert_eq!(menu.filtered_indices, [0, 1]);
    });
    press(cx, "escape");
    cx.update(|w, cx| {
        assert!(state.read(cx).open);
        assert!(!input.read(cx).is_composing());
        input.update(cx, |s, cx| {
            s.replace_and_mark_text_in_range(None, "bet", None, w, cx);
            s.unmark_text(w, cx);
        });
    });
    cx.update(|_, cx| assert_eq!(state.read(cx).filtered_indices, [1]));
    press(cx, "enter");
    cx.update(|_, cx| {
        let menu = state.read(cx);
        assert!(!menu.open);
        assert_eq!(menu.selected_index(), Some(1));
    });
}

#[test]
fn menu_size_does_not_enable_search_and_confirmation_returns_the_value() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    let (page, state) = cx.update(|window, cx| {
        let page = cx.new(|_| Vec::<SharedString>::new());
        let state = page.update(cx, |_, cx| {
            let options = vec![SelectItem::new("a", "Same"), SelectItem::new("b", "Same")];
            SelectState::with_value(options, Some("b"), cx)
                .on_confirm(window, cx, |page, value, _, _| page.push(value.clone()))
        });
        let menu = Select::new(&state).large_menu();
        assert_eq!(menu.menu_max_height, px(420.));
        assert!(!state.read(cx).searchable);
        assert_eq!(state.read(cx).selected_index(), Some(1));
        (page, state)
    });
    cx.update(|window, cx| {
        state.update(cx, |s, cx| {
            s.open_menu(window, cx);
            s.pick(0, s.revision, window, cx);
            assert!(!s.open);
        });
    });
    cx.update(|_, cx| assert_eq!(page.read(cx).as_slice(), ["a"]));
}

#[test]
fn window_change_subscription_preserves_confirmation_toggle_order_and_silent_updates() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    for multiple in [false, true] {
        let (page, state) = cx.update(|w, cx| {
            let page = cx.new(|_| Vec::<Vec<SharedString>>::new());
            let window_id = w.window_handle().window_id();
            let state = page.update(cx, |_, cx| {
                SelectState::new(vec![SelectItem::new("a", "A"), SelectItem::new("b", "B")], None, cx)
                    .multiple(multiple)
                    .on_change_in(w, cx, move |changes, values, window, _| {
                        assert_eq!(window.window_handle().window_id(), window_id);
                        changes.push(values.to_vec());
                    })
            });
            state.update(cx, |s, cx| s.set_selected_index(Some(1), w, cx));
            (page, state)
        });
        cx.update(|w, cx| {
            assert!(page.read(cx).is_empty());
            state.update(cx, |s, cx| {
                s.open_menu(w, cx);
                s.pick(if multiple { 0 } else { 1 }, s.revision, w, cx);
                assert_eq!(s.open, multiple);
                if multiple {
                    s.pick(1, s.revision, w, cx);
                }
            });
        });
        cx.update(|_, cx| {
            let expected = if multiple {
                vec![vec!["a", "b"], vec!["a"]]
            } else {
                vec![vec!["b"]]
            };
            assert_eq!(page.read(cx), &expected);
        });
    }
}

#[test]
fn searchable_multi_select_reports_values_in_menu_order() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    let (page, state) = cx.update(|_, cx| {
        let page = cx.new(|_| Vec::<SharedString>::new());
        let state = page.update(cx, |_, cx| {
            let options = vec![SelectItem::new("a", "Alpha"), SelectItem::new("b", "Beta")];
            SelectState::with_values(options, &["b", "missing", "b"], cx)
                .searchable(true)
                .on_change(cx, |page, values, _| page.extend_from_slice(values))
        });
        assert!(state.read(cx).searchable);
        assert_eq!(state.read(cx).selected_values(), ["b"]);
        (page, state)
    });
    cx.update(|window, cx| {
        state.update(cx, |s, cx| {
            s.open_menu(window, cx);
            s.pick(0, s.revision, window, cx);
            assert!(s.open);
        });
    });
    cx.update(|_, cx| assert_eq!(page.read(cx).as_slice(), ["a", "b"]));
}

#[test]
fn search_uses_original_indices_and_reopens_on_the_confirmed_option() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let items = vec![SelectItem::new("a", "Alpha"), SelectItem::new("b", "Beta")];
        let state = cx.new(|cx| SelectState::new(items, None, cx).searchable(true));
        state.update(cx, |s, cx| {
            s.ensure_search("Search".into(), window, cx);
            s.open_menu(window, cx);
            let initial = s.revision;
            let input = s.search_input.as_ref().unwrap().0.clone();
            input.update(cx, |i, cx| i.set_value("no match", window, cx));
            s.filter(cx);
            s.confirm_highlighted(window, cx);
            assert!(s.open && s.selected_value().is_none());
            input.update(cx, |i, cx| i.set_value(" BETA ", window, cx));
            s.filter(cx);
            assert_eq!(s.filtered_indices, [1]);
            s.pick(0, initial, window, cx);
            assert!(s.selected_value().is_none());
            s.confirm_highlighted(window, cx);
            assert!(!s.open);
            assert_eq!(s.selected_index(), Some(1));
            s.open_menu(window, cx);
            assert_eq!(s.filtered_indices, [0, 1]);
            assert_eq!(s.highlighted_index, Some(1));
        });
    });
}

#[test]
fn keyboard_navigation_uses_filtered_rows_and_preserves_hidden_selections() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let items = vec![
            SelectItem::new("a", "Team Alpha"),
            SelectItem::new("b", "Other"),
            SelectItem::new("c", "Team Charlie"),
        ];
        let state = cx.new(|cx| SelectState::with_values(items, &["b"], cx).searchable(true));
        state.update(cx, |s, cx| {
            s.ensure_search("Search".into(), window, cx);
            s.open_menu(window, cx);
            let input = s.search_input.as_ref().unwrap().0.clone();
            input.update(cx, |input, cx| input.set_value("team", window, cx));
            s.filter(cx);
            assert_eq!(s.filtered_indices, [0, 2]);
            s.move_highlight(treen_base::Step::Next, cx);
            assert_eq!(s.highlighted_index, Some(2));
            assert_eq!(s.selected_values(), ["b"]);
            s.confirm_highlighted(window, cx);
            assert_eq!(s.selected_values(), ["b", "c"]);
            assert!(s.open);
        });
    });
}

#[test]
fn stale_events_after_reordering_or_shortening_cannot_pick_a_different_option() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let a = SelectItem::new("a", "Alpha");
        let b = SelectItem::new("b", "Beta");
        let state = cx.new(|cx| SelectState::new(vec![a.clone(), b.clone()], None, cx).multiple(true));
        state.update(cx, |s, cx| {
            s.open_menu(window, cx);
            let before = s.revision;
            s.set_items(vec![b, a.clone()], window, cx);
            s.pick(1, before, window, cx);
            assert!(s.selected_value().is_none());
            s.pick(1, s.revision, window, cx);
            s.pick(0, s.revision, window, cx);
            assert_eq!(s.selected_values(), vec!["b", "a"]);
            let before = s.revision;
            s.set_items(vec![a], window, cx);
            s.pick(1, before, window, cx);
            assert_eq!(s.selected_index(), Some(0));
            s.pick(0, s.revision, window, cx);
            assert!(s.selected_value().is_none());
        });
    });
}

#[derive(Clone)]
struct OptionRow(u32, &'static str);

impl super::SelectableItem for OptionRow {
    type Value = u32;
    fn value(&self) -> &u32 {
        &self.0
    }
    fn label(&self) -> SharedString {
        self.1.into()
    }
}

#[test]
fn single_selection_keeps_the_first_menu_match_across_bulk_updates() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let options = || vec!["A", "B", "C"];
        let single = SelectState::new(options(), None, cx).selected_indices([99, 2, 1, 1]);
        assert_eq!(single.selected_values(), ["B"]);
        let multi = SelectState::new(options(), None, cx)
            .multiple(true)
            .selected_indices([99, 2, 1, 1]);
        assert_eq!(multi.selected_values(), ["B", "C"]);
        let state = cx.new(|_| multi.multiple(false).missing_selection(super::MissingSelection::Retain));
        state.update(cx, |s, cx| {
            assert_eq!(s.selected_values(), ["B"]);
            s.set_items(vec!["A", "C"], window, cx);
            assert_eq!(s.selected_values(), ["B"]);
            s.set_selected_values(&["B", "C", "A"], window, cx);
            assert_eq!(s.selected_values(), ["A"]);
            s.set_items(vec!["B", "A", "C"], window, cx);
            assert_eq!(s.selected_values(), ["A"]);
            s.set_selected_values(&[], window, cx);
            assert!(s.selected_values().is_empty());
        });
    });
}

#[test]
fn custom_values_refresh_silently_and_retained_items_reconcile_by_id() {
    use super::MissingSelection;
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let rows = || vec![OptionRow(2, "Two"), OptionRow(1, "One")];
        let state = cx.new(|cx| {
            SelectState::with_selected_values(rows(), &[1, 2, 1, 3], cx).missing_selection(MissingSelection::Retain)
        });
        state.update(cx, |s, cx| {
            assert_eq!(s.selected_values(), [2, 1]);
            s.set_items(vec![OptionRow(1, "First")], window, cx);
            assert_eq!(s.selected_values(), [1, 2]);
            assert_eq!(s.selected_label().as_deref(), Some("First, Two"));
            s.set_items(vec![], window, cx);
            assert_eq!(s.selected_value(), Some(&1));
            assert_eq!(s.selected_index(), None);
            assert!(s.filtered_indices.is_empty());
            s.set_items(rows(), window, cx);
            assert_eq!(s.selected_values(), [2, 1]);
            assert_eq!(s.selected_label().as_deref(), Some("Two, One"));
            s.set_items(vec![], window, cx);
            s.set_selected_values(&[], window, cx);
            assert!(s.selected_values().is_empty());
        });
        let state = cx.new(|cx| {
            SelectState::with_selected_value(rows(), Some(&1), cx).missing_selection(MissingSelection::Retain)
        });
        state.update(cx, |s, cx| {
            assert_eq!(s.selected_index(), Some(1));
            s.set_items(vec![OptionRow(2, "Two")], window, cx);
            assert_eq!(s.selected_value(), Some(&1));
            s.open_menu(window, cx);
            s.confirm_highlighted(window, cx);
            assert_eq!(s.selected_values(), [2]);
        });
        let clear = cx.new(|cx| SelectState::with_selected_value(rows(), Some(&2), cx));
        clear.update(cx, |s, cx| {
            s.set_items(vec![], window, cx);
            assert!(s.selected_value().is_none());
        });
    });
}

#[test]
fn missing_options_in_the_menu_can_be_deselected_after_a_partial_refresh() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let state = cx.new(|cx| {
            SelectState::with_selected_values(vec![OptionRow(4, "Four")], &[4], cx)
                .missing_selection(super::MissingSelection::KeepInMenu)
        });
        state.update(cx, |s, cx| {
            s.set_items(vec![], window, cx);
            assert_eq!(s.selected_index(), Some(0));
            s.set_items(vec![OptionRow(4, "New")], window, cx);
            assert_eq!(s.selected_label().as_deref(), Some("New"));
            s.set_items(vec![], window, cx);
            s.open_menu(window, cx);
            s.confirm_highlighted(window, cx);
            assert!(s.selected_values().is_empty());
            s.set_items(vec![], window, cx);
            assert!(s.filtered_indices.is_empty());
        });
    });
}

#[test]
fn search_normalizes_once_per_item_and_rebuilds_after_replacement() {
    use std::{cell::Cell, rc::Rc};
    #[derive(Clone)]
    struct Row(u32, &'static str, Rc<Cell<usize>>);
    impl super::SelectableItem for Row {
        type Value = u32;
        fn value(&self) -> &u32 {
            &self.0
        }
        fn label(&self) -> SharedString {
            self.2.set(self.2.get() + 1);
            self.1.into()
        }
    }
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let count = Rc::new(Cell::new(0));
        let rows = (0..1000).map(|id| Row(id, "Équipe", count.clone())).collect();
        let state = cx.new(|cx| SelectState::new(rows, None, cx).searchable(true));
        state.update(cx, |s, cx| {
            s.ensure_search("Search".into(), window, cx);
            let input = s.search_input.as_ref().unwrap().0.clone();
            s.filter(cx);
            assert_eq!(count.get(), 0);
            for query in ["é", " ÉQ ", "équi"] {
                input.update(cx, |i, cx| i.set_value(query, window, cx));
                s.filter(cx);
                assert_eq!(s.filtered_indices.len(), 1000);
                assert_eq!(count.get(), 1000);
            }
            s.set_items(
                vec![Row(1, "Changed", count.clone()), Row(2, "Équipe", count.clone())],
                window,
                cx,
            );
            assert_eq!(s.filtered_indices, [1]);
            assert_eq!(count.get(), 1002);
        });
    });
}

#[test]
fn indexed_and_slice_selection_preserve_menu_order_and_single_mode() {
    use std::collections::HashSet;
    let app = TestAppContext::single();
    app.update(|cx| {
        for count in [1, 100] {
            let keys = (0..count).collect::<Vec<_>>();
            let set = keys.iter().copied().collect::<HashSet<_>>();
            let rows = (0..1000).rev().map(|id| OptionRow(id, "Row")).collect::<Vec<_>>();
            let expected = SelectState::with_selected_values(rows.clone(), &keys, cx).selected_values();
            let state = cx.new(|cx| SelectState::with_selected_set(rows, &set, cx));
            state.update(cx, |s, cx| {
                assert_eq!(s.selected_values(), expected);
                s.multiple = false;
                s.set_selected_set(&set, cx);
                assert_eq!(s.selected_values(), [count - 1]);
            });
        }
    });
}

#[test]
fn refresh_preserves_filtered_highlight_by_value_and_rejects_old_clicks() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let rows = vec![OptionRow(1, "Team A"), OptionRow(2, "Hidden"), OptionRow(3, "Team B")];
        let state = cx.new(|cx| SelectState::new(rows, None, cx).searchable(true));
        state.update(cx, |s, cx| {
            s.ensure_search("Search".into(), window, cx);
            s.open_menu(window, cx);
            s.search_input
                .as_ref()
                .unwrap()
                .0
                .clone()
                .update(cx, |i, cx| i.set_value("team", window, cx));
            s.filter(cx);
            s.move_highlight(treen_base::Step::Next, cx);
            let old = s.revision;
            s.set_items(
                vec![OptionRow(2, "Other"), OptionRow(3, "Team Bee"), OptionRow(1, "Team A")],
                window,
                cx,
            );
            assert_eq!(s.filtered_indices, [1, 2]);
            assert_eq!(s.highlighted_index, Some(1));
            s.pick(2, old, window, cx);
            assert!(s.open);
            s.confirm_highlighted(window, cx);
            assert_eq!(s.selected_value(), Some(&3));
        });
    });
}

#[test]
fn same_rows_do_not_reset_a_manually_scrolled_menu_to_the_highlight() {
    use crate::tests::themed_app;
    use gpui::{Context, Entity, IntoElement, Render, Window, point};
    struct Host(Entity<SelectState<OptionRow>>);
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Select::new(&self.0).menu_max_height(px(100.))
        }
    }
    let mut app = themed_app();
    let rows = || (0..100).map(|id| OptionRow(id, "Row")).collect();
    let (view, cx) = app.add_window_view(|_, cx| Host(cx.new(|cx| SelectState::new(rows(), None, cx))));
    cx.update(|w, cx| {
        let state = view.read(cx).0.clone();
        w.draw(cx).clear(cx);
        state.update(cx, |s, cx| s.open_menu(w, cx));
        w.draw(cx).clear(cx);
        let scroll = state.read(cx).list.scroll();
        scroll.set_offset(point(px(0.), px(-353.)));
        w.refresh();
        w.draw(cx).clear(cx);
        assert_eq!(scroll.offset().y, px(-353.));
        state.update(cx, |s, cx| s.set_items(rows(), w, cx));
        w.refresh();
        w.draw(cx).clear(cx);
        assert_eq!(scroll.offset().y, px(-353.));
        assert_eq!(state.read(cx).highlighted_index, Some(0));
    });
}
