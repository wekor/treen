use super::*;
use crate::chart::{ChartData, ChartLayer, ChartSeries, ChartViewport, LayerChart};
use gpui::{ElementId, MouseButton, ScrollDelta, ScrollEvent};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

#[test]
fn series_and_selection_keep_their_ids_when_both_axes_change_order() {
    let mut app = themed_app();
    let flipped = Rc::new(Cell::new(false));
    let flag = flipped.clone();
    let changes = Rc::new(RefCell::new(Vec::new()));
    let events = changes.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let reversed = flag.get();
            let rows = if reversed { [2, 1] } else { [1, 2] };
            let events = events.clone();
            let chart = BarChart::new("identity", rows)
                .row_id(|v| *v)
                .label(|v| format!("Row {v}"))
                .selected_id(2)
                .on_legend_toggle(move |id, visible, _, _| events.borrow_mut().push((id.clone(), visible)))
                .w(px(400.))
                .h(px(220.));
            if reversed {
                chart
                    .series_with_style(ChartSeries::new("Valeur").id("b"), |v| v * 20)
                    .series_with_style(ChartSeries::new("Valeur").id("a"), |v| v * 10)
            } else {
                chart
                    .series_with_style(ChartSeries::new("Value").id("a"), |v| v * 10)
                    .series_with_style(ChartSeries::new("Value").id("b"), |v| v * 20)
            }
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    let label = cx.update(|w, cx| {
        quads(cx.theme().chart_1, w)
            .into_iter()
            .find(|r| r.size.width <= px(10.))
            .unwrap()
            .center()
    });
    cx.simulate_click(label, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(*changes.borrow(), [(ElementId::from("a"), false)]);
    flipped.set(true);
    cx.update(redraw);
    assert_eq!(datum(cx).as_deref(), Some("Row 2: Valeur 40"));
    cx.update(|w, cx| {
        assert!(quads(cx.theme().chart_2, w).iter().any(|r| r.size.width > px(10.)));
        assert!(quads(cx.theme().chart_1, w).iter().all(|r| r.size.width <= px(10.)));
    });
    press(cx, "space");
    cx.run_until_parked();
    assert_eq!(changes.borrow().last(), Some(&(ElementId::from("a"), true)));
}

#[test]
fn controlled_slice_legend_uses_original_row_keys_before_removing_empty_slices() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            SegmentedBar::new("ids", [("empty", 0), ("a", 1), ("b", 2)])
                .row_id(|r| r.0)
                .label(|_| "Part")
                .value(|r| r.1)
                .hidden_series_ids(["a"])
                .selected_id("b")
                .legend(false)
                .w(px(250.))
                .h(px(18.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    let description = datum(cx).unwrap();
    assert!(description.contains("100%"), "{description}");
}

#[test]
fn independent_timelines_keep_sparse_paths_separate_and_return_original_points() {
    let mut app = themed_app();
    let events = Rc::new(RefCell::new(Vec::new()));
    let record = events.clone();
    let (_, cx) = app.add_window_view(move |_, cx| {
        let slow = ChartData::new([(1, 10), (5, 20)], cx);
        let fast = ChartData::new([(1, 10), (2, 30), (3, 50), (5, 20)], cx);
        let markers = ChartData::new([(2, 65), (2, 85)], cx);
        Example(move || {
            let out = record.clone();
            LayerChart::new("layers")
                .layer(ChartLayer::area("Area", &slow))
                .layer(ChartLayer::bars(ChartSeries::new("Bars").id("b"), &slow))
                .layer(ChartLayer::line("Fast", &fast))
                .layer(ChartLayer::scatter(ChartSeries::new("Dot").id("s"), &markers).secondary())
                .x_domain(0, 6)
                .y_domain(0, 100)
                .secondary_domain(0, 100)
                .secondary_format(|v| format!("{v}%"))
                .on_point_activate(move |p, _, _| out.borrow_mut().push(p.clone()))
                .grid(false)
                .legend(false)
                .w(px(450.))
                .h(px(220.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    let (dots, bars) = cx.update(|w, cx| (quads(cx.theme().chart_4, w), quads(cx.theme().chart_2, w)));
    assert_eq!(dots.len(), 2);
    assert_eq!(bars.len(), 2);
    cx.simulate_click(bars[0].center(), Modifiers::default());
    cx.simulate_click(dots[1].center(), Modifiers::default());
    let got = events.borrow();
    assert_eq!(got.len(), 2);
    assert_eq!(got[0].series_id, Some("b".into()));
    assert_eq!(got[1].series_id, Some("s".into()));
    assert_eq!((got[1].x, got[1].occurrence), (2., 1));
    drop(got);
    cx.update(|w, cx| w.blur(cx));
    focus_chart(cx);
    press(cx, "home");
    assert_eq!(datum(cx).as_deref(), Some("1: Area 10, Bars 10, Fast 10"));
    press(cx, "right");
    assert_eq!(datum(cx).as_deref(), Some("2: Fast 30, Dot 65%"));
    press(cx, "right");
    assert_eq!(datum(cx).as_deref(), Some("2: Dot 85%"));
    press(cx, "enter");
    assert_eq!(events.borrow().last().unwrap().x, 2.);
}

#[test]
fn a_batched_append_invalidates_only_the_subscribed_cached_panel() {
    let mut app = themed_app();
    let counts = Rc::new([Cell::new(0usize), Cell::new(0)]);
    let record = counts.clone();
    let data = app.update(|cx| ChartData::bounded(4, [(0, 1), (1, 2)], cx));
    let first = data.clone();
    let (_, cx) = app.add_window_view(move |_, cx| {
        let second = ChartData::new([(0, 9)], cx);
        let views = [first, second]
            .into_iter()
            .enumerate()
            .map(|(i, source)| {
                let counts = record.clone();
                ChartView::new(
                    source,
                    move |source, _| {
                        counts[i].set(counts[i].get() + 1);
                        LayerChart::new(("panel", i))
                            .layer(ChartLayer::bars("V", source))
                            .size_full()
                            .into_any_element()
                    },
                    cx,
                )
                .w(px(240.))
                .h(px(160.))
            })
            .collect::<Vec<_>>();
        Example(move || div().flex().children(views.clone()))
    });
    cx.update(redraw);
    cx.run_until_parked();
    let before = counts.each_ref().map(Cell::get);
    cx.update(|_, cx| data.extend([(2, 3), (3, 4), (4, 5)], cx));
    cx.run_until_parked();
    assert_eq!(counts.each_ref().map(Cell::get), [before[0] + 1, before[1]]);
    cx.update(|_, cx| {
        assert_eq!(data.len(cx), 4);
        assert_eq!(data.point(0, cx), Some((1., 2.)));
        assert_eq!(data.nearest(3.7, cx), Some((4., 5.)));
        data.replace([(5, 9), (1, 2)], cx);
        assert_eq!(data.point(0, cx), Some((1., 2.)));
    });
}

#[test]
fn viewport_routes_wheel_drag_brush_and_keyboard_and_shares_data_coordinates() {
    let mut app = themed_app();
    let v = app.update(|cx| ChartViewport::new(0., 100., cx));
    let view = v.clone();
    let clicks = Rc::new(Cell::new(0));
    let out = clicks.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let out = out.clone();
            div()
                .flex()
                .flex_col()
                .child(
                    LineChart::new("a", 0..=100)
                        .x_value(|v| *v)
                        .series("A", |v| *v)
                        .viewport(&view)
                        .x_axis(false)
                        .y_axis(false)
                        .grid(false)
                        .on_activate(move |_, _, _| out.set(out.get() + 1))
                        .w(px(408.))
                        .h(px(120.)),
                )
                .child(
                    BarChart::new("b", [25, 50, 75])
                        .x_value(|v| *v)
                        .series("B", |v| *v)
                        .viewport(&view)
                        .x_axis(false)
                        .y_axis(false)
                        .grid(false)
                        .w(px(240.))
                        .h(px(100.)),
                )
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    let at = |x: f32| point(px(24. + x), px(70.));
    cx.simulate_mouse_move(at(100.), None, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(cx.update(|_, cx| v.cursor(cx)), Some(25.));
    cx.update(|w, cx| {
        let guides = quads(cx.theme().muted_foreground, w);
        assert!(
            guides
                .iter()
                .any(|r| r.top() >= px(130.) && (r.left() - px(80.)).abs() < px(1.1)),
            "{guides:?}"
        );
    });
    let wheel = |control| ScrollEvent {
        position: at(100.),
        delta: ScrollDelta::Pixels(point(px(0.), px(70.))),
        modifiers: Modifiers {
            control,
            ..Default::default()
        },
        ..Default::default()
    };
    cx.simulate_event(wheel(false));
    assert_eq!(cx.update(|_, cx| v.range(cx)), (0., 100.));
    cx.simulate_event(wheel(true));
    cx.run_until_parked();
    let (a, b) = cx.update(|_, cx| v.range(cx));
    assert!(a > 0. && b < 100. && (a + (b - a) / 4. - 25.).abs() < 0.1, "{a} {b}");
    let drag = |cx: &mut VisualTestContext, start: f32, end: f32, shift| {
        let mods = Modifiers {
            shift,
            ..Default::default()
        };
        cx.simulate_mouse_down(at(start), MouseButton::Left, mods);
        cx.simulate_mouse_move(at(end), MouseButton::Left, mods);
        cx.simulate_mouse_up(at(end), MouseButton::Left, mods);
        cx.run_until_parked();
    };
    drag(cx, 200., 100., false);
    let shifted = cx.update(|_, cx| v.range(cx));
    assert!(shifted.0 > a && shifted.1 > b);
    drag(cx, 300., 100., true);
    let (lo, hi) = cx.update(|_, cx| v.selection(cx).unwrap());
    assert!((hi - lo - (b - a) * 0.5).abs() < 0.1);
    assert_eq!(cx.update(|_, cx| v.range(cx)), shifted);
    assert_eq!(clicks.get(), 0);
    cx.simulate_click(at(100.), Modifiers::default());
    assert_eq!(clicks.get(), 1);
    press(cx, "0");
    assert_eq!(cx.update(|_, cx| v.range(cx)), (0., 100.));
    assert_eq!(cx.update(|_, cx| v.selection(cx)), None);
    press(cx, "home");
    assert_eq!(cx.update(|_, cx| v.cursor(cx)), Some(0.));
    press(cx, "end");
    assert_eq!(cx.update(|_, cx| v.cursor(cx)), Some(100.));
    press(cx, "escape");
    assert_eq!(cx.update(|_, cx| v.cursor(cx)), None);
}

#[test]
fn a_hidden_axis_formats_only_the_active_point_and_dense_ticks_keep_the_full_value() {
    let mut app = themed_app();
    let reads = Rc::new(Cell::new(0));
    let count = reads.clone();
    let axis = Rc::new(Cell::new(false));
    let enabled = axis.clone();
    let (_, cx) = app.add_window_view(move |_, cx| {
        let data = ChartData::new((0..2000).map(|i| (i, 1 + (i % 3))), cx);
        Example(move || {
            let counter = count.clone();
            LayerChart::new("dense")
                .layer(ChartLayer::line("Value", &data))
                .x_axis(enabled.get())
                .x_tick_format(move |x| {
                    counter.set(counter.get() + 1);
                    format!("T{x}")
                })
                .w(px(400.))
                .h(px(180.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    reads.set(0);
    cx.update(redraw);
    assert_eq!(reads.get(), 0);
    press(cx, "home");
    press(cx, "right");
    assert_eq!(datum(cx).as_deref(), Some("T1: Value 2"));
    axis.set(true);
    reads.set(0);
    cx.update(redraw);
    assert!(reads.get() <= 65);
    assert_eq!(datum(cx).as_deref(), Some("T1: Value 2"));
}

#[test]
fn windowed_layers_restore_full_resolution_and_filter_activation_by_visible_marks() {
    let mut app = themed_app();
    let viewport = app.update(|cx| ChartViewport::new(0., 9999., cx));
    let linked = viewport.clone();
    let (_, cx) = app.add_window_view(move |_, cx| {
        let data = ChartData::new((0..10000).map(|i| (i, 1 + i % 61)), cx);
        Example(move || {
            LayerChart::new("range")
                .layer(ChartLayer::scatter("V", &data).sample_buckets(3))
                .viewport(&linked)
                .grid(false)
                .x_axis(false)
                .y_axis(false)
                .w(px(480.))
                .h(px(204.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    assert!(cx.update(|w, cx| quads(cx.theme().chart_1, w).len()) <= 8);
    cx.update(|_, cx| viewport.set_range(100., 104., cx));
    cx.run_until_parked();
    let dots = cx.update(|w, cx| quads(cx.theme().chart_1, w));
    assert_eq!(dots.len(), 5);
    cx.simulate_mouse_move(point(dots[1].center().x, px(194.)), None, Modifiers::default());
    assert_eq!(datum(cx), None);
    cx.simulate_mouse_move(dots[1].center(), None, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(datum(cx).as_deref(), Some("101: V 41"));
}

#[test]
fn sparse_secondary_bars_and_area_align_with_linear_reference_ticks() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, cx| {
        let daily = ChartData::new([(1, 1), (2, 3), (3, 4), (4, 9)], cx);
        let partial = ChartData::new([(1, 10), (4, 40)], cx);
        Example(move || {
            LayerChart::new("dual")
                .layer(ChartLayer::area("Base", &daily))
                .layer(ChartLayer::bars("Counts", &partial).secondary())
                .layer(ChartLayer::area("Trend", &partial).secondary())
                .secondary_domain(0, 100)
                .y_domain(0, 10)
                .x_domain(0, 5)
                .secondary_format(|v| format!("{v}%"))
                .selected(Some(3))
                .legend(false)
                .w(px(400.))
                .h(px(214.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    // Exclude the tooltip swatch.
    let bars = cx.update(|w, cx| {
        quads(cx.theme().chart_2, w)
            .into_iter()
            .filter(|b| b.size.width > px(10.))
            .collect::<Vec<_>>()
    });
    assert_eq!(bars.len(), 2);
    assert!((bars[1].size.height - bars[0].size.height * 4.).abs() < px(3.));
    assert_eq!(datum(cx).as_deref(), Some("4: Base 9, Counts 40%, Trend 40%"));
}

#[test]
fn viewport_can_zoom_out_of_an_unsampled_interval_with_the_keyboard_or_wheel() {
    let mut app = themed_app();
    let viewport = app.update(|cx| ChartViewport::new(0., 100., cx));
    let linked = viewport.clone();
    let (_, cx) = app.add_window_view(move |_, cx| {
        let data = ChartData::new([(0, 1), (100, 2)], cx);
        Example(move || {
            LayerChart::new("gap")
                .layer(ChartLayer::scatter("Samples", &data))
                .viewport(&linked)
                .status(crate::ChartStatus::Auto)
                .w(px(420.))
                .h(px(200.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    let gap = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| viewport.set_range(40., 60., cx));
        cx.run_until_parked();
        assert_eq!(datum(cx), None);
    };
    gap(cx);
    press(cx, "0");
    assert_eq!(cx.update(|_, cx| viewport.range(cx)), (0., 100.));
    press(cx, "home");
    assert_eq!(datum(cx).as_deref(), Some("0: Samples 1"));
    gap(cx);
    cx.simulate_event(ScrollEvent {
        position: point(px(200.), px(100.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-200.))),
        modifiers: Modifiers {
            control: true,
            ..Default::default()
        },
        ..Default::default()
    });
    cx.run_until_parked();
    assert_eq!(cx.update(|_, cx| viewport.range(cx)), (0., 100.));
}

#[test]
fn linked_guides_repaint_without_rebuilding_unaffected_panels() {
    let mut app = themed_app();
    let counters = Rc::new([Cell::new(0usize), Cell::new(0usize)]);
    let view = app.update(|cx| ChartViewport::new(0., 100., cx));
    let shared = view.clone();
    let builds = counters.clone();
    let (_, cx) = app.add_window_view(move |_, cx| {
        let data = ChartData::new((0..=100).map(|i| (i, i)), cx);
        let panels = (0..2)
            .map(|i| {
                let record = builds.clone();
                let shared = shared.clone();
                ChartView::new(
                    data.clone(),
                    move |source, _| {
                        record[i].set(record[i].get() + 1);
                        LayerChart::new(("guide", i))
                            .layer(ChartLayer::line("v", source))
                            .viewport(&shared)
                            .grid(false)
                            .x_axis(false)
                            .y_axis(false)
                            .size_full()
                            .into_any_element()
                    },
                    cx,
                )
                .w(px(300.))
                .h(px(160.))
            })
            .collect::<Vec<_>>();
        Example(move || div().flex().children(panels.clone()))
    });
    cx.update(redraw);
    cx.run_until_parked();
    let counts = || counters.each_ref().map(Cell::get);
    let start = counts();
    cx.simulate_mouse_move(point(px(110.), px(76.)), None, Modifiers::default());
    cx.run_until_parked();
    assert!(cx.update(|_, cx| view.cursor(cx)).is_some());
    assert_eq!(counts()[1], start[1]);
    let first = cx.update(|_, cx| view.cursor(cx)).unwrap();
    let over = counts();
    cx.simulate_mouse_move(point(px(155.), px(76.)), None, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(counts(), over);
    let second = cx.update(|_, cx| view.cursor(cx)).unwrap();
    assert!(second > first, "{first} -> {second}");
    cx.update(|_, cx| view.set_selection(Some((20., 50.)), cx));
    cx.run_until_parked();
    assert_eq!(counts(), over);
    assert_eq!(cx.update(|w, cx| quads(cx.theme().chart_1.opacity(0.16), w).len()), 2);
    cx.update(|_, cx| view.set_range(10., 75., cx));
    cx.run_until_parked();
    assert!(counts()[0] > over[0] && counts()[1] > over[1]);
    cx.update(|_, cx| view.set_selection(None, cx));
    cx.run_until_parked();
    assert!(cx.update(|w, cx| quads(cx.theme().chart_1.opacity(0.16), w).is_empty()));
}

#[test]
fn scoped_actions_and_both_viewport_limits_apply_to_the_focused_chart() {
    use crate::ChartAction;
    let mut app = themed_app();
    let view = app.update(|cx| {
        let v = ChartViewport::new(0., 100., cx);
        v.set_min_span(20., cx);
        v.set_value_domain(Some((-50., 50.)), cx);
        v.set_min_value_span(10., cx);
        cx.bind_keys([gpui::KeyBinding::new(
            "ctrl-u",
            ChartAction::ZoomValuesIn,
            Some("TreenChartViewport"),
        )]);
        v
    });
    let shared = view.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            LineChart::auto([1, 2, 3])
                .series("x", |v| *v)
                .viewport(&shared)
                .w(px(400.))
                .h(px(200.))
        })
    });
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "ctrl-u");
    assert!(cx.update(|_, cx| view.ranges(cx).1.unwrap().1) < 50.);
    cx.update(|_, cx| {
        view.zoom(1e6, 0.5, cx);
        view.zoom_values(1e6, 0.5, cx);
        view.pan_values(500., cx);
        assert_eq!(view.ranges(cx), ((40., 60.), Some((40., 50.))));
        view.set_selection(Some((1., 31.)), cx);
    });
    cx.dispatch_action(ChartAction::ZoomSelection);
    assert_eq!(cx.update(|_, cx| view.range(cx)), (1., 31.));
    cx.dispatch_action(ChartAction::Reset);
    assert_eq!(cx.update(|_, cx| view.ranges(cx)), ((0., 100.), Some((-50., 50.))));
    assert_eq!(cx.update(|_, cx| view.selection(cx)), None);
}

#[test]
fn keyed_stream_preserves_source_ordinals_after_sampling_and_eviction() {
    let mut app = themed_app();
    let data = app.update(|cx| {
        let data = ChartData::bounded_keyed(128, (0..128usize).map(|i| (i, 7, if i == 78 { 95 } else { 10 })), cx);
        data.extend_keyed([(128usize, 8, 33), (129, 6, 5), (130, 9, 4)], cx);
        assert_eq!(data.point_id(0, cx), Some(&2usize.into()));
        assert_eq!(data.point_id(76, cx), Some(&78usize.into()));
        data
    });
    let source = data.clone();
    let hits = Rc::new(RefCell::new(Vec::new()));
    let events = hits.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let hits = events.clone();
            LayerChart::auto()
                .layer(ChartLayer::scatter(ChartSeries::new("Value").id("stable"), &source).sample_buckets(1))
                .x_domain(6, 10)
                .y_domain(0, 100)
                .y_axis(false)
                .x_axis(false)
                .grid(false)
                .tooltip_value(|_, row| {
                    assert_eq!(row.series_id, Some("stable".into()));
                    row.formatted = format!("key-{}", row.point_id.as_ref().unwrap()).into();
                    row.value_color = Some(gpui::red());
                })
                .on_point_activate(move |hit, _, _| hits.borrow_mut().push(hit.clone()))
                .w(px(460.))
                .h(px(230.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    let high = cx.update(|w, cx| {
        quads(cx.theme().chart_1, w)
            .into_iter()
            .min_by_key(|r| r.top())
            .unwrap()
            .center()
    });
    cx.simulate_mouse_move(high, None, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_click(high, Modifiers::default());
    let hit = hits.borrow()[0].clone();
    assert_eq!(hit.series_id, Some("stable".into()));
    assert_eq!(hit.point_id, Some(78usize.into()));
    assert_eq!(hit.occurrence, 76);
    assert!(datum(cx).unwrap().contains("key-78"));
    cx.update(|_, cx| {
        data.replace_keyed([("later", 20, 9), ("first", 12, 1)], cx);
        data.push(21, 3, cx);
        data.push_keyed("mid", 14, 2, cx);
        assert_eq!(data.point_id(1, cx), Some(&"mid".into()));
        assert_eq!(data.point_id(3, cx), None);
    });
}

#[test]
fn mixed_marks_keep_original_values_in_tooltips_and_stack_by_axis() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, cx| {
        let a = ChartData::keyed([("a", 1, 2), ("b", 2, 4)], cx);
        let b = ChartData::keyed([("extra", 2, 3)], cx);
        let high = ChartData::new([(2, 9)], cx);
        let low = ChartData::new([(2, 1)], cx);
        Example(move || {
            LayerChart::auto()
                .layer(ChartLayer::bars("A", &a).stacked())
                .layer(ChartLayer::bars("B", &b).stacked())
                .layer(ChartLayer::area("Area", &a).step().stacked())
                .layer(ChartLayer::area("Extra", &b).stacked())
                .layer(ChartLayer::candles("OHLC", &b, &high, &low, &a))
                .named_reference_line("Limit", 6, gpui::red())
                .reference_band("Zone", 7, 9, gpui::blue().opacity(0.1))
                .selected_id("extra")
                .legend(false)
                .tooltip_total("Total")
                .value_labels(true)
                .bar_gap(px(0.))
                .bar_radius(px(0.))
                .max_bar_width(px(24.))
                .bar_ratio(0.9)
                .y_domain(0, 10)
                .grid_dashed(true)
                .grid_columns(4)
                .y_axis_inside(true)
                .y_padding(px(2.), px(3.))
                .w(px(540.))
                .h(px(260.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    let description = datum(cx).unwrap();
    for text in [
        "A 4",
        "B 3",
        "Area 4",
        "Extra 3",
        "OHLC",
        "Total 18",
        "Limit 6",
        "Zone 7 – 9",
    ] {
        assert!(description.contains(text), "{description}");
    }
    cx.update(|w, cx| {
        let bars = |color| {
            quads(color, w)
                .into_iter()
                .filter(|r| r.size.width == px(24.))
                .collect::<Vec<_>>()
        };
        let a = bars(cx.theme().chart_1);
        let b = bars(cx.theme().chart_2);
        assert_eq!((a.len(), b.len()), (2, 1));
        assert_eq!(a[1].left(), b[0].left());
        assert!((a[1].top() - b[0].bottom()).abs() < px(1.));
    });
}

#[test]
fn custom_shape_shares_scaled_coordinates_hit_testing_and_keyboard_details() {
    struct Diamonds(Rc<Cell<usize>>);
    impl crate::Shape for Diamonds {
        fn paint(&self, plot: &mut crate::Plot<'_>, window: &mut Window, _: &mut App) {
            assert_eq!(plot.samples().len(), 2);
            assert_eq!(plot.source_index(0), Some(1));
            for i in 0..2 {
                let p = plot.point(i).unwrap();
                assert!((plot.x.invert(p.x) - plot.samples()[i].0).abs() < 1e-4);
                let builds = self.0.clone();
                plot.paint_path(i, plot.fill, window, move || {
                    builds.set(builds.get() + 1);
                    let mut path = gpui::PathBuilder::fill();
                    path.move_to(p - point(px(0.), px(6.)));
                    path.line_to(p + point(px(6.), px(0.)));
                    path.line_to(p + point(px(0.), px(6.)));
                    path.line_to(p - point(px(6.), px(0.)));
                    path.close();
                    path.build().ok()
                });
                plot.hit(i, p);
            }
        }
    }
    let mut app = themed_app();
    let builds = Rc::new(Cell::new(0));
    let trace = builds.clone();
    let events = Rc::new(RefCell::new(Vec::new()));
    let hits = events.clone();
    let (_, cx) = app.add_window_view(move |_, cx| {
        let data = ChartData::keyed([("a", 0, 12), ("b", 2, 10), ("c", 3, 30)], cx);
        Example(move || {
            let hits = hits.clone();
            LayerChart::auto()
                .layer(ChartLayer::custom(
                    ChartSeries::new("Dot").id("dot"),
                    &data,
                    Diamonds(trace.clone()),
                ))
                .x_domain(1, 3)
                .y_log(true)
                .y_domain(1, 100)
                .grid(false)
                .x_axis(false)
                .y_axis(false)
                .on_activate(move |item, _, _| hits.borrow_mut().push(item.clone()))
                .w(px(400.))
                .h(px(200.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    let n = builds.get();
    cx.simulate_click(point(px(220.), px(110.)), Modifiers::default());
    assert_eq!(events.borrow()[0].row_id, Some("b".into()));
    assert_eq!(events.borrow()[0].series_id, Some("dot".into()));
    press(cx, "end");
    assert_eq!(datum(cx).as_deref(), Some("3: Dot 30"));
    assert_eq!(builds.get(), n);
}

#[test]
fn row_tooltip_context_survives_borrowed_input_and_axis_sort() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            let rows = [(3, "third", 34, "h"), (1, "first", 5, "s")];
            BarChart::auto(&rows)
                .x_value(|r| r.0)
                .row_id(|r| r.1)
                .series_with_style(ChartSeries::new("Time").id("duration"), |r| r.2)
                .tooltip_value_by_row(
                    |r| r.3,
                    |unit, row| {
                        assert_eq!(row.series_id, Some("duration".into()));
                        assert_eq!(row.point_id, Some("third".into()));
                        row.formatted = format!("{} {unit}", row.value).into();
                        row.value_color = Some(gpui::red());
                    },
                )
                .selected_id("third")
                .w(px(300.))
                .h(px(160.))
                .into_any_element()
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    assert_eq!(datum(cx).as_deref(), Some("3: Time 34 h"));
}

#[test]
fn pie_gaps_and_per_slice_radii_exclude_hit_areas_after_filtering() {
    let mut app = themed_app();
    let hits = Rc::new(RefCell::new(Vec::new()));
    let events = hits.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let clicks = events.clone();
            PieChart::auto([(0, 0., 0.), (1, 0.5, 0.8), (1, 0.1, 1.)])
                .value(|r| r.0)
                .slice_radii(|r| (r.1, r.2))
                .outer_radius(px(100.))
                .pad_angle(20.)
                .label_line_color(|_| gpui::red())
                .label_gap(px(2.))
                .value_labels(true)
                .legend(false)
                .size(px(220.))
                .on_activate(move |item, _, _| clicks.borrow_mut().push(item.index))
        })
    });
    cx.update(redraw);
    let center = point(px(130.), px(120.));
    for delta in [(20., 0.), (96., 0.), (0., -70.), (0., 70.), (64., 0.), (-24., 0.)] {
        cx.simulate_click(center + point(px(delta.0), px(delta.1)), Modifiers::default());
    }
    assert_eq!(&*hits.borrow(), &[1, 2]);
}

#[test]
fn non_extremal_selected_key_is_retained_in_a_sampled_overview() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, cx| {
        let data = ChartData::keyed((0..4096usize).map(|i| (i, i, i)), cx);
        Example(move || {
            LayerChart::auto()
                .layer(ChartLayer::line("V", &data).sample_buckets(1))
                .selected_id(317usize)
                .w(px(400.))
                .h(px(200.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    assert_eq!(datum(cx).as_deref(), Some("317: V 317"));
}

#[test]
fn keyed_entrances_replay_only_when_the_key_changes() {
    let mut app = themed_app();
    let duration = app.update(|cx| {
        cx.set_reduce_motion(false);
        cx.theme().motion_tokens().duration_enter
    });
    let key = Rc::new(Cell::new(0usize));
    let current = key.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            BarChart::auto([3])
                .series("A", |v| *v)
                .appear_key(current.get())
                .x_axis(false)
                .y_axis(false)
                .legend(false)
                .w(px(260.))
                .h(px(180.))
        })
    });
    let count = |cx: &mut VisualTestContext| cx.update(|w, cx| quads(cx.theme().chart_1, w).len());
    cx.update(redraw);
    assert_eq!(count(cx), 0);
    cx.executor().advance_clock(duration);
    cx.update(redraw);
    assert_eq!(count(cx), 1);
    cx.update(redraw);
    assert_eq!(count(cx), 1);
    key.set(1);
    cx.update(redraw);
    assert_eq!(count(cx), 0);
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        redraw(w, cx);
    });
    assert_eq!(count(cx), 1);
}

#[test]
fn secondary_bar_labels_use_the_original_axis_units() {
    let mut app = themed_app();
    let labels = Rc::new(RefCell::new(Vec::new()));
    let observed = labels.clone();
    let (_, cx) = app.add_window_view(move |_, cx| {
        let data = ChartData::new([(0, 31), (1, 43)], cx);
        Example(move || {
            let observed = observed.clone();
            LayerChart::auto()
                .layer(ChartLayer::bars("v", &data).secondary())
                .y_domain(0, 1)
                .secondary_domain(0, 100)
                .secondary_format(move |v| {
                    observed.borrow_mut().push(v);
                    format!("{v}%")
                })
                .value_labels(true)
                .w(px(450.))
                .h(px(210.))
        })
    });
    cx.update(redraw);
    assert!(labels.borrow().contains(&31.) && labels.borrow().contains(&43.));
}

#[test]
fn changing_the_shared_viewport_transfers_an_unchanged_cursor() {
    let mut app = themed_app();
    let views = app.update(|cx| [ChartViewport::new(0., 2., cx), ChartViewport::new(0., 2., cx)]);
    let live = views.clone();
    let which = Rc::new(Cell::new(0usize));
    let active = which.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            LineChart::new("transfer", [0, 1, 2])
                .series("V", |v| *v)
                .viewport(&live[active.get()])
                .selected(Some(1))
                .w(px(260.))
                .h(px(120.))
        })
    });
    for i in [0, 1, 0] {
        which.set(i);
        cx.update(redraw);
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(views[i].cursor(cx), Some(1.));
            assert_eq!(views[1 - i].cursor(cx), None);
        });
    }
}

#[test]
fn bar_outer_padding_and_asymmetric_corners_preserve_stacked_seams() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            BarChart::auto([1])
                .series("Base", |n| *n)
                .series("Top", |n| *n)
                .stacked()
                .x_axis(false)
                .y_axis(false)
                .legend(false)
                .value_labels(true)
                .label_color(|_| gpui::red())
                .bar_ratio(1.)
                .max_bar_width(px(300.))
                .bar_outer_padding(px(20.))
                .bar_corners(gpui::Corners {
                    top_left: px(3.),
                    top_right: px(7.),
                    bottom_left: px(1.),
                    bottom_right: px(5.),
                })
                .w(px(240.))
                .h(px(200.))
        })
    });
    cx.update(|w, cx| {
        redraw(w, cx);
        for (color, expected) in [
            (cx.theme().chart_1, [0., 0., 1., 5.]),
            (cx.theme().chart_2, [3., 7., 0., 0.]),
        ] {
            let bounds = quads(color, w)[0];
            assert_eq!((bounds.left(), bounds.right()), (px(40.), px(240.)));
            let mut corners = [0f32; 4];
            for quad in w
                .painted_quads()
                .into_iter()
                .filter(|q| q.background.as_solid() == Some(color))
            {
                let r = quad.corner_radii;
                for (slot, v) in corners
                    .iter_mut()
                    .zip([r.top_left, r.top_right, r.bottom_left, r.bottom_right])
                {
                    *slot = slot.max(v.as_f32() / w.scale_factor());
                }
            }
            assert_eq!(corners, expected);
        }
    });
}

#[test]
fn multiline_flow_labels_receive_raw_amounts_without_replacing_accessible_names() {
    use crate::{SankeyLabel, SankeyValueScale};
    let mut app = themed_app();
    let seen = Rc::new(RefCell::new(std::collections::BTreeMap::new()));
    let trace = seen.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let trace = trace.clone();
            SankeyChart::auto([("A", "B", 9), ("A", "C", 16)])
                .source(|r| r.0)
                .target(|r| r.1)
                .value(|r| r.2)
                .value_scale(SankeyValueScale::Sqrt)
                .node_label(|id| format!("Node {id}"))
                .node_labels(move |id, v| {
                    trace.borrow_mut().insert(id.to_owned(), v);
                    vec![
                        SankeyLabel::new(id.to_owned()).color(gpui::red()),
                        SankeyLabel::new(v.to_string()).font_size(px(10.)),
                    ]
                })
                .selected_id("B")
                .w(px(400.))
                .h(px(160.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    assert_eq!(seen.borrow()["A"], 25.);
    assert_eq!(seen.borrow()["B"], 9.);
    assert_eq!(seen.borrow()["C"], 16.);
    assert_eq!(datum(cx).as_deref(), Some("Node B: from Node A 9"));
}

#[test]
fn pie_leader_text_is_independent_of_the_selected_slice_name() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            PieChart::auto([("Zero", 0), ("A", 1), ("B", 2)])
                .value(|r| r.1)
                .label(|r| r.0)
                .row_id(|r| r.0)
                .slice_label(|r| format!("Part {}", r.0))
                .outer_radius(px(60.))
                .selected_id("B")
                .legend(false)
                .w(px(400.))
                .h(px(160.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    assert_eq!(datum(cx).as_deref(), Some("B: 2 (66.7%)"));
}

#[test]
fn sampled_stacks_and_totals_use_complete_original_rows() {
    for area in [false, true] {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(move |_, cx| {
            let a = ChartData::new((0..4096).map(|i| (i, [1, 90, 10, 30][i % 4])), cx);
            let b = ChartData::new((0..4096).map(|i| (i, [2, 40, 75, 30][i % 4])), cx);
            Example(move || {
                let layer = |name: &'static str, data: &ChartData| {
                    if area {
                        ChartLayer::area(name, data).stacked()
                    } else {
                        ChartLayer::bars(name, data).stacked()
                    }
                };
                LayerChart::auto()
                    .layer(layer("A", &a))
                    .layer(layer("B", &b))
                    .selected(Some(1))
                    .tooltip_total("Total")
                    .w(px(540.))
                    .h(px(260.))
            })
        });
        cx.simulate_accessibility_activation();
        cx.update(redraw);
        assert_eq!(datum(cx).as_deref(), Some("1: A 90, B 40, Total 130"));
    }
}

#[test]
fn crossing_segments_keep_the_value_axis_without_offscreen_navigation_stops() {
    for kind in 0..4 {
        let mut app = themed_app();
        let max = Rc::new(Cell::new(0.0f64));
        let last = max.clone();
        let (_, cx) = app.add_window_view(move |_, cx| {
            let input = ChartData::new([(0, 10), (100, 90)], cx);
            Example(move || {
                let max = last.clone();
                let label = move |v: f64| {
                    max.set(v.max(max.get()));
                    format!("{v}")
                };
                if kind < 2 {
                    let l = if kind == 0 {
                        ChartLayer::line("v", &input)
                    } else {
                        ChartLayer::area("v", &input)
                    };
                    LayerChart::auto()
                        .layer(l)
                        .x_domain(40, 60)
                        .y_tick_format(label)
                        .status(crate::ChartStatus::Auto)
                        .w(px(320.))
                        .h(px(180.))
                        .into_any_element()
                } else if kind == 2 {
                    LineChart::auto([(100, 90), (0, 10)])
                        .x_value(|p| p.0)
                        .series("v", |p| p.1)
                        .x_domain(40, 60)
                        .y_tick_format(label)
                        .status(crate::ChartStatus::Auto)
                        .w(px(320.))
                        .h(px(180.))
                        .into_any_element()
                } else {
                    AreaChart::auto([(0, 10), (100, 90)])
                        .x_value(|p| p.0)
                        .series("v", |p| p.1)
                        .x_domain(40, 60)
                        .y_tick_format(label)
                        .status(crate::ChartStatus::Auto)
                        .w(px(320.))
                        .h(px(180.))
                        .into_any_element()
                }
            })
        });
        cx.simulate_accessibility_activation();
        cx.update(redraw);
        assert!(max.get() >= 58., "kind {kind}");
        cx.simulate_mouse_move(point(px(160.), px(80.)), None, Modifiers::default());
        cx.run_until_parked();
        assert_eq!(datum(cx), None);
    }
}

#[test]
fn stacking_preserves_interior_sum_extrema_missed_by_both_series() {
    for (i, sum) in [(1, 4), (2, 18)] {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(move |_, cx| {
            let a = ChartData::new([(0, 1), (1, 2), (2, 9), (3, 10)], cx);
            let b = ChartData::new([(0, 10), (1, 2), (2, 9), (3, 1)], cx);
            Example(move || {
                LayerChart::auto()
                    .layer(ChartLayer::area("A", &a).stacked().sample_buckets(1))
                    .layer(ChartLayer::area("B", &b).stacked().sample_buckets(1))
                    .selected(Some(i))
                    .tooltip_total("Sum")
                    .size(px(240.))
            })
        });
        cx.simulate_accessibility_activation();
        cx.update(redraw);
        assert!(datum(cx).unwrap().ends_with(&format!("Sum {sum}")));
    }
}
