use super::super::{self as table, Column, DataTable, ViewportMode};
use crate::{
    Button,
    tests::{accessibility_nodes, press, themed_app},
};
use gpui::{App, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, point, px};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use treen_base::test_support::key_down;

struct Host {
    table: Entity<DataTable<usize>>,
    width: f32,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(self.width)).h(px(240.)).child(self.table.clone())
    }
}

fn draw(window: &mut Window, cx: &mut App) {
    window.refresh();
    window.draw(cx).clear(cx);
}

#[test]
fn a_wide_table_builds_visible_and_pinned_columns_on_the_first_frame_and_resize() {
    for mode in [ViewportMode::Embedded, ViewportMode::Fit, ViewportMode::Paged] {
        let mut app = themed_app();
        let seen = Rc::new(RefCell::new(Vec::new()));
        let (host, cx) = app.add_window_view(|_, cx| {
            let columns = (0..30)
                .map(|ix| {
                    let seen = seen.clone();
                    let column = Column::new(format!("Col {ix}"), 100., move |row: &usize, _| {
                        seen.borrow_mut().push((*row, ix));
                        div().into_any_element()
                    });
                    if ix == 29 { column.pinned() } else { column }
                })
                .collect();
            let table = table::new(columns, ("No rows", None), cx);
            table::set_viewport(&table, mode, cx);
            table::set_rows(&table, vec![0], cx);
            table::set_total_row(&table, Some(("Total".into(), 1)), cx);
            Host { table, width: 450. }
        });
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            let table = host.read(cx).table.clone();
            let x = table.read(cx).x.clone();
            let check = |w: &mut Window, cx: &mut App, expected: &[usize]| {
                seen.borrow_mut().clear();
                draw(w, cx);
                for row in [0, 1] {
                    let mut actual: Vec<_> = seen
                        .borrow()
                        .iter()
                        .filter(|(r, _)| *r == row)
                        .map(|(_, i)| *i)
                        .collect();
                    actual.sort_unstable();
                    actual.dedup();
                    // The first cell of a total displays its label.
                    let expected = if row == 1 { &expected[1..] } else { expected };
                    assert_eq!(actual, expected, "{mode:?} row {row}");
                }
                let nodes = accessibility_nodes(w);
                let aria = nodes.values().map(|node| &node["aria"]).collect::<Vec<_>>();
                assert!(aria.iter().any(|a| a["role"] == "Table" && a["column_count"] == 30));
                for role in ["ColumnHeader", "Cell"] {
                    assert!(
                        aria.iter()
                            .any(|a| a["role"] == role && a["column_index"] == expected[1]),
                        "{role}"
                    );
                    assert!(aria.iter().any(|a| a["role"] == role && a["column_index"] == 29));
                }
            };
            table.update(cx, |t, _| t.room = px(0.));
            check(w, cx, &[0, 1, 2, 3, 29]);
            let max = x.max_offset().x;
            assert_eq!(max, px(3000.) - table.read(cx).room);
            x.set_offset(point(-max, px(0.)));
            check(w, cx, &[0, 26, 27, 28, 29]);
            assert_eq!(x.offset().x, -max);
            host.update(cx, |h, cx| {
                h.width = 750.;
                cx.notify()
            });
            check(w, cx, &[0, 23, 24, 25, 26, 27, 28, 29]);
            assert_eq!(x.offset().x, px(300.) - max);
            table::set_column_width(&table, 10, 150., cx);
            check(w, cx, &[0, 23, 24, 25, 26, 27, 28, 29]);
            assert_eq!(x.max_offset().x, max - px(250.));
        });
    }
}

