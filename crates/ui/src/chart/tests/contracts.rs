//! Integration coverage for the public building blocks used by chart hosts.
use super::*;
use crate::{
    BarDirection, ChartAction, ChartData, ChartLayer, ChartLayerError, ChartSeries, LayerChart, PathScope, Plot,
    PlotRenderer, PlotView, Shape,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

#[test]
fn event_and_controlled_selection_distinguish_two_marks_on_the_same_row() {
    let mut app = themed_app();
    let events = Rc::new(RefCell::new(Vec::new()));
    let output = events.clone();
    let (_, cx) = app.add_window_view(move |_, cx| {
        let a = ChartData::keyed([("point-a", 1, 5)], cx);
        let b = ChartData::keyed([("point-b", 1, 6)], cx);
        let fills = [cx.theme().chart_1, cx.theme().chart_2];
        Example(move || {
            let sink = output.clone();
            LayerChart::new("marks")
                .layer(ChartLayer::bars(ChartSeries::new("A").id("a").fill(fills[0]), &a))
                .layer(ChartLayer::bars(ChartSeries::new("B").id("b").fill(fills[1]), &b))
                .legend(false)
                .x_axis(false)
                .y_axis(false)
                .grid(false)
                .on_selection_change(move |item, _, _| sink.borrow_mut().push(item.clone()))
                .size(px(250.))
        })
    });
    cx.update(redraw);
    let centers = cx.update(|w, cx| [cx.theme().chart_1, cx.theme().chart_2].map(|ink| quads(ink, w)[0].center()));
    for at in centers {
        cx.simulate_mouse_move(at, None, Modifiers::default());
        cx.run_until_parked();
    }
    let entries = events.borrow();
    let ids: Vec<_> = entries
        .iter()
        .flatten()
        .map(|e| (e.index, e.series, e.series_id.clone(), e.row_id.clone()))
        .collect();
    assert_eq!(
        ids,
        vec![
            (0, Some(0), Some("a".into()), Some("point-a".into())),
            (0, Some(1), Some("b".into()), Some("point-b".into()))
        ]
    );
    let mark = entries.last().unwrap().clone();
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(move |_, cx| {
        let a = ChartData::keyed([("point-a", 1, 5)], cx);
        let b = ChartData::keyed([("point-b", 1, 6)], cx);
        let fills = [cx.theme().chart_1, cx.theme().chart_2];
        Example(move || {
            LayerChart::new("controlled")
                .layer(ChartLayer::line(ChartSeries::new("B").id("b").fill(fills[1]), &b))
                .layer(ChartLayer::line(ChartSeries::new("A").id("a").fill(fills[0]), &a))
                .selected_mark(mark.clone())
                .legend(false)
                .x_axis(false)
                .y_axis(false)
                .grid(false)
                .size(px(250.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    assert!(datum(cx).unwrap().contains("B 6"));
    cx.update(|w, cx| assert!(quads(cx.theme().chart_2, w).len() > quads(cx.theme().chart_1, w).len()));
}

#[test]
fn orientations_preserve_actual_bounds_and_the_series_identity() {
    for direction in [
        BarDirection::Up,
        BarDirection::Down,
        BarDirection::Right,
        BarDirection::Left,
    ] {
        let mut app = themed_app();
        let geometry = Rc::new(RefCell::new(Vec::new()));
        let out = geometry.clone();
        let (_, cx) = app.add_window_view(move |_, _| {
            Example(move || {
                let record = out.clone();
                BarChart::new("fill", [6])
                    .series("A", |v| *v)
                    .direction(direction)
                    .bar_fill(move |mark| {
                        record.borrow_mut().push(mark);
                        mark.fill
                    })
                    .grid(false)
                    .legend(false)
                    .y_domain(0, 10)
                    .y_axis(false)
                    .x_axis(false)
                    .size(px(200.))
            })
        });
        cx.update(redraw);
        let mark = geometry.borrow()[0];
        assert_eq!(mark.direction, direction);
        assert!(mark.plot_bounds.contains(&mark.bounds.center()));
        assert_eq!(mark.span, (0., 6.));
        assert_eq!(mark.domain, (0., 10.));
        assert_eq!(mark.data_range, (0., 6.));
        assert_eq!(mark.gradient_position(3.), Some(0.5));
        assert_eq!((mark.index, mark.series), (0, 0));
        let p = mark.bounds.center();
        assert!(
            match direction {
                BarDirection::Up => p.y > px(120.),
                BarDirection::Down => p.y < px(90.),
                BarDirection::Left => p.x > px(120.),
                BarDirection::Right => p.x < px(90.),
            },
            "{:?} {:?}",
            direction,
            p
        );
    }
}

#[test]
fn horizontal_targets_and_means_use_source_history_and_validate_contracts() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, cx| {
        let data = ChartData::new([(0, 3), (1, 6), (2, 9), (3, 12)], cx);
        let goal = ChartData::new([(2, 11), (3, 13)], cx);
        assert_eq!(
            ChartLayer::line("L", &data).stacked().validate(),
            Err(ChartLayerError::Stack)
        );
        assert_eq!(
            ChartLayer::bars("B", &data).smooth().validate(),
            Err(ChartLayerError::Curve)
        );
        assert_eq!(
            ChartLayer::moving_average("M", &data, 0).validate(),
            Err(ChartLayerError::Period)
        );
        assert_eq!(
            LayerChart::auto()
                .layer(ChartLayer::area("A", &data).stacked())
                .y_log(true)
                .validate(),
            Err(ChartLayerError::Stack)
        );
        Example(move || {
            LayerChart::new("mixed")
                .horizontal()
                .layer(ChartLayer::bars("A", &data))
                .layer(ChartLayer::bars("B", &data))
                .target("Goal", &goal)
                .moving_average("Mean", &data, 3)
                .tooltip_total("Sum")
                .x_domain(2, 3)
                .legend(false)
                .w(px(420.))
                .h(px(260.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    cx.dispatch_action(ChartAction::FirstPoint);
    cx.run_until_parked();
    assert_eq!(datum(cx).as_deref(), Some("2: A 9, B 9, Goal 11, Mean 6, Sum 18"));
    press(cx, "down");
    assert_eq!(datum(cx).as_deref(), Some("3: A 12, B 12, Goal 13, Mean 9, Sum 24"));
}

struct Areas(Rc<Cell<usize>>);
impl Shape for Areas {
    fn prepaint(&self, p: &mut Plot<'_>, w: &mut Window, cx: &mut App) {
        let pos = point(px(35.), px(35.));
        let rect = p.child_at(pos, div().size(px(60.)).bg(cx.theme().chart_5), w, cx);
        p.hit_rect(0, rect);
    }
    fn paint(&self, p: &mut Plot<'_>, _: &mut Window, _: &mut App) {
        p.hit_polygon(
            1,
            [
                point(px(110.), px(10.)),
                point(px(180.), px(10.)),
                point(px(110.), px(100.)),
            ],
        );
        p.hit_test(2, Bounds::new(point(px(50.), px(110.)), size(px(100.), px(70.))), |q| {
            q.x < px(90.)
        });
    }
    fn hover(&self, p: &mut Plot<'_>, _: &mut Window, _: &mut App) {
        self.0.set(p.active.unwrap());
    }
}
#[test]
fn child_polygon_and_predicate_share_pointer_activation_and_hover() {
    let mut app = themed_app();
    let seen = Rc::new(Cell::new(99));
    let calls = Rc::new(RefCell::new(Vec::new()));
    let (output, log) = (seen.clone(), calls.clone());
    let (_, cx) = app.add_window_view(move |_, cx| {
        let data = ChartData::new([(1, 3), (2, 4), (3, 5)], cx);
        Example(move || {
            let sink = log.clone();
            LayerChart::auto()
                .layer(ChartLayer::custom("regions", &data, Areas(output.clone())))
                .grid(false)
                .legend(false)
                .x_axis(false)
                .y_axis(false)
                .on_activate(move |item, _, _| sink.borrow_mut().push(item.index))
                .size(px(200.))
        })
    });
    cx.update(redraw);
    assert_eq!(cx.update(|w, cx| quads(cx.theme().chart_5, w).len()), 1);
    for (x, y, i) in [(50., 50., 0), (125., 30., 1), (85., 150., 2)] {
        let p = point(px(x), px(y));
        cx.simulate_mouse_move(p, None, Modifiers::default());
        cx.run_until_parked();
        assert_eq!(seen.get(), i);
        cx.simulate_click(p, Modifiers::default());
    }
    cx.simulate_click(point(px(120.), px(150.)), Modifiers::default());
    assert_eq!(*calls.borrow(), [0, 1, 2]);
}

struct Independent;
impl PlotRenderer for Independent {
    type Layout = ();
    fn describe(&self, i: usize) -> Option<String> {
        Some(format!("Item {i}"))
    }
    fn prepaint(&mut self, _: Bounds<Pixels>, _: &mut Window, _: &mut App) {}
    fn paint(
        &mut self,
        _: &mut (),
        paths: PathScope<'_>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl Fn(gpui::Point<Pixels>) -> Option<usize> + 'static {
        paths.with(window, |cache, w| {
            cache.paint(bounds, std::iter::empty::<u8>(), cx.theme().chart_4, w, || {
                crate::ChartPath::sector(bounds.center(), px(0.), px(40.), (0., 0.5))
            })
        });
        move |p| (bounds.contains(&p)).then_some(usize::from(p.x > bounds.center().x))
    }
}
#[test]
fn renderer_and_radar_element_labels_participate_in_gpui() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, cx| {
        let ink = cx.theme().chart_5;
        Example(move || {
            div()
                .child(
                    PlotView::new("custom", 2, Independent)
                        .accessibility_label("Map")
                        .size(px(220.)),
                )
                .child(
                    RadarChart::auto([1, 2, 3])
                        .series("V", |i| *i)
                        .label(|i| format!("R{i}"))
                        .label_element(move |_| div().size(px(12.)).bg(ink))
                        .size(px(220.)),
                )
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    assert_eq!(cx.update(|w, cx| quads(cx.theme().chart_5, w).len()), 3);
    focus_chart(cx);
    press(cx, "end");
    assert_eq!(datum(cx).as_deref(), Some("Item 1"));
}

#[test]
fn candles_join_ties_in_order_and_only_aggregate_complete_periods() {
    let mut app = themed_app();
    let values = Rc::new(RefCell::new(Vec::new()));
    let input = values.clone();
    let (_, cx) = app.add_window_view(move |_, cx| {
        let open = ChartData::new([(1, 1), (1, 3), (2, 5), (3, 6), (4, 7)], cx);
        let high = ChartData::new([(1, 4), (1, 7), (2, 150), (3, 10), (4, 8)], cx);
        let low = ChartData::new([(1, 1), (1, 2), (3, 4), (4, 3)], cx);
        let close = ChartData::keyed([("a", 1, 3), ("b", 1, 6), ("c", 2, 100), ("d", 3, 7), ("e", 4, 4)], cx);
        Example(move || {
            let rows = input.clone();
            LayerChart::auto()
                .layer(ChartLayer::candles("Price", &open, &high, &low, &close).sample_buckets(2))
                .tooltip_content(move |tip, _, _| {
                    *rows.borrow_mut() = tip.rows.iter().map(|r| (r.value, r.point_id.clone())).collect();
                    div()
                })
                .size(px(240.))
        })
    });
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "home");
    assert_eq!(*values.borrow(), [1., 7., 1., 6.].map(|v| (v, Some("b".into()))));
    press(cx, "right");
    assert_eq!(*values.borrow(), [6., 10., 3., 4.].map(|v| (v, Some("e".into()))));
    press(cx, "right");
    assert_eq!(values.borrow().last().unwrap().1, Some("e".into()));
}

#[test]
fn keyboard_uses_latest_overlay_position_after_mouse_focus() {
    let mut app = themed_app();
    let view = app.update(|cx| crate::ChartViewport::new(0., 100., cx));
    let linked = view.clone();
    let (_, cx) = app.add_window_view(move |_, cx| {
        let data = ChartData::new((0..=100).map(|i| (i, i)), cx);
        let panel = ChartView::new(
            data,
            move |source, _| {
                LayerChart::auto()
                    .layer(ChartLayer::line("V", source))
                    .viewport(&linked)
                    .x_axis(false)
                    .y_axis(false)
                    .grid(false)
                    .size_full()
                    .into_any_element()
            },
            cx,
        )
        .w(px(380.))
        .h(px(200.));
        Example(move || panel.clone())
    });
    cx.update(redraw);
    cx.simulate_click(point(px(70.), px(40.)), Modifiers::default());
    cx.simulate_mouse_move(point(px(200.), px(40.)), None, Modifiers::default());
    cx.run_until_parked();
    let x = cx.update(|_, cx| view.cursor(cx)).unwrap();
    assert!(x > 40.);
    press(cx, "right");
    cx.run_until_parked();
    assert_eq!(cx.update(|_, cx| view.cursor(cx)), Some(x + 1.));
    press(cx, "escape");
    cx.run_until_parked();
    assert_eq!(cx.update(|_, cx| view.cursor(cx)), None);
}

#[test]
fn gaps_are_not_bridged_and_points_do_not_gain_offscreen_markers() {
    for mode in 0..3 {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(move |_, cx| {
            let data = ChartData::new([(0, Some(1)), (20, None), (100, Some(4))], cx);
            Example(move || {
                let layer = match mode {
                    0 => ChartLayer::line("v", &data).smooth(),
                    1 => ChartLayer::area("v", &data),
                    _ => ChartLayer::scatter("v", &data),
                };
                LayerChart::auto()
                    .layer(layer)
                    .x_domain(40, 60)
                    .status(crate::ChartStatus::Auto)
                    .grid(false)
                    .x_axis(false)
                    .y_axis(false)
                    .size(px(200.))
            })
        });
        cx.simulate_accessibility_activation();
        cx.update(redraw);
        cx.update(|window, _| {
            assert!(
                accessibility_nodes(window)
                    .values()
                    .any(|node| node["aria"]["role"] == "Status")
            )
        });
    }
}

#[test]
fn standalone_plots_share_row_ids_for_selection_and_activation() {
    let mut app = themed_app();
    let clicks = Rc::new(RefCell::new(Vec::new()));
    let selection = Rc::new(RefCell::new(Vec::new()));
    let (c, s) = (clicks.clone(), selection.clone());
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let (hits, changes) = (c.clone(), s.clone());
            PlotView::new("map", 2, Independent)
                .row_ids(["west", "east"])
                .on_selection_change(move |item, _, _| changes.borrow_mut().push(item.clone()))
                .on_activate(move |item, _, _| hits.borrow_mut().push(item.clone()))
                .size(px(220.))
        })
    });
    cx.update(redraw);
    let p = point(px(190.), px(40.));
    cx.simulate_mouse_move(p, None, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_click(p, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(clicks.borrow().len(), 1);
    assert_eq!(clicks.borrow()[0].row_id, Some("east".into()));
    assert_eq!(selection.borrow().last().unwrap().as_ref(), clicks.borrow().first());
    press(cx, "home");
    press(cx, "enter");
    assert_eq!(clicks.borrow().last().unwrap().row_id, Some("west".into()));
}

#[test]
fn cached_readout_hides_keyboard_selection_on_blur() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(move |_, cx| {
        let data = ChartData::new([(0, 2), (1, 4), (2, 3)], cx);
        let panel = ChartView::new(
            data,
            |data, _| {
                LayerChart::auto()
                    .layer(ChartLayer::line("V", data).smooth())
                    .horizontal()
                    .x_axis(false)
                    .y_axis(false)
                    .legend(false)
                    .grid(false)
                    .size_full()
                    .into_any_element()
            },
            cx,
        )
        .size(px(200.));
        Example(move || panel.clone())
    });
    cx.simulate_mouse_move(point(px(320.), px(20.)), None, Modifiers::default());
    cx.update(redraw);
    let count = |cx: &mut VisualTestContext| cx.update(|w, cx| quads(cx.theme().border, w).len());
    let hidden = count(cx);
    focus_chart(cx);
    press(cx, "end");
    assert!(count(cx) > hidden);
    cx.update(|w, cx| {
        w.blur(cx);
        redraw(w, cx);
    });
    cx.run_until_parked();
    assert_eq!(count(cx), hidden);
}

#[test]
fn a_cached_pointer_clears_the_previous_viewport_on_rebind_and_data_removal() {
    let mut app = themed_app();
    let (a, b, data) = app.update(|cx| {
        (
            crate::ChartViewport::new(0., 10., cx),
            crate::ChartViewport::new(0., 10., cx),
            ChartData::new((0..=10).map(|i| (i, i)), cx),
        )
    });
    let panel = app.update(|cx| {
        let data = data.clone();
        ChartView::new(
            a.clone(),
            move |view, _| {
                LayerChart::new("guide")
                    .layer(ChartLayer::line("V", &data))
                    .viewport(view)
                    .grid(false)
                    .x_axis(false)
                    .y_axis(false)
                    .size_full()
                    .into_any_element()
            },
            cx,
        )
        .size(px(200.))
    });
    let child = panel.clone();
    let (_, cx) = app.add_window_view(move |_, _| Example(move || child.clone()));
    cx.update(redraw);
    cx.simulate_mouse_move(point(px(135.), px(60.)), None, Modifiers::default());
    cx.run_until_parked();
    let x = cx.update(|_, cx| a.cursor(cx)).unwrap();
    cx.update(|_, cx| panel.set_data(b.clone(), cx));
    cx.run_until_parked();
    assert_eq!(cx.update(|_, cx| (a.cursor(cx), b.cursor(cx))), (None, Some(x)));
    cx.simulate_mouse_move(point(px(60.), px(60.)), None, Modifiers::default());
    cx.run_until_parked();
    assert_ne!(cx.update(|_, cx| b.cursor(cx)), Some(x));
    cx.update(|_, cx| data.replace(std::iter::empty::<(usize, usize)>(), cx));
    cx.run_until_parked();
    assert_eq!(cx.update(|_, cx| b.cursor(cx)), None);
}

#[test]
fn a_host_scale_drives_grid_ticks_and_omits_undefined_coordinates() {
    struct Gutter;
    impl crate::ChartScale<i32> for Gutter {
        type Output = Pixels;
        fn project(&self, value: &i32) -> Option<Pixels> {
            (*value > 0).then(|| px(180. - *value as f32 * 15.))
        }
    }
    let axis = crate::ChartAxis::new(gpui::Axis::Vertical, &Gutter, [1, 0, 2], |n| n.to_string().into());
    assert_eq!(axis.ticks(), &[(px(150.), "2".into()), (px(165.), "1".into())]);
}

#[test]
fn fill_context_follows_source_rows_through_sorting_gaps_and_clipping() {
    let mut app = themed_app();
    let calls = Rc::new(RefCell::new(Vec::new()));
    let output = calls.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let captured = output.clone();
            let input = [(4., 7, "D"), (f64::NAN, 2, "gap"), (2., -3, "B"), (1., 2, "out")];
            BarChart::new("sorted", &input)
                .x_value(|r| r.0)
                .x_domain(1.5, 4.5)
                .series("Height", |r| r.1)
                .direction(BarDirection::Left)
                .bar_fill(|_| -> ChartFill { panic!("a later callback takes precedence") })
                .bar_fill_by_row(
                    |r| r.2,
                    move |name, mark| {
                        captured
                            .borrow_mut()
                            .push((*name, mark.index, mark.span, mark.positive));
                        mark.gradient_between((-3., gpui::black()), (7., gpui::white()))
                    },
                )
                .size(px(300.))
                .into_any_element()
        })
    });
    cx.update(redraw);
    assert_eq!(
        &calls.borrow()[..2],
        &[("B", 2, (0., -3.), false), ("D", 0, (0., 7.), true)]
    );
}

#[test]
fn secondary_stacks_keep_their_own_data_range_and_endpoints() {
    let mut app = themed_app();
    let calls = Rc::new(RefCell::new(Vec::new()));
    let output = calls.clone();
    let (_, cx) = app.add_window_view(move |_, cx| {
        let a = ChartData::new([(1, 25)], cx);
        let b = ChartData::new([(1, 35)], cx);
        Example(move || {
            let captured = output.clone();
            LayerChart::new("stack")
                .layer(ChartLayer::bars("A", &a).secondary().stacked())
                .layer(ChartLayer::bars("B", &b).secondary().stacked())
                .y_domain(0, 5)
                .secondary_domain(0, 100)
                .bar_fill(move |m| {
                    captured.borrow_mut().push(m);
                    m.gradient(gpui::black(), gpui::white())
                })
                .size(px(300.))
        })
    });
    cx.update(redraw);
    let calls = calls.borrow();
    assert_eq!(calls[0].domain, (0., 100.));
    assert_eq!(calls[1].data_range, (0., 60.));
    assert_eq!(calls[0].span, (0., 25.));
    assert_eq!(calls[1].span, (25., 60.));
    assert_eq!(calls[1].gradient_position(25.), Some(0.));
}

#[test]
fn wide_domains_project_before_rounding_in_either_builder_order() {
    for early in [false, true] {
        let mut app = themed_app();
        let max = u128::MAX;
        let (_, cx) = app.add_window_view(move |_, _| {
            Example(move || {
                let rows = [
                    (max, Some(max)),
                    (max - 3, Some(max - 2)),
                    (max - 2, Some(max - 1)),
                    (max - 1, None),
                ];
                let chart = BarChart::new("wide", rows)
                    .x_axis(false)
                    .y_axis(false)
                    .grid(false)
                    .legend(false);
                let chart = if early { chart.y_domain(max - 3, max) } else { chart };
                let chart = chart.x_value(|r| r.0).series("Count", |r| r.1);
                let chart = if early { chart } else { chart.y_domain(max - 3, max) };
                chart.w(px(460.)).h(px(210.))
            })
        });
        cx.simulate_accessibility_activation();
        cx.update(redraw);
        let bars = cx.update(|w, cx| quads(cx.theme().chart_1, w));
        assert_eq!(bars.len(), 3);
        assert!((bars[2].size.height / bars[0].size.height - 3.).abs() < 0.01);
        let x = |i: usize| bars[i].center().x;
        assert!(((x(2) - x(1)) / (x(1) - x(0)) - 2.).abs() < 0.02);
        focus_chart(cx);
        press(cx, "home");
        assert_eq!(datum(cx), Some(format!("{}: Count {}", max - 3, max - 2)));
        cx.simulate_mouse_move(bars[1].center(), None, Modifiers::default());
        cx.run_until_parked();
        assert_eq!(datum(cx), Some(format!("{}: Count {}", max - 2, max - 1)));
    }
}

#[cfg(feature = "decimal")]
#[test]
fn decimal_ticks_targets_and_ohlc_keep_subcent_differences() {
    use crate::Decimal;
    let a: Decimal = "9007199254740992.01".parse().unwrap();
    let b: Decimal = "9007199254740992.02".parse().unwrap();
    let c: Decimal = "9007199254740992.03".parse().unwrap();
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            BarChart::new("decimal", [b, c])
                .series("Value", |v| *v)
                .target("Goal", |_| c)
                .y_tick_values([c, a, b, b])
                .legend(false)
                .x_axis(false)
                .y_axis(false)
                .grid(false)
                .size(px(300.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    let bars = cx.update(|w, cx| quads(cx.theme().chart_1, w));
    assert_eq!(bars.len(), 2);
    assert!((bars[1].size.height / bars[0].size.height - 2.).abs() < 0.01);
    focus_chart(cx);
    press(cx, "home");
    let msg = datum(cx).unwrap();
    assert!(msg.contains(&format!("Value {b}")), "{msg}");
    assert!(msg.contains(&format!("Goal {c}")), "{msg}");
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            CandlestickChart::new("prices", [a])
                .open(|_| a)
                .high(|_| c)
                .low(|_| a)
                .close(|_| b)
                .y_axis(false)
                .x_axis(false)
                .grid(false)
                .size(px(300.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "home");
    let msg = datum(cx).unwrap();
    for price in [a, b, c] {
        assert!(msg.contains(&price.to_string()), "{msg}");
    }
}

#[test]
fn relative_history_preserves_ties_eviction_and_original_layer_labels() {
    use crate::ChartNumber;
    let mut app = themed_app();
    let origin = u128::MAX - 10;
    let (_, cx) = app.add_window_view(move |_, cx| {
        let data = ChartData::relative((origin, origin), Some(3), cx);
        data.extend_keyed([("B", origin + 2, origin + 2), ("A", origin + 1, origin + 1)], cx);
        data.push_keyed("C", origin + 2, origin + 3, cx);
        assert_eq!(data.point(0, cx), Some((1., 1.)));
        assert_eq!(data.point_id(2, cx), Some(&"C".into()));
        data.push(origin + 3, origin + 4, cx);
        assert_eq!(data.point_id(0, cx), Some(&"B".into()));
        assert_eq!(
            data.point_value(2, cx),
            Some((
                ChartNumber::Unsigned(origin + 3),
                Some(ChartNumber::Unsigned(origin + 4))
            ))
        );
        data.replace([(origin + 1, origin + 1)], cx);
        data.extend([(origin + 2, origin + 2)], cx);
        assert_eq!(data.nearest(1.6, cx), Some((2., 2.)));
        data.replace_keyed([("A", origin + 1, origin + 1), ("B", origin + 2, origin + 2)], cx);
        let other = ChartData::relative((origin, origin + 1), None, cx);
        assert_eq!(
            LayerChart::new_static()
                .layer(ChartLayer::bars("A", &data))
                .layer(ChartLayer::line("B", &other))
                .validate(),
            Err(ChartLayerError::Origin)
        );
        Example(move || {
            LayerChart::new("relative")
                .layer(ChartLayer::bars("Value", &data))
                .x_domain(origin, origin + 3)
                .y_domain(origin, origin + 4)
                .y_axis(false)
                .x_axis(false)
                .grid(false)
                .size(px(330.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    let bars = cx.update(|w, cx| quads(cx.theme().chart_1, w));
    assert_eq!(bars.len(), 2);
    assert!((bars[1].size.height / bars[0].size.height - 2.).abs() < 0.01);
    focus_chart(cx);
    press(cx, "home");
    assert_eq!(datum(cx), Some(format!("{}: Value {}", origin + 1, origin + 1)));
}

#[test]
fn exact_totals_use_original_units_and_gradient_stops_use_the_series_origin() {
    let mut app = themed_app();
    let a = 1u128 << 80;
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            BarChart::new("totals", [0])
                .series("A", |_| a + 2)
                .series("B", |_| a + 3)
                .tooltip_total("Total")
                .y_domain(a, a + 4)
                .bar_fill(move |bar| {
                    assert_eq!(bar.coordinate(a + 1), 1.);
                    bar.gradient_between(
                        (bar.coordinate(a), gpui::black()),
                        (bar.coordinate(a + 4), gpui::white()),
                    )
                })
                .number_format(|n| match n {
                    crate::ChartNumber::Unsigned(v) => format!("#{v}"),
                    _ => panic!("expected an exact unsigned value"),
                })
                .tooltip_value(move |_, r| assert!(r.value >= a as f64))
                .legend(false)
                .size(px(300.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "home");
    let label = datum(cx).unwrap();
    assert!(label.contains(&format!("A #{}", a + 2)), "{label}");
    assert!(label.contains(&format!("Total #{}", 2 * a + 5)), "{label}");
}

#[cfg(feature = "decimal")]
#[test]
fn linked_rows_use_source_units_for_ranges_and_published_cursors() {
    use crate::{ChartViewport, Decimal};
    let mut app = themed_app();
    let view = app.update(|cx| ChartViewport::new(9.5, 12.5, cx));
    let linked = view.clone();
    let (_, cx) = app.add_window_view(move |_, cx| {
        linked.set_value_domain(Some((100., 104.)), cx);
        Example(move || {
            let n = |v: i64| Decimal::new(v * 100, 2);
            BarChart::new("decimal-linked", [10, 11, 12])
                .x_value(|&v| n(v))
                .series("Value", |&v| n(v + 91))
                .y_domain(n(100), n(104))
                .viewport(&linked)
                .grid(false)
                .x_axis(false)
                .y_axis(false)
                .size(px(300.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    let bars = cx.update(|w, cx| quads(cx.theme().chart_1, w));
    assert_eq!(bars.len(), 3);
    assert!((bars[2].size.height / bars[0].size.height - 3.).abs() < 0.02);
    cx.simulate_mouse_move(bars[1].center(), None, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(cx.update(|_, cx| view.cursor(cx)), Some(11.));
    cx.simulate_mouse_move(point(px(1.), px(1.)), None, Modifiers::default());
    cx.update(|_, cx| view.set_range(11.5, 12.5, cx));
    cx.run_until_parked();
    assert_eq!(cx.update(|w, cx| quads(cx.theme().chart_1, w)).len(), 1);
    focus_chart(cx);
    press(cx, "home");
    assert_eq!(cx.update(|_, cx| view.cursor(cx)), Some(12.));
}

#[test]
fn relative_bars_use_source_zero_clamped_to_the_visible_axis() {
    for secondary in [false, true] {
        let mut app = themed_app();
        let calls = Rc::new(RefCell::new(Vec::new()));
        let output = calls.clone();
        let (_, cx) = app.add_window_view(move |_, cx| {
            let data = ChartData::relative((0, 100u64), None, cx);
            data.extend([(1, 90), (2, 110)], cx);
            Example(move || {
                let marks = output.clone();
                let bars = ChartLayer::bars("Value", &data);
                LayerChart::new("relative-baseline")
                    .layer(if secondary { bars.secondary() } else { bars })
                    .y_domain(80, 120)
                    .secondary_domain(80, 120)
                    .bar_fill(move |mark| {
                        marks.borrow_mut().push(mark);
                        mark.fill
                    })
                    .grid(false)
                    .y_axis(false)
                    .x_axis(false)
                    .size(px(300.))
            })
        });
        cx.update(redraw);
        let marks = calls.borrow();
        let (a, b) = (marks[0], marks[1]);
        assert_eq!(a.span, (-20., -10.));
        assert_eq!(b.span, (-20., 10.));
        assert!(a.positive && b.positive);
        assert!((b.bounds.size.height / a.bounds.size.height - 3.).abs() < 0.02);
    }
}

#[test]
fn fractional_samples_and_averages_survive_integer_origin_readout() {
    use crate::{ChartNumber, ChartValue};
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(move |_, cx| {
        let data = ChartData::relative((0, 100u64), None, cx);
        data.push(1, 100.25, cx);
        assert_eq!(data.point_value(0, cx).unwrap().1.unwrap().into_chart_value(), 100.25);
        Example(move || {
            LayerChart::new("price")
                .layer(ChartLayer::bars("Price", &data))
                .y_domain(100, 101)
                .size(px(300.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "home");
    assert_eq!(datum(cx).as_deref(), Some("1: Price 100.25"));

    let top = 1u128 << 80;
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            BarChart::new("average", [top + 1, top + 2])
                .series("Value", |&v| v)
                .moving_average("Mean", 2, |&v| v)
                .y_domain(top, top + 4)
                .number_format(move |v| v.offset(ChartNumber::Unsigned(top)).to_string())
                .size(px(300.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "end");
    assert!(datum(cx).unwrap().contains("Mean 1.5"));
}

#[test]
fn visible_slice_bounds_projection_and_keeps_original_indices_for_every_callback() {
    use crate::ChartValue as _;
    let mut app = themed_app();
    let clicks = Rc::new(Cell::new(None));
    let output = clicks.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        let data: Vec<_> = (0..10_000usize).collect();
        Example(move || {
            let count = Cell::new(0);
            let click = output.clone();
            let chart = BarChart::new_visible("window", &data, (4999.5, 5002.5), |&i| {
                count.set(count.get() + 1);
                i
            })
            .label(|r| r.to_string())
            .row_id(|&&i| i)
            .series("Value", |&&i| i - 4990)
            .bar_fill_by_row(
                |&&i| i,
                |&i, bar| {
                    assert_eq!(i, bar.index);
                    bar.fill
                },
            )
            .bar_label_by_row(
                |&&i| i,
                |&i, slot, value| {
                    assert_eq!(slot, 0);
                    assert_eq!(value.into_chart_value(), (i - 4990) as f64);
                    format!("L{i}")
                },
            )
            .tooltip_value_by_row(|&&i| i, |&i, row| row.formatted = format!("tip-{i}").into())
            .on_activate(move |hit, _, _| {
                assert_eq!(hit.row_id, Some(hit.index.into()));
                click.set(Some(hit.index));
            })
            .x_tick_indices([0, 5000, 5002, 7000])
            .grid(false)
            .y_axis(false)
            .size(px(360.));
            assert!(count.get() < 50, "binary search plus bounded neighbors");
            assert_eq!(chart.data.len(), 7);
            chart.into_any_element()
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    let bars = cx.update(|w, cx| quads(cx.theme().chart_1, w));
    assert_eq!(bars.len(), 3);
    cx.simulate_click(bars[1].center(), Modifiers::default());
    assert_eq!(clicks.get(), Some(5001));
    focus_chart(cx);
    press(cx, "end");
    assert_eq!(datum(cx).as_deref(), Some("5002: Value tip-5002"));
}

#[test]
fn reserved_categories_leave_empty_trailing_slots_out_of_navigation() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            BarChart::new("slots", [1, 2])
                .category_count(4)
                .label(|r| r.to_string())
                .series("A", |&i| i)
                .grid(false)
                .x_axis(false)
                .y_axis(false)
                .size(px(400.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    let bars = cx.update(|w, cx| quads(cx.theme().chart_1, w));
    assert_eq!(bars.len(), 2);
    assert!((bars[1].center().x - bars[0].center().x - px(100.)).abs() < px(1.));
    cx.simulate_mouse_move(point(px(370.), px(110.)), None, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(datum(cx), None);
    focus_chart(cx);
    press(cx, "end");
    assert_eq!(datum(cx).as_deref(), Some("2: A 2"));
}

#[test]
fn dense_fill_uses_both_extremes_and_can_request_unmerged_geometry() {
    for aggregate in [true, false] {
        let mut app = themed_app();
        let seen = Rc::new(RefCell::new(Vec::new()));
        let output = seen.clone();
        let clicked = Rc::new(Cell::new(None));
        let hit = clicked.clone();
        let (_, cx) = app.add_window_view(move |_, _| {
            Example(move || {
                let calls = output.clone();
                let activated = hit.clone();
                BarChart::new("extremes", 0..100)
                    .series("Y", |&i| match i {
                        2 => -9,
                        3 => 8,
                        _ => 1,
                    })
                    .bar_fill_by_row(
                        |i| *i,
                        move |&i, bar| {
                            assert_eq!(bar.index, i);
                            calls.borrow_mut().push(i);
                            if bar.positive { gpui::white() } else { gpui::black() }
                        },
                    )
                    .aggregate_bars(aggregate)
                    .on_activate(move |item, _, _| activated.set(Some(item.index)))
                    .y_domain(-10, 10)
                    .x_axis(false)
                    .y_axis(false)
                    .grid(false)
                    .w(px(10.))
                    .h(px(104.))
            })
        });
        cx.simulate_scale_factor_change(1.);
        cx.update(|w, cx| {
            seen.borrow_mut().clear();
            redraw(w, cx);
        });
        assert_eq!(seen.borrow().len(), if aggregate { 11 } else { 100 });
        if aggregate {
            assert_eq!(&seen.borrow()[..2], &[2, 3]);
            let negative = cx.update(|w, _| quads(gpui::black(), w)[0]);
            cx.simulate_click(negative.center(), Modifiers::default());
            assert_eq!(clicked.get(), Some(2));
        }
    }
}

#[test]
fn native_background_survives_the_fill_and_paint_pipeline() {
    use gpui::{ColorSpace, linear_color_stop, linear_gradient};
    let gradient = linear_gradient(
        37.,
        linear_color_stop(gpui::black(), 0.2),
        linear_color_stop(gpui::white(), 0.7),
    )
    .color_space(ColorSpace::Oklab);
    assert_eq!(ChartFill::from(gradient).base(), gradient);
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            BarChart::new_static([1, 2])
                .series_with_fill("A", gradient, |&v| v)
                .bar_fill(move |_| gradient)
                .size(px(180.))
        })
    });
    cx.update(|w, cx| {
        redraw(w, cx);
        assert!(w.painted_quads().iter().any(|q| q.background == gradient));
    });
}

#[cfg(feature = "decimal")]
#[test]
fn a_fractional_viewport_includes_both_ends_and_a_selected_duplicate() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, cx| {
        let view = crate::ChartViewport::new(10.1, 10.2, cx);
        let data: Vec<_> = (90..=110).flat_map(|d| [(d, "a"), (d, "b")]).collect();
        Example(move || {
            LineChart::new_visible("ends", &data, (10.1, 10.2), |r| crate::Decimal::new(r.0, 1))
                .label(|r| format!("{}-{}", r.0, r.1))
                .series("Y", |r| r.0)
                .selected(Some(25))
                .viewport(&view)
                .x_axis(false)
                .y_axis(false)
                .size(px(300.))
                .into_any_element()
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    assert_eq!(datum(cx).as_deref(), Some("102-b: Y 102"));
}

#[test]
fn a_noop_fill_preserves_dense_geometry_at_fractional_scale() {
    fn geometry(callback: bool) -> Vec<Bounds<Pixels>> {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(move |_, _| {
            Example(move || {
                let chart = BarChart::new_static(0..2048)
                    .series("Value", |i| (i / 9) % 20 + 1)
                    .y_domain(0, 24)
                    .w(px(178.5))
                    .h(px(120.));
                if callback { chart.bar_fill(|m| m.fill) } else { chart }
            })
        });
        cx.simulate_scale_factor_change(1.5);
        cx.update(|w, cx| {
            redraw(w, cx);
            quads(cx.theme().chart_1, w)
        })
    }
    let plain = geometry(false);
    assert!(!plain.is_empty());
    assert_eq!(geometry(true), plain);
}

#[test]
fn chart_theme_separates_bar_values_from_ticks_and_keeps_color_overrides() {
    let mut app = themed_app();
    let mode = Rc::new(Cell::new(0));
    let read = mode.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let bars = BarChart::new_static([9])
                .label(|_| "A")
                .x_axis(true)
                .series("Rate", |&v| v)
                .value_labels(true)
                .underline()
                .size(px(140.));
            match read.get() {
                0 => bars,
                1 => bars.text_color(gpui::blue()),
                _ => bars.text_color(gpui::blue()).label_color(|_| gpui::red()),
            }
        })
    });
    cx.update(|w, cx| {
        let theme = cx.theme();
        let cases = [
            (theme.foreground, theme.muted_foreground),
            (gpui::blue(), gpui::blue()),
            (gpui::red(), gpui::blue()),
        ];
        for (i, (value, tick)) in cases.into_iter().enumerate() {
            mode.set(i);
            redraw(w, cx);
            let mut lines = w.painted_underlines();
            lines.sort_by_key(|line| line.bounds.top());
            assert_eq!(lines.len(), 2);
            assert_eq!((lines[0].color, lines[1].color), (value, tick));
        }
    });
}

#[test]
fn chart_theme_spacing_updates_grouped_bars_and_retained_sankey_nodes() {
    let mut app = themed_app();
    let manual = Rc::new(Cell::new(false));
    let read = manual.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let bars = BarChart::new_static([1])
                .series("A", |&v| v)
                .series("B", |&v| v)
                .w(px(200.))
                .h(px(80.));
            let flow = SankeyChart::new("flow-gap", [("X", "Z"), ("Y", "Z")])
                .source(|r| r.0)
                .target(|r| r.1)
                .value(|_| 1)
                .w(px(200.))
                .h(px(100.));
            let (bars, flow) = if read.get() {
                (bars.bar_gap(px(0.)), flow.node_gap(px(4.)))
            } else {
                (bars, flow)
            };
            div().flex().flex_col().child(bars).child(flow)
        })
    });
    let check = |w: &mut Window, cx: &mut App, bars, nodes| {
        redraw(w, cx);
        let theme = cx.theme();
        let first = quads(theme.chart_1, w);
        let second = quads(theme.chart_2, w);
        assert_eq!(second[0].left() - first[0].right(), px(bars));
        // Two equal sources share the column after subtracting the node gap.
        assert_eq!(first[1].size.height, (px(100.) - px(nodes)) / 2.);
    };
    cx.update(|w, cx| {
        check(w, cx, 2., 12.);
        treen_theme::ThemeConfig::from_json(r#"{"tokens":{"spacing":{"s2":6,"s12":20}}}"#)
            .unwrap()
            .resolve()
            .unwrap()
            .install(cx);
        check(w, cx, 6., 20.);
        manual.set(true);
        check(w, cx, 0., 4.);
    });
}

#[test]
fn chart_theme_focus_and_tooltip_follow_metrics_and_window_scale() {
    let mut app = themed_app();
    app.update(|cx| {
        treen_theme::ThemeConfig::from_json(
            r#"{"tokens":{"metrics":{"focus_ring_width":3},"spacing":{"s2":4},
                "typography":{"small":{"font_size":16,"line_height":1.5}}}}"#,
        )
        .unwrap()
        .resolve()
        .unwrap()
        .install(cx);
    });
    let (_, cx) = app.add_window_view(|w, _| {
        w.set_rem_size(px(20.));
        Example(|| {
            BarChart::new("focus-theme", [1])
                .series("A", |&v| v)
                .legend(false)
                .x_axis(false)
                .y_axis(false)
                .w(px(300.))
                .h(px(150.))
        })
    });
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "right");
    cx.update(|w, cx| {
        let theme = cx.theme();
        let ring = theme.ring.opacity(0.5);
        assert_eq!(
            bordered(ring, w),
            [Bounds::new(point(px(13.), px(3.)), size(px(314.), px(164.)))]
        );
        let quads = w.painted_quads();
        let border = quads.iter().find(|q| q.border_color == ring).unwrap();
        assert_eq!(border.border_widths.top.as_f32() / w.scale_factor(), 3.);
        let tooltip = bordered(theme.border.opacity(0.5), w);
        // One 20 px line at 1.5 leading, vertical padding and a border.
        assert_eq!(tooltip[0].size, size(px(160.), px(44.)));
    });
}

#[test]
fn bar_end_labels_are_drawn_for_every_visible_bar_even_when_they_overlap() {
    // Exercise the reported margin, an exact fit, and narrower slots.
    for (slack, values) in [
        (28.41 - 26.47, [8, 46, 46, 9]),
        (0., [46, 8, 9, 46]),
        (-0.06, [8, 12, 46, 9]),
        (-4., [46, 46, 46, 46]),
    ] {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(move |w, _| {
            let font = px(14.);
            let width = crate::chart::parts::Shaper::new(w)
                .sized(Some(font))
                .measure(&"46%".into(), w.text_system())
                .width;
            let band = width + px(slack);
            // Keep the frame on whole device pixels at every tested scale,
            // then use fractional insets to get the requested band width.
            let frame = band.ceil() * values.len() as f32;
            let inset = (frame - band * values.len() as f32) / 2.;
            Example(move || {
                BarChart::new_static(values)
                    .series("Rate", |&n| n)
                    .value_labels(true)
                    .value_format(|v| format!("{v}%"))
                    .y_domain(0, 46)
                    .x_axis(false)
                    .y_axis(false)
                    .grid(false)
                    .text_size(font)
                    .underline()
                    .bar_ratio(1.)
                    .bar_outer_padding(inset)
                    .w(frame)
                    .h(px(160.))
            })
        });
        for scale in [1., 1.5, 2.] {
            cx.simulate_scale_factor_change(scale);
            cx.update(|w, cx| {
                redraw(w, cx);
                // Underlines expose the labels that actually reached GPUI paint.
                let lines = w.painted_underlines();
                assert_eq!(lines.len(), values.len(), "{values:?}, slack {slack}, scale {scale}");
                if values[1] == values[2] {
                    assert_eq!(lines[1].bounds.intersects(&lines[2].bounds), slack < 0.);
                } else {
                    assert!(lines[1].bounds.top() > lines[2].bounds.top());
                }
            });
        }
    }
}

#[test]
fn batched_bar_gradients_match_individual_fills_and_keep_row_hits() {
    let mut app = themed_app();
    let samples = Rc::new(RefCell::new(Vec::new()));
    let expected = samples.clone();
    let clicked = Rc::new(Cell::new(None));
    let hit = clicked.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let samples = samples.clone();
            let hit = hit.clone();
            BarChart::new("gradients", 0..192)
                .series("Y", |&i| 15 + i % 64)
                .bar_fill(move |mark| {
                    // Vary the span and clipping point even when both colors repeat.
                    let i = mark.index;
                    let base = gpui::black().opacity(if i % 8 < 4 { 0.25 } else { 0.75 });
                    let tip = if i % 6 < 3 { gpui::white() } else { gpui::red() };
                    let stop = if i.is_multiple_of(2) { 80. } else { 100. };
                    let fill = mark.gradient_between((0., base), (stop, tip));
                    samples.borrow_mut().push((mark.bounds.center(), fill.base()));
                    fill
                })
                .on_activate(move |item, _, _| hit.set(Some(item.index)))
                .bar_radius(px(0.))
                .y_domain(0, 100)
                .x_axis(false)
                .y_axis(false)
                .grid(false)
                .w(px(384.))
                .h(px(204.))
        })
    });
    cx.simulate_scale_factor_change(2.);
    let centers = cx.update(|w, cx| {
        expected.borrow_mut().clear();
        redraw(w, cx);
        let expected = expected.borrow();
        assert_eq!(expected.len(), 192);
        let mut gradients = w
            .painted_quads()
            .into_iter()
            .filter(|q| q.background.as_solid().is_none());
        for (i, (_, background)) in expected.iter().enumerate() {
            assert_eq!(gradients.next().unwrap().background, *background, "row {i}");
        }
        assert!(gradients.next().is_none());
        [0, 95, 191].map(|i| (i, expected[i].0))
    });
    for (i, center) in centers {
        cx.simulate_click(center, Modifiers::default());
        assert_eq!(clicked.get(), Some(i));
    }
}

#[test]
fn shared_dense_ramps_use_painted_edges_but_keep_each_hit_and_keyboard_row() {
    use gpui::Along as _;
    for direction in [
        BarDirection::Up,
        BarDirection::Down,
        BarDirection::Right,
        BarDirection::Left,
    ] {
        let horizontal = matches!(direction, BarDirection::Right | BarDirection::Left);
        let mut app = themed_app();
        let clicked = Rc::new(Cell::new(None));
        let hit = clicked.clone();
        let (_, cx) = app.add_window_view(move |_, _| {
            Example(move || {
                let hit = hit.clone();
                // Every column has a distinct source maximum but one painted height.
                let bars = BarChart::new("ramp", 0..48)
                    .label(|i| i.to_string())
                    .series("Y", |&i| 50. + f64::from(i) / 1000.)
                    .direction(direction)
                    .bar_fill(|m| m.gradient_between((0., gpui::black()), (100., gpui::white())))
                    .on_activate(move |item, _, _| hit.set(Some(item.index)))
                    .y_domain(0, 100)
                    .grid(false)
                    .x_axis(false)
                    .y_axis(false);
                if horizontal {
                    bars.w(px(100.)).h(px(8.))
                } else {
                    bars.w(px(8.)).h(px(104.))
                }
            })
        });
        cx.simulate_accessibility_activation();
        for scale in [1., 1.5, 2.] {
            cx.simulate_scale_factor_change(scale);
            let bounds = cx.update(|w, cx| {
                redraw(w, cx);
                let mut marks = w
                    .painted_quads()
                    .into_iter()
                    .filter(|q| q.background.as_solid().is_none());
                let mark = marks.next().expect("missing gradient");
                assert!(marks.next().is_none());
                let grey = gpui::opaque_grey(0.5, 1.);
                let (a, b) = match direction {
                    BarDirection::Up | BarDirection::Right => (gpui::black(), grey),
                    BarDirection::Down | BarDirection::Left => (grey, gpui::black()),
                };
                let expected = gpui::linear_gradient(
                    if horizontal { 90. } else { 0. },
                    gpui::linear_color_stop(a, 0.),
                    gpui::linear_color_stop(b, 1.),
                );
                assert_eq!(mark.background, expected);
                mark.bounds.map(|v| px(v.as_f32() / scale))
            });
            let axis = if horizontal {
                gpui::Axis::Vertical
            } else {
                gpui::Axis::Horizontal
            };
            assert_eq!(bounds.size.along(axis), px(8.));
            let count = (8. * scale) as usize;
            for pixel in [0, count / 2, count - 1] {
                let at = bounds
                    .center()
                    .apply_along(axis, |_| bounds.origin.along(axis) + px((pixel as f32 + 0.5) / scale));
                clicked.set(None);
                cx.simulate_click(at, Modifiers::default());
                assert_eq!(clicked.get(), Some((pixel + 1) * (48 / count) - 1));
            }
        }
        focus_chart(cx);
        press(cx, "home");
        assert!(datum(cx).unwrap().starts_with("0: Y "));
        press(cx, if horizontal { "down" } else { "right" });
        assert!(datum(cx).unwrap().starts_with("1: Y "));
    }
}

#[test]
fn dense_gradients_preserve_color_changes_gaps_and_per_bar_coordinates() {
    for (case, count) in [
        ("colors", 2),
        ("stops", 2),
        ("gap", 2),
        ("diagonal", 8),
        ("across", 8),
        ("along", 1),
        ("native", 8),
        ("uniform", 1),
        ("minimum", 8),
        ("outside", 8),
    ] {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(move |_, _| {
            Example(move || {
                let bars = BarChart::new_static(0..48);
                let bars = if case == "uniform" {
                    bars.series_with_fill("Y", ChartFill::gradient(gpui::black(), gpui::white(), 0.), |_| 50.)
                } else {
                    bars.series("Y", |&i| {
                        if case == "gap" && (18..30).contains(&i) {
                            f64::NAN
                        } else {
                            50.
                        }
                    })
                    .bar_fill(move |m| {
                        let (a, b) = (gpui::black(), gpui::white());
                        match case {
                            "diagonal" => ChartFill::gradient(a, b, 45.),
                            "across" => ChartFill::gradient(a, b, 90.),
                            "along" => m.gradient(a, b),
                            "stops" => m.gradient_between((0., a), (if m.index >= 24 { 80. } else { 100. }, b)),
                            "outside" => m.gradient_between((0., a), (120., b)),
                            "native" => gpui::linear_gradient(
                                30.,
                                gpui::linear_color_stop(a, 0.),
                                gpui::linear_color_stop(b, 1.),
                            )
                            .into(),
                            _ => m.gradient_between(
                                (0., a),
                                (
                                    100.,
                                    if case == "colors" && m.index >= 24 {
                                        b.opacity(0.5)
                                    } else {
                                        b
                                    },
                                ),
                            ),
                        }
                    })
                };
                bars.min_length(px(if case == "minimum" { 60. } else { 0. }))
                    .y_domain(0, 100)
                    .grid(false)
                    .x_axis(false)
                    .y_axis(false)
                    .w(px(8.))
                    .h(px(104.))
            })
        });
        cx.simulate_scale_factor_change(1.);
        cx.update(|w, cx| {
            redraw(w, cx);
            let marks: Vec<_> = w
                .painted_quads()
                .into_iter()
                .filter(|q| q.background.as_solid().is_none())
                .collect();
            assert_eq!(marks.len(), count, "{case}");
            let width: f32 = marks.iter().map(|m| m.bounds.size.width.as_f32()).sum();
            assert_eq!(width, if case == "gap" { 6. } else { 8. }, "{case}");
        });
    }
}
