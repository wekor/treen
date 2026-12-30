mod columns;

use super::layout::ColumnLayout;
use super::{DataTable, ViewportMode, new, on_row_click, set_rows};
use gpui::{AppContext, Context, Entity, IntoElement, Render, TestAppContext, Window, px};

struct ClickableTable {
    table: Entity<DataTable<usize>>,
    activations: Vec<usize>,
}

impl ClickableTable {
    fn new(mode: ViewportMode, last: usize, cx: &mut Context<Self>) -> Self {
        use super::{Column, set_row_id, set_viewport};
        use gpui::{InteractiveElement as _, Styled as _, div};

        let column = Column::new("Value", px(140.), move |&i: &usize, _| {
            let name = if i == last {
                "last"
            } else if i == 0 {
                "first"
            } else {
                "other"
            };
            div()
                .debug_selector(move || name.into())
                .size(px(16.))
                .into_any_element()
        });
        let table = new(vec![column], ("Empty", None), cx);
        set_viewport(&table, mode, cx);
        set_row_id(&table, |&id| id.into(), cx);
        set_rows(&table, (0..=last).collect(), cx);
        on_row_click(&table, cx, |host, &item, _, _| host.activations.push(item));
        Self {
            table,
            activations: Vec::new(),
        }
    }
}

impl Render for ClickableTable {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        use gpui::{ParentElement as _, Styled as _, div};
        div().w(px(320.)).h(px(180.)).child(self.table.clone())
    }
}

#[test]
fn a_clickable_table_has_one_row_stop_and_activates_the_visible_keyboard_target() {
    use super::set_loading;
    use crate::tests::{press, themed_app};

    for mode in [ViewportMode::Embedded, ViewportMode::Fit, ViewportMode::Paged] {
        let mut app = themed_app();
        let last = if mode == ViewportMode::Embedded { 1 } else { 9999 };
        let (host, cx) = app.add_window_view(|_, cx| ClickableTable::new(mode, last, cx));
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            w.focus_next(cx);
            assert!(w.focused(cx).is_some());
        });
        for key in ["down", "enter", "end", "space"] {
            press(cx, key);
            cx.update(|w, cx| w.draw(cx).clear(cx));
        }
        cx.update(|_, cx| assert_eq!(host.read(cx).activations, [1, last]));
        assert!(cx.debug_bounds("last").is_some(), "{mode:?}");
        for key in ["home", "up", "enter"] {
            press(cx, key);
        }
        cx.update(|window, cx| {
            assert_eq!(host.read(cx).activations, [1, last, 0]);
            let table = host.read(cx).table.clone();
            set_rows(&table, (0..=last).rev().collect(), cx);
            window.draw(cx).clear(cx);
        });
        assert!(cx.debug_bounds("first").is_some(), "reordered row in {mode:?}");
        press(cx, "enter");
        cx.update(|window, cx| {
            assert_eq!(host.read(cx).activations, [1, last, 0, 0]);
            let table = host.read(cx).table.clone();
            set_loading(&table, true, cx);
            window.draw(cx).clear(cx);
        });
        press(cx, "space");
        cx.update(|_, cx| assert_eq!(host.read(cx).activations, [1, last, 0, 0]));
    }
}