#[test]
fn replacing_page_rows_keeps_keyboard_focus_on_the_sort_header() {
    let mut app = themed_app();
    let hits = Rc::new(Cell::new(0));
    let (_, cx) = app.add_window_view(|_, cx| {
        let column = Column::new("Value", 120., |_: &usize, _| div().into_any_element()).sortable();
        let table = table::new(vec![column], ("No rows", None), cx);
        table::set_viewport(&table, ViewportMode::Paged, cx);
        table::set_rows(&table, vec![0], cx);
        let count = hits.clone();
        table::on_sort(&table, cx, move |host: &mut Host, _, cx| {
            count.set(count.get() + 1);
            table::set_rows(&host.table, vec![count.get()], cx);
        });
        Host { table, width: 320. }
    });
    cx.update(|w, cx| {
        draw(w, cx);
        w.focus_next(cx);
        draw(w, cx);
    });
    press(cx, "enter");
    assert_eq!(hits.get(), 1);
    cx.update(draw);
    press(cx, "enter");
    assert_eq!(hits.get(), 2);
}

#[test]
fn scrolling_preserves_a_pending_cell_or_sort_button_activation() {
    for (header, resize) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut app = themed_app();
        let hits = Rc::new(Cell::new(0));
        let (host, cx) = app.add_window_view(|_, cx| {
            let columns = (0..8)
                .map(|ix| {
                    let hits = hits.clone();
                    let column = Column::new(format!("Col {ix}"), 100., move |_: &usize, _| {
                        if !header && ix == 2 {
                            let hits = hits.clone();
                            return Button::new("go")
                                .label("Go")
                                .on_click(move |_, _, _| hits.set(hits.get() + 1))
                                .into_any_element();
                        }
                        div().into_any_element()
                    });
                    if header && ix == 2 { column.sortable() } else { column }
                })
                .collect();
            let table = table::new(columns, ("No rows", None), cx);
            table::set_fit(&table, cx);
            table::set_rows(&table, vec![0], cx);
            let counter = hits.clone();
            table::on_sort(&table, cx, move |_, ix, _| {
                assert_eq!(ix, 2);
                counter.set(counter.get() + 1)
            });
            Host {
                table,
                width: if resize { 750. } else { 450. },
            }
        });
        let x = cx.update(|w, cx| {
            draw(w, cx);
            w.focus_next(cx);
            draw(w, cx);
            assert!(w.focused(cx).is_some());
            host.read(cx).table.read(cx).x.clone()
        });
        let keystroke = key_down(cx, "space");
        cx.update(|w, cx| {
            if resize {
                // Start with a single partially hidden column, then clip the active control.
                host.update(cx, |host, cx| {
                    host.width = 180.;
                    cx.notify();
                });
            } else {
                x.set_offset(point(-x.max_offset().x, px(0.)));
            }
            draw(w, cx);
            assert!(w.focused(cx).unwrap().is_rendered(w));
        });
        cx.simulate_event(gpui::KeyUpEvent { keystroke });
        press(cx, "enter");
        assert_eq!(hits.get(), 2, "header {header}");
        assert_eq!(x.offset().x, if resize { px(0.) } else { -x.max_offset().x });
    }
}

#[test]
fn partial_columns_survive_fractional_offsets_and_variable_widths() {
    use super::ColumnLayout;
    let layout = |left| {
        ColumnLayout::new(
            [32., 118., 120.5, 64., 84.5, 200., 80.].map(px),
            px(370.),
            1,
            true,
            px(left),
        )
    };
    // The scrolling strip spans x = 150..290, between both pinned regions.
    let columns = layout(120.25);
    assert_eq!(columns.middle, 2..6);
    assert_eq!(columns.visible, 2..5);
    assert_eq!(columns.width(2..3), px(120.5));
    assert_eq!(columns.width(5..6), px(200.));
    assert_eq!(layout(121.).visible, 3..5);
    // Empty space outside the actual range cannot survive a resize.
    let last = layout(1000.);
    assert_eq!(last.visible, 5..6);
    assert_eq!(last.width(2..5), px(269.));
}

