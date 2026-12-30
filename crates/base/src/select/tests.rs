use super::{SelectItem, SelectState};
use gpui::{AppContext, SharedString, TestAppContext};
use std::{cell::Cell, rc::Rc};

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
            s.open_menu(window, cx);
            let initial = s.revision;
            let input = s.search_input().unwrap().clone();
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
            s.open_menu(window, cx);
            let input = s.search_input().unwrap().clone();
            input.update(cx, |input, cx| input.set_value("team", window, cx));
            s.filter(cx);
            assert_eq!(s.filtered_indices, [0, 2]);
            s.move_highlight(crate::Step::Next, cx);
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
            assert_eq!(
                s.selected_items().map(|item| item.1).collect::<Vec<_>>(),
                ["First", "Two"]
            );
            s.set_items(vec![], window, cx);
            assert_eq!(s.selected_value(), Some(&1));
            assert_eq!(s.selected_index(), None);
            assert!(s.filtered_indices.is_empty());
            s.set_items(rows(), window, cx);
            assert_eq!(s.selected_values(), [2, 1]);
            assert_eq!(
                s.selected_items().map(|item| item.1).collect::<Vec<_>>(),
                ["Two", "One"]
            );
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
            assert_eq!(s.selected_items().map(|item| item.1).collect::<Vec<_>>(), ["New"]);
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
            s.open_menu(window, cx);
            let input = s.search_input().unwrap().clone();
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
fn clearing_search_and_resizing_never_reuses_a_partial_row_mapping() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let rows = vec![OptionRow(1, "Hidden"), OptionRow(2, "Team A"), OptionRow(3, "Team B")];
        let state = cx.new(|cx| SelectState::new(rows.clone(), Some(1), cx).searchable(true));
        state.update(cx, |s, cx| {
            s.open_menu(window, cx);
            let input = s.search_input().unwrap().clone();
            input.update(cx, |i, cx| i.set_value("team", window, cx));
            s.filter(cx);
            assert_eq!(s.filtered_indices(), [1, 2]);

            // The new menu has as many rows as the old search result.
            input.update(cx, |i, cx| i.set_value("", window, cx));
            s.set_items(rows[1..].to_vec(), window, cx);
            assert_eq!(s.filtered_indices(), [0, 1]);
            assert_eq!(s.highlighted_index(), Some(0));
            s.set_items(rows, window, cx);
            assert_eq!(s.filtered_indices(), [0, 1, 2]);
            assert_eq!(s.highlighted_index(), Some(1));
            s.set_items(vec![], window, cx);
            assert!(s.filtered_indices().is_empty());
            assert_eq!(s.highlighted_index(), None);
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

#[derive(Clone)]
struct CountedRow<V>(V, Rc<Cell<usize>>);

impl<V: Clone + PartialEq + 'static> super::SelectableItem for CountedRow<V> {
    type Value = V;

    fn value(&self) -> &V {
        self.1.set(self.1.get() + 1);
        &self.0
    }

    fn label(&self) -> SharedString {
        "Option".into()
    }
}

#[test]
fn closed_refresh_defers_the_initial_highlight_until_open() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let reads = Rc::new(Cell::new(0));
        let rows = || (0..1000).map(|i| CountedRow(i, reads.clone())).collect::<Vec<_>>();
        let state = cx.new(|cx| SelectState::new(rows(), Some(0), cx));
        state.update(cx, |s, cx| {
            let mut reversed = rows();
            reversed.reverse();
            s.set_items(reversed, window, cx);
            assert_eq!(s.selected_index(), Some(999));
            reads.set(0);
            s.set_items(rows(), window, cx);
            // Only the selection at the start of the new menu needs resolving.
            assert!(reads.get() < s.items.len(), "{} key reads", reads.get());
            assert_eq!(s.highlighted_index(), None);
            assert_eq!(s.selected_index(), Some(0));

            let mut shifted = rows();
            shifted.rotate_right(1);
            s.set_items(shifted, window, cx);
            s.open_menu(window, cx);
            assert_eq!(s.highlighted_index(), Some(1));
            s.move_highlight(crate::Step::Next, cx);
            s.confirm_highlighted(window, cx);
            assert_eq!(s.selected_value(), Some(&1));
            assert!(!s.is_open());
        });
    });
}

#[test]
fn an_open_empty_menu_highlights_the_first_arriving_option() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let state = cx.new(|cx| SelectState::new(Vec::new(), None, cx));
        state.update(cx, |s, cx| {
            s.open_menu(window, cx);
            assert_eq!(s.highlighted_index(), None);
            s.set_items(vec!["a", "b"], window, cx);
            assert_eq!(s.highlighted_index(), Some(0));
            s.confirm_highlighted(window, cx);
            assert_eq!(s.selected_value(), Some(&"a"));
        });
    });
}