#[test]
fn only_keyboard_focus_replaces_the_active_row_divider_with_a_ring() {
    use crate::ActiveTheme as _;
    use crate::tests::{press, themed_app};
    use gpui::{Modifiers, Styled as _, VisualTestContext, transparent_black};

    for mode in [ViewportMode::Embedded, ViewportMode::Fit, ViewportMode::Paged] {
        let mut app = themed_app();
        let (host, cx) = app.add_window_view(|_, cx| ClickableTable::new(mode, 1, cx));
        cx.simulate_accessibility_activation();
        let table = cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            host.read(cx).table.clone()
        });
        let check = |cx: &mut VisualTestContext, active: usize, show_ring: bool| {
            cx.update(|window, cx| {
                window.draw(cx).clear(cx);
                let tree: serde_json::Value = serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
                let focus = tree["gpui_focus"].as_str().expect("the table should retain focus");
                let row = tree["active_descendant_focus"]
                    .as_str()
                    .expect("the table should report its active row");
                assert_eq!(tree["nodes"][focus]["aria"]["role"], "Table", "{mode:?}");
                assert_eq!(tree["nodes"][row]["aria"]["role"], "Row", "{mode:?}");
                // The header occupies row zero in the accessibility tree.
                assert_eq!(tree["nodes"][row]["aria"]["row_index"], active + 1, "{mode:?}");

                table.update(cx, |table, cx| {
                    let columns = table.columns(cx.theme());
                    for ix in 0..table.len() {
                        let mut row = table.body_row(ix, &columns, window, cx);
                        let style = row.style();
                        let ring = show_ring && ix == active;
                        let shadow = ring.then(|| crate::focus_ring(cx));
                        let border = if ring { transparent_black() } else { cx.theme().border };
                        assert_eq!(style.box_shadow, shadow, "{mode:?} row {ix}");
                        assert_eq!(style.border_color, Some(border), "{mode:?} row {ix}");
                    }
                });
            });
        };
        let click = |cx: &mut VisualTestContext, row| {
            let at = cx.debug_bounds(row).unwrap().center();
            cx.simulate_click(at, Modifiers::default());
        };
        click(cx, "last");
        check(cx, 1, false);
        press(cx, "enter");
        check(cx, 1, true);
        press(cx, "up");
        check(cx, 0, true);
        click(cx, "first");
        check(cx, 0, false);
        cx.update(|_, cx| assert_eq!(host.read(cx).activations, [1, 1, 0], "{mode:?}"));
    }
}

#[test]
fn a_focused_cell_button_keeps_its_activation_keys() {
    use super::Column;
    use crate::Button;
    use crate::tests::{press, themed_app};
    use gpui::{Context, IntoElement, Render, Window};
    use std::cell::Cell;
    use std::rc::Rc;

    struct Host(gpui::Entity<super::DataTable<usize>>);
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.0.clone()
        }
    }
    let mut app = themed_app();
    let hits = Rc::new(Cell::new(0));
    let counter = hits.clone();
    let (_, cx) = app.add_window_view(move |_, cx| {
        let column = Column::new("Action", px(120.), move |_: &usize, _| {
            let counter = counter.clone();
            Button::new("action")
                .label("Run")
                .on_click(move |_, _, _| counter.set(counter.get() + 1))
                .into_any_element()
        });
        let table = new(vec![column], ("Empty", None), cx);
        set_rows(&table, vec![0], cx);
        on_row_click(&table, cx, |_, _, _, _| panic!("cell key activated the row"));
        Host(table)
    });
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        window.focus_next(cx);
        window.focus_next(cx);
    });
    press(cx, "enter");
    press(cx, "space");
    assert_eq!(hits.get(), 2);
}

#[test]
fn a_row_shares_one_animation_key_across_its_columns_and_skips_placeholders() {
    use super::{Column, set_loading, set_row_animation_key};
    use crate::ActiveTheme as _;
    use gpui::div;
    use std::{cell::Cell, rc::Rc};

    let mut app = crate::tests::themed_app();
    app.add_empty_window().update(|window, cx| {
        let column = || Column::new("Value", 100., |_: &u64, _| div().into_any_element());
        let table = new(vec![column(), column(), column()], ("Empty", None), cx);
        let calls = Rc::new(Cell::new(0));
        let count = calls.clone();
        set_row_animation_key(
            &table,
            move |&id| {
                count.set(count.get() + 1);
                Some(id)
            },
            cx,
        );
        set_rows(&table, vec![42], cx);
        for loading in [false, true] {
            set_loading(&table, loading, cx);
            table.update(cx, |table, cx| {
                let columns = table.columns(cx.theme());
                let _ = table.body_row(0, &columns, window, cx);
            });
            assert_eq!(calls.get(), 1);
        }
    });
}