#[test]
fn scrolling_keeps_header_and_data_aligned_without_building_a_hidden_table() {
    use gpui::InteractiveElement as _;

    let mut app = themed_app();
    let calls = Rc::new(Cell::new(0));
    let (host, cx) = app.add_window_view(|_, cx| {
        let cols = (0..20)
            .map(|ix| {
                let calls = calls.clone();
                let col = Column::new(
                    format!("Field {ix}"),
                    if ix == 3 { 150. } else { 100. },
                    move |_: &usize, _| {
                        calls.set(calls.get() + 1);
                        div()
                            .size(px(8.))
                            .debug_selector(move || format!("body-{ix}"))
                            .into_any_element()
                    },
                );
                col.head(move |_| {
                    div()
                        .size(px(8.))
                        .debug_selector(move || format!("head-{ix}"))
                        .into_any_element()
                })
            })
            .collect();
        let table = table::new(cols, ("Empty", None), cx);
        table::set_fit(&table, cx);
        table::set_rows(&table, vec![0], cx);
        Host { table, width: 0. }
    });
    cx.update(|w, cx| {
        draw(w, cx);
        assert_eq!(calls.get(), 0);
        host.update(cx, |h, cx| {
            h.width = 450.;
            cx.notify();
        });
        draw(w, cx);
        let x = host.read(cx).table.read(cx).x.clone();
        assert_eq!(x.max_offset().x, px(1600.));
        x.set_offset(point(px(-600.), px(0.)));
        draw(w, cx);
    });
    let header = cx.debug_bounds("head-8").unwrap();
    let body = cx.debug_bounds("body-8").unwrap();
    assert_eq!(header.left(), body.left());
    assert_eq!(body.left() - cx.debug_bounds("body-0").unwrap().left(), px(250.));
    assert!(cx.debug_bounds("body-3").is_none());
    cx.update(|w, cx| {
        let table = host.read(cx).table.clone();
        let x = table.read(cx).x.clone();
        table::set_column_width(&table, 3, 8., cx);
        draw(w, cx);
        let extent = x.max_offset().x;
        assert_eq!(extent, px(1458.));
        x.set_offset(point(px(0.), px(0.)));
        draw(w, cx);
        assert_eq!(x.max_offset().x, extent);
    });
}

#[test]
fn a_single_hidden_column_keeps_its_cell_instead_of_a_spacer() {
    let layout = |room, offset| super::ColumnLayout::new([px(80.); 8], px(room), 0, false, px(offset));
    for offset in [0., 90., 150.] {
        let columns = layout(490., offset);
        assert!(columns.overflow);
        assert_eq!(columns.visible, columns.middle);
    }
    assert_eq!(layout(480., 0.).visible, 1..6);
    assert_eq!(layout(480., 160.).visible, 3..8);
}

#[test]
fn changing_accessibility_keeps_identical_control_ids_scoped_by_column() {
    for mode in [ViewportMode::Embedded, ViewportMode::Fit, ViewportMode::Paged] {
        let mut app = themed_app();
        let hits = Rc::new(RefCell::new(Vec::new()));
        let (host, cx) = app.add_window_view(|_, cx| {
            let cols = (0..20)
                .map(|ix| {
                    let hits = hits.clone();
                    Column::new(format!("C{ix}"), 100., move |_: &usize, _| {
                        let hits = hits.clone();
                        Button::new("open")
                            .label("Open")
                            .on_click(move |_, _, _| hits.borrow_mut().push(ix))
                            .into_any_element()
                    })
                })
                .collect();
            let table = table::new(cols, ("Empty", None), cx);
            table::set_viewport(&table, mode, cx);
            table::set_rows(&table, vec![0], cx);
            Host { table, width: 450. }
        });
        cx.update(|w, cx| {
            draw(w, cx);
            assert!(!w.is_a11y_active());
            w.focus_next(cx);
        });
        press(cx, "enter");
        cx.update(|w, cx| w.focus_next(cx));
        press(cx, "enter");
        assert_eq!(*hits.borrow(), [0, 1], "{mode:?}");
        let keystroke = key_down(cx, "space");
        cx.simulate_accessibility_activation();
        cx.update(|w, cx| {
            draw(w, cx);
            assert!(w.is_a11y_active());
            let x = host.read(cx).table.read(cx).x.clone();
            x.set_offset(point(-x.max_offset().x, px(0.)));
            draw(w, cx);
            assert!(w.focused(cx).is_some_and(|handle| handle.is_rendered(w)));
        });
        cx.simulate_event(gpui::KeyUpEvent { keystroke });
        assert_eq!(*hits.borrow(), [0, 1, 1], "{mode:?}");
    }
}