#[test]
fn stable_refresh_only_reads_keys_for_the_selection_and_highlight() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let reads = Rc::new(Cell::new(0));
        let rows = || (0..10_000).map(|i| CountedRow(i, reads.clone())).collect();
        let state = cx.new(|cx| {
            SelectState::new(rows(), None, cx)
                .multiple(true)
                .selected_indices(9_000..10_000)
                .missing_selection(super::MissingSelection::Retain)
        });
        state.update(cx, |s, cx| {
            s.open_menu(window, cx);
            let revision = s.revision;
            reads.set(0);
            s.set_items(rows(), window, cx);
            assert!(reads.get() <= 2 * (1_000 + 1), "{} key reads", reads.get());
            assert_eq!(s.highlighted_index(), Some(9_000));
            s.pick(9_000, revision, window, cx);
            assert_eq!(s.selected_items().count(), 1_000);
        });
    });
}

#[test]
fn a_partial_reorder_only_searches_for_moved_selections() {
    #[derive(Clone, PartialEq)]
    struct Key(usize);

    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let reads = Rc::new(Cell::new(0));
        let mut rows: Vec<_> = (0..1000).map(|i| CountedRow(Key(i), reads.clone())).collect();
        let state = cx.new(|cx| {
            SelectState::new(rows.clone(), None, cx)
                .multiple(true)
                .selected_indices(0..100)
        });
        rows.swap(0, 999);
        state.update(cx, |s, cx| {
            s.set_items(rows, window, cx);
            assert!(reads.get() < 2 * s.items.len(), "{} key reads", reads.get());
            assert!(s.selected_indices.iter().copied().eq((1..100).chain([999])));
        });
    });
}

#[test]
fn bulk_text_refresh_avoids_scanning_the_menu_for_every_selection() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let reads = Rc::new(Cell::new(0));
        let mut rows: Vec<_> = (0..2000)
            .map(|i| CountedRow(SharedString::from(format!("id-{i}")), reads.clone()))
            .collect();
        let state = cx.new(|cx| {
            SelectState::new(rows.clone(), None, cx)
                .multiple(true)
                .selected_indices((0..2000).step_by(2))
        });
        rows.reverse();
        state.update(cx, |s, cx| {
            s.set_items(rows, window, cx);
            assert!(s.selected_indices.iter().copied().eq((1..2000).step_by(2)));
            assert!(s.filtered_indices().iter().copied().eq(0..2000));
            let full_scan = s.items.len() * s.selected_indices.len();
            assert!(reads.get() < full_scan / 4, "{} key reads", reads.get());
        });
    });
}

#[test]
fn bulk_refresh_preserves_menu_order_missing_values_and_filtered_highlight() {
    use super::MissingSelection::{Clear, KeepInMenu, Retain};

    const ROWS: usize = 600;
    const MISSING: [usize; 3] = [3, 12, 60];

    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let row = |id: usize| SelectItem::new(format!("id-{id}"), if id.is_multiple_of(2) { "Even" } else { "Odd" });
        for policy in [Clear, KeepInMenu, Retain] {
            let state = cx.new(|cx| {
                SelectState::new((0..ROWS).map(row).collect(), None, cx)
                    .searchable(true)
                    .multiple(true)
                    .selected_indices((0..ROWS).step_by(3))
                    .missing_selection(policy)
            });
            state.update(cx, |s, cx| {
                s.open_menu(window, cx);
                let input = s.search_input().unwrap().clone();
                input.update(cx, |i, cx| i.set_value("even", window, cx));
                s.filter(cx);
                let old = s.revision;
                let reordered = (0..ROWS).rev().filter(|i| !MISSING.contains(i));
                s.set_items(reordered.clone().map(row).collect(), window, cx);
                let mut expected: Vec<_> = reordered
                    .filter(|id| id.is_multiple_of(3))
                    .map(|id| row(id).value)
                    .collect();
                if policy != Clear {
                    expected.extend(MISSING.map(|id| row(id).value));
                }
                assert_eq!(s.selected_values(), expected);
                let first = ROWS - MISSING.len() - 1;
                assert_eq!(s.highlighted_index(), Some(first));
                let missing_even = if policy == KeepInMenu { 0 } else { 2 };
                assert_eq!(s.filtered_indices.len(), ROWS / 2 - missing_even);
                s.pick(first, old, window, cx);
                assert_eq!(s.selected_values(), expected);

                s.set_items((0..ROWS).map(row).collect(), window, cx);
                let expected = (0..ROWS)
                    .step_by(3)
                    .filter(|id| policy != Clear || !MISSING.contains(id));
                assert!(s.selected_indices.iter().copied().eq(expected));
                assert!(s.retained.is_empty());
                assert_eq!(s.highlighted_index(), Some(0));
            });
        }
    });
}