#[test]
fn refreshing_the_same_rows_only_checks_the_active_key() {
    use std::{cell::Cell, rc::Rc};
    let app = TestAppContext::single();
    app.update(|cx| {
        let table = new(vec![], ("Empty", None), cx);
        let calls = Rc::new(Cell::new(0));
        let count = calls.clone();
        super::set_row_id(
            &table,
            move |&id: &usize| {
                count.set(count.get() + 1);
                id.into()
            },
            cx,
        );
        set_rows(&table, (0..10_000).collect(), cx);
        set_rows(&table, (0..10_000).collect(), cx);
        assert_eq!(calls.get(), 0);
        let _view = cx.new(|cx| on_row_click(&table, cx, |_, _, _, _| {}));
        set_rows(&table, (0..10_000).collect(), cx);
        assert_eq!(calls.get(), 2);
    });
}

#[test]
fn a_previous_frame_cannot_activate_a_replacement_row() {
    use crate::tests::themed_app;
    use gpui::{InputEvent as _, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent};
    let mut app = themed_app();
    let (host, cx) = app.add_window_view(|_, cx| ClickableTable::new(ViewportMode::Embedded, 1, cx));
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let position = cx.debug_bounds("first").unwrap().center();
    cx.update(|w, cx| {
        let table = host.read(cx).table.clone();
        let button = MouseButton::Left;
        w.dispatch_event(
            MouseDownEvent {
                button,
                position,
                click_count: 1,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        set_rows(&table, vec![2, 3], cx);
        w.dispatch_event(
            MouseUpEvent {
                button,
                position,
                click_count: 1,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        assert!(host.read(cx).activations.is_empty());
        w.draw(cx).clear(cx);
    });
    cx.simulate_click(position, Modifiers::default());
    cx.update(|_, cx| assert_eq!(host.read(cx).activations, [2]));
}

#[test]
fn pins_through_the_first_named_column_and_releases_actions_first() {
    let columns = |room| ColumnLayout::new(vec![px(30.), px(120.), px(150.), px(90.)], px(room), 1, true, px(0.));
    let pinned = columns(320.);
    assert_eq!(pinned.middle, 2..3);
    assert_eq!(pinned.leading(), px(150.));
    assert_eq!(columns(240.).middle, 2..4);
    assert_eq!(columns(150.).middle, 0..4);
    assert_eq!(columns(390.).middle, 0..4);
    assert!(!columns(390.).overflow);
    assert!(!columns(0.).overflow);
}

#[test]
fn horizontal_bar_reaches_the_right_edge_without_extending_the_scroll_range() {
    let widths = vec![px(166.), px(120.), px(88.), px(72.)];
    for room in [420., 230., 140.] {
        let columns = ColumnLayout::new(widths.clone(), px(room), 0, true, px(0.));
        let track = px(room) - columns.leading();
        let overflow = columns.width(columns.middle.start..widths.len()) - track;
        assert_eq!(overflow, px(446. - room));
    }
}

#[test]
fn a_scrolling_table_keeps_at_least_one_column_in_the_viewport() {
    for count in 1..=4 {
        for first in 0..count {
            let layout = ColumnLayout::new(vec![px(100.); count], px(80.), first, true, px(0.));
            assert_eq!(layout.middle, 0..count);
        }
    }
    let two = ColumnLayout::new(vec![px(100.); 2], px(150.), 0, true, px(0.));
    assert_eq!(two.middle, 1..2);
    let empty = ColumnLayout::new(vec![], px(10.), 0, true, px(0.));
    assert!(!empty.overflow);
    assert_eq!(empty.middle, 0..0);
}

#[test]
fn loading_is_reported_once_on_the_table_and_cleared_when_rows_return() {
    use super::{Column, DataTable, ViewportMode, set_loading, set_viewport, skeleton};
    use crate::tests::{accessibility_nodes, themed_app};
    use gpui::{Context, Entity, IntoElement, Render, Window, div};

    struct Host {
        table: Entity<DataTable<usize>>,
        placeholders: bool,
    }
    impl Render for Host {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            if self.placeholders {
                skeleton(&self.table, 3, cx)
            } else {
                self.table.clone().into_any_element()
            }
        }
    }
    for mode in [ViewportMode::Embedded, ViewportMode::Fit, ViewportMode::Paged] {
        let mut app = themed_app();
        let (host, cx) = app.add_window_view(|_, cx| {
            let column = Column::new("Size", px(150.), |_: &usize, _| div().into_any_element());
            let table = new(vec![column], ("Empty", None), cx);
            set_viewport(&table, mode, cx);
            set_rows(&table, vec![1, 2, 3], cx);
            Host {
                table,
                placeholders: false,
            }
        });
        cx.simulate_accessibility_activation();
        for (loading, placeholders) in [(true, false), (false, false), (false, true), (false, false)] {
            cx.update(|w, cx| {
                host.update(cx, |host, cx| {
                    host.placeholders = placeholders;
                    set_loading(&host.table, loading, cx);
                    cx.notify();
                });
                w.refresh();
                w.draw(cx).clear(cx);
                let nodes = accessibility_nodes(w);
                let loading_nodes = nodes
                    .values()
                    .map(|node| &node["aria"])
                    .filter(|a| a["description"] == crate::tr("common.loading"))
                    .collect::<Vec<_>>();
                assert_eq!(loading_nodes.len(), usize::from(loading || placeholders), "{mode:?}");
                if let Some(node) = loading_nodes.first() {
                    assert_eq!(node["role"], "Table");
                }
            });
        }
    }
}

#[test]
fn the_sort_label_and_icon_share_one_activation_target() {
    use crate::tests::themed_app;
    use gpui::{Modifiers, div, point};
    use std::{cell::Cell, rc::Rc};
    let mut app = themed_app();
    let hits = Rc::new(Cell::new(0));
    let (_, cx) = app.add_window_view(|_, cx| {
        let column = super::Column::new("Size", px(150.), |_: &usize, _| div().into_any_element()).sortable();
        let table = new(vec![column], ("Empty", None), cx);
        set_rows(&table, vec![1], cx);
        let count = hits.clone();
        super::on_sort(&table, cx, move |_, ix, _| {
            assert_eq!(ix, 0);
            count.set(count.get() + 1);
        });
        ClickableTable {
            table,
            activations: Vec::new(),
        }
    });
    cx.update(|w, cx| w.draw(cx).clear(cx));
    for (x, expected) in [(17., 1), (46., 2), (130., 2)] {
        cx.simulate_click(point(px(x), px(14.)), Modifiers::default());
        assert_eq!(hits.get(), expected, "x = {x}");
    }
}

#[test]
fn accessible_sort_button_identifies_the_column_and_current_order() {
    use super::{Column, DataTable, on_sort, set_sort};
    use crate::tests::{accessibility_nodes, themed_app};
    use gpui::{Context, Entity, IntoElement, Render, Window, div};
    struct Host(Entity<DataTable<usize>>);
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.0.clone()
        }
    }
    let mut app = themed_app();
    let (host, cx) = app.add_window_view(|_, cx| {
        let column = Column::new("Size", px(150.), |_: &usize, _| div().into_any_element()).sortable();
        let table = new(vec![column], ("Empty", None), cx);
        set_rows(&table, vec![1], cx);
        on_sort(&table, cx, |_, _, _| {});
        Host(table)
    });
    cx.simulate_accessibility_activation();
    for order in [Some(false), Some(true), None] {
        cx.update(|w, cx| {
            let table = host.read(cx).0.clone();
            set_sort(&table, order.map(|desc| (0, desc)), cx);
            w.draw(cx).clear(cx);
            let nodes = accessibility_nodes(w);
            let label = crate::tr("common.sort_by").replace("{column}", "Size");
            let button = nodes
                .values()
                .map(|node| &node["aria"])
                .find(|node| node["label"] == label && node["role"] == "Button")
                .unwrap();
            let expected = order.map(|desc| crate::tr(if desc { "common.descending" } else { "common.ascending" }));
            assert_eq!(button["description"].as_str(), expected);
            assert_eq!(nodes.values().filter(|node| node["aria"]["label"] == "Size").count(), 1);
        });
    }
}

#[test]
fn business_keys_survive_reordering_and_mapping_without_using_titles() {
    use super::{Column, new_with_ids, next_sort, on_sort, set_sort};
    use gpui::{IntoElement, div};
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Sort {
        Size,
        Name,
    }

    let mut app = TestAppContext::single();
    app.add_empty_window().update(|_, cx| {
        for keys in [[Sort::Name, Sort::Size], [Sort::Size, Sort::Name]] {
            let cols = keys
                .into_iter()
                .map(|key| {
                    Column::new("Same", 100., |_: &usize, _| div().into_any_element())
                        .sortable_by(key)
                        .map_row(|x: &Option<usize>| x.as_ref(), |_, _| div().into_any_element())
                })
                .collect();
            let table = new_with_ids(cols, ("Empty", None), cx);
            let view = cx.new(|cx| {
                on_sort(&table, cx, |sort, by, _| *sort = next_sort(*sort, by));
                None::<(Sort, bool)>
            });
            let sort = table.read(cx).on_sort.clone().unwrap();
            for expected in [Some((Sort::Size, true)), Some((Sort::Size, false)), None] {
                sort(
                    table.read(cx).cols[keys.iter().position(|k| *k == Sort::Size).unwrap()]
                        .sort_id
                        .unwrap(),
                    cx,
                );
                assert_eq!(*view.read(cx), expected);
                set_sort(&table, *view.read(cx), cx);
                assert_eq!(table.read(cx).sort, expected);
            }
        }
    });
}

#[test]
#[should_panic(expected = "duplicate column sort ID")]
fn duplicate_sort_ids_cannot_produce_two_active_arrows() {
    use super::{Column, new_with_ids};
    use gpui::{IntoElement, div};
    let app = TestAppContext::single();
    app.update(|cx| {
        let col = || Column::new("Name", 80., |_: &(), _| div().into_any_element()).sortable_by("name");
        new_with_ids(vec![col(), col()], ("Empty", None), cx);
    });
}

#[test]
fn replacing_the_empty_message_keeps_the_hint() {
    let app = TestAppContext::single();
    app.update(|cx| {
        let table = new::<u8>(vec![], ("Empty", Some("Try another query".into())), cx);
        super::set_empty_message(&table, "No matches", cx);
        assert_eq!(
            table.read(cx).empty,
            ("No matches".into(), Some("Try another query".into()))
        );
    });
}

#[test]
fn viewport_and_row_density_can_return_to_the_defaults() {
    use super::{RowDensity, Viewport, ViewportMode, set_compact, set_density, set_fit, set_viewport};
    let app = crate::tests::themed_app();
    app.update(|cx| {
        let table = new::<u8>(vec![], ("Empty", None), cx);
        set_rows(&table, vec![1, 2], cx);
        let original = table.read(cx).content_height(cx);
        set_compact(&table, cx);
        assert!(table.read(cx).content_height(cx) < original);
        set_density(&table, RowDensity::Regular, cx);
        assert_eq!(table.read(cx).content_height(cx), original);
        set_fit(&table, cx);
        assert!(matches!(table.read(cx).viewport, Viewport::Fit(_)));
        set_viewport(&table, ViewportMode::Embedded, cx);
        assert!(matches!(table.read(cx).viewport, Viewport::Embedded));
    });
}

#[test]
fn column_widths_and_minimum_heights_follow_the_current_theme() {
    use super::{Column, set_column_width, set_compact};
    use gpui::{IntoElement, div, px};
    use treen_theme::{ActiveTheme as _, ThemeConfig};

    let app = crate::tests::themed_app();
    app.update(|cx| {
        let render = |_: &u8, _: &mut gpui::App| div().into_any_element();
        let table = new(
            vec![
                Column::new("Name", px(90.5), render).sortable(),
                Column::new("", 40., render),
            ],
            ("Empty", None),
            cx,
        );
        table.update(cx, |t, _| t.room = px(200.));
        set_rows(&table, vec![1, 2], cx);
        assert_eq!(table.read(cx).content_height(cx), px(140.));
        assert_eq!(table.read(cx).min_width(cx.theme()), px(156.5));
        set_column_width(&table, 0, px(120.5), cx);
        let mut cfg = ThemeConfig::default();
        cfg.tokens.metrics.table_row_height = px(58.);
        cfg.tokens.metrics.table_compact_row_height = px(42.);
        cfg.tokens.metrics.table_header_height = px(48.);
        cfg.tokens.control.xs.height = px(40.);
        cfg.resolve().unwrap().install(cx);
        assert_eq!(table.read(cx).min_width(cx.theme()), px(202.5));
        assert_eq!(
            table.read(cx).content_height(cx),
            px(164.) + super::scrollbar::HORIZONTAL_ROOM
        );
        set_compact(&table, cx);
        set_column_width(&table, 0, 90., cx);
        assert_eq!(table.read(cx).content_height(cx), px(132.));
        let mut cfg = ThemeConfig::default();
        cfg.tokens.control.sm.height = px(48.);
        cfg.tokens.control.xs.height = px(44.);
        cfg.resolve().unwrap().install(cx);
        assert_eq!(table.read(cx).content_height(cx), px(52. + 56. * 2.));
    });
}

#[test]
fn totals_only_render_eligible_cells_with_visible_data() {
    use super::{Column, set_loading, set_total_row};
    use gpui::{IntoElement, div};
    use std::{cell::RefCell, rc::Rc};

    let rendered = Rc::new(RefCell::new(Vec::new()));
    let column = |name: &'static str| {
        let rendered = rendered.clone();
        Column::new(name, px(90.), move |&value: &u32, _| {
            rendered.borrow_mut().push((name, value));
            div().into_any_element()
        })
    };
    let app = crate::tests::themed_app();
    let columns = vec![column("Name"), column("Quantity"), column("Action").no_total()];
    let window = app.update(|cx| {
        cx.open_window(gpui::WindowOptions::default(), move |_, cx| {
            new(columns, ("Empty", None), cx)
        })
    });
    let window = app.foreground_executor().block_test(window).unwrap();
    let table = app.update(|cx| window.root(cx).unwrap());
    let mut cx = gpui::VisualTestContext::from_window(window.into(), &app);
    cx.update(|window, cx| {
        let mut draw = |cx: &mut gpui::App| {
            rendered.borrow_mut().clear();
            window.refresh();
            window.draw(cx).clear(cx);
            rendered.take()
        };
        set_total_row(&table, Some(("Total".into(), 12)), cx);
        assert!(draw(cx).is_empty());
        set_rows(&table, vec![3], cx);
        assert_eq!(
            draw(cx),
            [("Name", 3), ("Quantity", 3), ("Action", 3), ("Quantity", 12)]
        );
        set_loading(&table, true, cx);
        assert!(draw(cx).is_empty());
        set_total_row(&table, None, cx);
        set_loading(&table, false, cx);
        assert_eq!(draw(cx), [("Name", 3), ("Quantity", 3), ("Action", 3)]);
    });
}