#[test]
fn a_control_can_gain_focus_and_scroll_out_before_the_next_draw() {
    let mut app = themed_app();
    let hits = Rc::new(Cell::new(0));
    let built = Rc::new(RefCell::new(Vec::new()));
    let (host, cx) = app.add_window_view(|_, cx| {
        let cols = (0..40)
            .map(|ix| {
                let hits = hits.clone();
                let built = built.clone();
                Column::new(format!("C{ix}"), 100., move |row: &usize, _| {
                    built.borrow_mut().push((*row, ix));
                    if *row == 0 && ix == 2 {
                        let hits = hits.clone();
                        Button::new("edit")
                            .label("Edit")
                            .on_click(move |_, _, _| hits.set(hits.get() + 1))
                            .into_any_element()
                    } else {
                        div().into_any_element()
                    }
                })
            })
            .collect();
        let table = table::new(cols, ("Empty", None), cx);
        table::set_fit(&table, cx);
        table::set_rows(&table, vec![0, 1], cx);
        Host { table, width: 450. }
    });
    cx.update(|w, cx| {
        built.borrow_mut().clear();
        draw(w, cx);
        // Both GPUI measurements of the uniform row should skip the cell renderers.
        assert_eq!(built.borrow().len(), 10);
        let x = host.read(cx).table.read(cx).x.clone();
        w.focus_next(cx);
        x.set_offset(point(-x.max_offset().x, px(0.)));
        draw(w, cx);
        assert!(!built.borrow().iter().any(|&(_, ix)| (5..36).contains(&ix)));
        built.borrow_mut().clear();
        draw(w, cx);
        assert!(w.focused(cx).is_some_and(|handle| handle.is_rendered(w)));
        assert!(built.borrow().contains(&(0, 2)));
        assert!(!built.borrow().contains(&(1, 2)));
    });
    press(cx, "enter");
    assert_eq!(hits.get(), 1);
}

#[test]
fn focus_ranges_merge_overlaps_and_clip_to_the_current_scrollable_area() {
    let ranges = |previous| {
        let mut layout = super::ColumnLayout::new([px(100.); 20], px(500.), 0, true, px(800.));
        assert_eq!(layout.visible, 9..12);
        layout.retain(previous);
        layout.ranges().collect::<Vec<_>>()
    };
    assert_eq!(ranges(0..4), [1..4, 9..12]);
    assert_eq!(ranges(16..21), [9..12, 16..19]);
    assert_eq!(ranges(8..10), vec![8..12]);
    assert_eq!(ranges(12..16), vec![9..16]);
    assert_eq!(ranges(22..24), vec![9..12]);
}

#[test]
fn measuring_a_uniform_table_never_calls_renderers_for_the_first_offscreen_row() {
    let mut app = themed_app();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let (host, cx) = app.add_window_view(|_, cx| {
        let seen = seen.clone();
        let col = Column::new("Row", 100., move |row: &usize, _| {
            seen.borrow_mut().push(*row);
            div().into_any_element()
        });
        let table = table::new(vec![col], ("Empty", None), cx);
        table::set_fit(&table, cx);
        table::set_rows(&table, (0..10_000).collect(), cx);
        Host { table, width: 450. }
    });
    cx.update(|w, cx| {
        draw(w, cx);
        let table = host.read(cx).table.clone();
        let table::Viewport::Fit(list) = &table.read(cx).viewport else {
            unreachable!()
        };
        list.scroll_to_bottom();
        seen.borrow_mut().clear();
        draw(w, cx);
        let rows = seen.borrow();
        assert_eq!(rows.last(), Some(&9999));
        assert!(rows.windows(2).all(|pair| pair[0] + 1 == pair[1]));
        assert!(!rows.contains(&0));
    });
}