#[test]
fn reordered_selections_use_menu_order_then_the_previous_order_of_missing_items() {
    use super::MissingSelection::{Clear, KeepInMenu, Retain};

    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        for policy in [Clear, Retain, KeepInMenu] {
            let state = cx.new(|cx| {
                SelectState::new(vec!["a", "b", "c", "d", "e"], None, cx)
                    .multiple(true)
                    .selected_indices(0..5)
                    .missing_selection(policy)
            });
            state.update(cx, |s, cx| {
                s.set_items(vec!["d", "other", "b"], window, cx);
                if policy == Clear {
                    assert_eq!(s.selected_values(), ["d", "b"]);
                } else {
                    assert_eq!(s.selected_values(), ["d", "b", "a", "c", "e"]);
                }
                if policy == KeepInMenu {
                    assert_eq!(s.items, ["d", "other", "b", "a", "c", "e"]);
                    assert_eq!(s.selected_indices, [0, 2, 3, 4, 5]);
                } else {
                    assert_eq!(s.items, ["d", "other", "b"]);
                    assert_eq!(s.selected_indices, [0, 2]);
                }
            });
        }
    });
}

#[test]
fn stable_selection_refreshes_labels_and_reconciles_returning_values() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let state = cx.new(|cx| {
            SelectState::with_selected_values(vec![OptionRow(1, "A"), OptionRow(2, "B")], &[1, 2], cx)
                .missing_selection(super::MissingSelection::Retain)
        });
        state.update(cx, |s, cx| {
            s.set_items(vec![OptionRow(1, "New A")], window, cx);
            assert_eq!(s.selected_values(), [1, 2]);
            s.set_items(vec![OptionRow(1, "New A"), OptionRow(2, "New B")], window, cx);
            assert_eq!(s.selected_indices, [0, 1]);
            assert!(s.retained.is_empty());
            s.set_items(vec![OptionRow(1, "First"), OptionRow(2, "Second")], window, cx);
            assert_eq!(
                s.selected_items().map(|row| row.1).collect::<Vec<_>>(),
                ["First", "Second"]
            );
        });
    });
}

#[test]
fn refresh_preserves_filtered_highlight_by_value_and_rejects_old_clicks() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let rows = vec![OptionRow(1, "Team A"), OptionRow(2, "Hidden"), OptionRow(3, "Team B")];
        let state = cx.new(|cx| SelectState::new(rows, None, cx).searchable(true));
        state.update(cx, |s, cx| {
            s.open_menu(window, cx);
            s.search_input
                .as_ref()
                .unwrap()
                .0
                .clone()
                .update(cx, |i, cx| i.set_value("team", window, cx));
            s.filter(cx);
            s.move_highlight(crate::Step::Next, cx);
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

            // The same ID at the same index can disappear under the current filter.
            s.set_items(
                vec![OptionRow(2, "Other"), OptionRow(3, "Hidden"), OptionRow(1, "Team A")],
                window,
                cx,
            );
            assert_eq!(s.filtered_indices, [2]);
            assert_eq!(s.highlighted_index(), Some(2));
            assert_eq!(s.selected_value(), Some(&3));
        });
    });
}

#[test]
fn a_searchable_field_creates_one_editor_on_first_open_and_reuses_it() {
    use gpui::Focusable as _;

    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let state = cx.new(|cx| SelectState::new(vec!["Alpha", "Beta"], None, cx).searchable(true));
        SelectState::prepare(&state, false, || panic!("unused search hint"), window, cx);
        assert!(state.read(cx).search_input().is_none());
        state.update(cx, |s, cx| {
            s.open_menu(window, cx);
            let input = s.search_input().unwrap().clone();
            assert!(input.focus_handle(cx).is_focused(window));
            input.update(cx, |i, cx| i.set_value("beta", window, cx));
            s.filter(cx);
            assert_eq!(s.filtered_indices(), [1]);
            s.close_menu(window, cx);
            s.open_menu(window, cx);
            assert_eq!(s.search_input(), Some(&input));
            assert!(input.read(cx).value().is_empty());
            assert!(input.focus_handle(cx).is_focused(window));
            assert_eq!(s.filtered_indices(), [0, 1]);
        });
    });
}

#[test]
fn dismiss_returns_focus_only_while_the_list_or_its_editor_owns_it() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        for searchable in [false, true] {
            let state = cx.new(|cx| SelectState::new(vec!["First"], None, cx).searchable(searchable));
            SelectState::prepare(&state, false, || "Search".into(), window, cx);
            let other = cx.focus_handle();
            state.update(cx, |s, cx| {
                s.open_menu(window, cx);
                assert!(s.owns_focus(window, cx));
                s.close_menu(window, cx);
                assert!(s.focus.is_focused(window));
                s.open_menu(window, cx);
                other.focus(window, cx);
                s.close_menu(window, cx);
                assert!(other.is_focused(window));
                s.open_menu(window, cx);
            });
            SelectState::prepare(&state, true, || panic!("recreated disabled editor"), window, cx);
            assert!(!state.read(cx).is_open());
            assert!(window.focused(cx).is_none());
        }
    });
}
