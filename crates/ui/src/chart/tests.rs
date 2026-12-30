use super::parts::{plain, row_key};
use super::{
    AreaChart, BarChart, CandlestickChart, ChartFill, ChartView, LineChart, PieChart, RadarChart, SankeyChart,
    SegmentedBar,
};
use crate::ActiveTheme as _;
use crate::tests::{accessibility_nodes, press, themed_app};
use gpui::{
    App, Bounds, Context, Hsla, InteractiveElement as _, IntoElement, Modifiers, ParentElement, Pixels, Render, Styled,
    VisualTestContext, Window, div, point, px, size,
};

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Bars { stacked: bool },
    Lines,
    Areas,
    Candles,
    Pie,
    Radar,
    Flow,
}

struct Board {
    shape: Shape,
    rows: Vec<(&'static str, f64, f64)>,
    axes: bool,
    interactive: bool,
}

impl Board {
    fn new(shape: Shape) -> Self {
        Self {
            shape,
            rows: vec![("Jan", 1., 3.), ("Feb", 2., 1.), ("Mar", 4., 2.), ("Apr", 3., 4.)],
            axes: false,
            interactive: true,
        }
    }
}

// Every chart shares the same builder, so configure them through one macro.
macro_rules! configured {
    ($chart:expr, $board:expr) => {
        $chart
            .accessibility_label("Visits")
            .label(|row| row.0)
            .series("Desktop", |row| row.1)
            .series("Mobile", |row| row.2)
            .x_axis($board.axes)
            .y_axis($board.axes)
            .legend(false)
            .interactive($board.interactive)
            .w(px(400.))
            .h(px(204.))
            .into_any_element()
    };
}

impl Render for Board {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let rows = &self.rows;
        let chart = match self.shape {
            Shape::Bars { stacked } => {
                let chart = BarChart::new("chart", rows);
                configured!(if stacked { chart.stacked() } else { chart }, self)
            }
            Shape::Lines => configured!(LineChart::new("chart", rows).linear().dots(), self),
            Shape::Areas => configured!(AreaChart::new("chart", rows).stacked(), self),
            Shape::Candles => CandlestickChart::new("chart", rows)
                .accessibility_label("Visits")
                .label(|row| row.0)
                .open(|row| row.1)
                .close(|row| row.2)
                .high(|row| row.1.max(row.2) + 1.)
                .low(|row| row.1.min(row.2) - 1.)
                .x_axis(false)
                .y_axis(false)
                .w(px(400.))
                .h(px(204.))
                .into_any_element(),
            Shape::Pie => PieChart::new("chart", rows)
                .accessibility_label("Visits")
                .label(|row| row.0)
                .value(|row| row.1)
                .legend(false)
                .w(px(400.))
                .h(px(208.))
                .into_any_element(),
            Shape::Radar => RadarChart::new("chart", rows)
                .accessibility_label("Visits")
                .label(|row| row.0)
                .series("Desktop", |row| row.1)
                .series("Mobile", |row| row.2)
                .legend(false)
                .w(px(400.))
                .h(px(204.))
                .into_any_element(),
            Shape::Flow => {
                let links = [
                    ("Search", "Home", 6.),
                    ("Direct", "Home", 4.),
                    ("Home", "Paid", 7.),
                    ("Home", "Left", 3.),
                ];
                SankeyChart::new("chart", links.as_slice())
                    .accessibility_label("Visits")
                    .source(|link| link.0)
                    .target(|link| link.1)
                    .value(|link| link.2)
                    .node_gap(px(4.))
                    .w(px(400.))
                    .h(px(204.))
                    .into_any_element()
            }
        };
        div().pt(px(10.)).pl(px(20.)).child(chart)
    }
}

fn redraw(window: &mut Window, cx: &mut App) {
    window.refresh();
    window.draw(cx).clear(cx);
}

/// Logical bounds of every quad painted in one color, in paint order.
fn quads(color: Hsla, window: &Window) -> Vec<Bounds<Pixels>> {
    let mut bounds = Vec::new();
    for quad in window.painted_quads() {
        let quad_bounds = quad.bounds.map(|v| px(v.as_f32() / window.scale_factor()));
        // GPUI splits a rounded quad into an interior and edge strips that share its bounds.
        if quad.background.as_solid() == Some(color) && !bounds.contains(&quad_bounds) {
            bounds.push(quad_bounds);
        }
    }
    bounds
}

/// Logical bounds of each bordered quad, such as the tooltip panel.
fn bordered(color: Hsla, window: &Window) -> Vec<Bounds<Pixels>> {
    let mut bounds = Vec::new();
    for quad in window.painted_quads() {
        let quad_bounds = quad.bounds.map(|v| px(v.as_f32() / window.scale_factor()));
        if quad.border_color == color && quad.border_widths.top.as_f32() > 0. && !bounds.contains(&quad_bounds) {
            bounds.push(quad_bounds);
        }
    }
    bounds
}

fn focus_chart(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.focus_next(cx);
        redraw(window, cx);
    });
}

fn datum(cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|window, _| {
        accessibility_nodes(window)
            .values()
            .map(|node| &node["aria"])
            .find(|aria| aria["role"] == "ListItem")
            .map(|aria| aria["label"].as_str().unwrap().to_owned())
    })
}

struct Example<F>(F);

impl<E: IntoElement, F: Fn() -> E + 'static> Render for Example<F> {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().pt(px(10.)).pl(px(20.)).child((self.0)())
    }
}

#[test]
fn panel_clones_keep_independent_gpui_styles() {
    use gpui::StyleRefinement;

    let app = themed_app();
    let panel = app.update(|cx| ChartView::new((), |_, _| div().into_any_element(), cx));
    let defaults = StyleRefinement::default().w_full();
    let mut fixed = panel.clone().w(px(360.)).h(px(200.)).max_w(px(300.));
    let mut fluid = fixed.clone().size_full().flex_1().min_w_0();
    assert_eq!(
        fluid.style(),
        &StyleRefinement::default()
            .size_full()
            .max_w(px(300.))
            .flex_1()
            .min_w_0()
    );
    assert_eq!(fixed.style(), &defaults.clone().w(px(360.)).h(px(200.)).max_w(px(300.)));
    assert_eq!(panel.clone().style(), &defaults);
}

#[test]
fn slice_charts_keep_gpui_size_constraints_and_auto_bar_height() {
    use gpui::StyleRefinement;

    let mut pie = PieChart::new("pie", [1, 2]).size_full().max_w(px(240.)).p(px(4.));
    assert_eq!(
        pie.style(),
        &StyleRefinement::default().size_full().max_w(px(240.)).p(px(4.))
    );
    let mut bar = SegmentedBar::new("bar", [1, 2]).w_full().max_w(px(180.)).flex_none();
    assert_eq!(
        bar.style(),
        &StyleRefinement::default().h_auto().w_full().max_w(px(180.)).flex_none()
    );
}

#[test]
fn equal_axes_share_labels_and_release_them_after_layout() {
    use super::parts::Labels;
    use gpui::ElementId;
    use std::rc::Rc;

    let app = themed_app();
    app.update(|cx| {
        let axis = || vec!["A".into(), "B".into(), "".into()];
        let labels = Labels::shared(axis(), cx);
        let first = Rc::downgrade(&labels);
        let duplicate = Labels::shared(axis(), cx);
        assert!(Rc::ptr_eq(&labels, &duplicate));
        let other = Labels::shared(vec!["A".into(), "C".into(), "".into()], cx);
        assert_eq!(row_key(&other, &[])(1), Some(ElementId::from("C")));
        assert_eq!(row_key(&duplicate, &[])(1), Some(ElementId::from("B")));
        let id = row_key(&labels, &["i".into(), "j".into(), "k".into()])(1);
        drop((labels, duplicate));
        assert!(first.upgrade().is_none());
        assert_eq!(id, Some(ElementId::from("j")));
    });
}

#[test]
fn keyboard_keys_preserve_unicode_empty_and_duplicate_labels() {
    use super::parts::Labels;
    use gpui::{ElementId, SharedString};

    let app = themed_app();
    app.update(|cx| {
        let names = ["", "春", "Q2", "a\0b", "Q2", "🎉", "été", "a\nb", "", "冬"];
        let labels = Labels::shared(names.iter().copied().map(SharedString::from).collect(), cx);
        let key = row_key(&labels, &[]);
        for (i, name) in names.into_iter().enumerate() {
            assert_eq!(key(i), (!name.is_empty()).then(|| ElementId::from(name)));
        }
        assert_eq!(key(names.len()), None);

        // The same text split across different categories must produce different keys.
        let mut changed = names;
        changed[0] = "春";
        changed[1] = "";
        let changed = Labels::shared(changed.into_iter().map(SharedString::from).collect(), cx);
        let keys = row_key(&changed, &[]);
        assert_eq!(keys(0), key(1));
        assert_eq!(keys(1), None);
        assert_eq!(key(0), None);
    });
}

#[test]
fn cached_panels_only_read_rows_on_cursor_or_data_changes() {
    use std::{cell::Cell, rc::Rc};

    struct Reading(i32);
    let calls = Rc::new([const { Cell::new(0) }; 3]);
    let tooltip = Rc::new(Cell::new(None));
    let mut app = themed_app();
    let panels: [_; 3] = app.update(|cx| {
        std::array::from_fn(|index| {
            let calls = calls.clone();
            let tooltip = tooltip.clone();
            ChartView::new(
                [Reading(1), Reading(2)],
                move |rows, _| {
                    let tooltip = tooltip.clone();
                    // A view supplies its own ID scope, even with identical chart IDs.
                    LineChart::new("reading", rows)
                        .series("Total", |row| {
                            calls[index].set(calls[index].get() + 1);
                            row.0
                        })
                        .x_axis(false)
                        .y_axis(false)
                        .value_format(move |value| {
                            tooltip.set(Some((index, value)));
                            value.to_string()
                        })
                        .size_full()
                        .into_any_element()
                },
                cx,
            )
            .w(px(180.))
            .h(px(120.))
        })
    });
    let children = panels.clone();
    let (host, cx) = app.add_window_view(move |_, _| Example(move || div().flex().children(children.clone())));
    cx.update(redraw);
    let take = || calls.each_ref().map(Cell::take);
    take();
    // Dispatch real events. A forced redraw here would invalidate every panel.
    let hover = |cx: &mut VisualTestContext, x| {
        cx.simulate_mouse_move(point(px(x), px(55.)), None, Modifiers::default());
        take()
    };
    assert_eq!(hover(cx, 55.), [2, 0, 0]);
    assert_eq!(hover(cx, 56.), [0, 0, 0]);
    assert_eq!(hover(cx, 160.), [2, 0, 0]);
    assert_eq!(tooltip.take(), Some((0, 2.)));
    host.update(cx, |_, cx| cx.notify());
    assert_eq!(take(), [0, 0, 0]);
    cx.update(|_, cx| panels[0].set_data([Reading(3), Reading(7)], cx));
    assert_eq!(take(), [2, 0, 0]);
    assert_eq!(tooltip.take(), Some((0, 7.)));
    assert_eq!(hover(cx, 240.), [2, 2, 0]);
    assert_eq!(tooltip.take(), Some((1, 1.)));
    assert_eq!(hover(cx, 240.), [0, 0, 0]);
    assert_eq!(hover(cx, 600.), [0, 2, 0]);
    assert_eq!(tooltip.take(), None);
    cx.update(|window, _| window.refresh());
    assert_eq!(take(), [2, 2, 2]);
}

#[test]
fn cached_panel_follows_occlusion_under_a_stationary_pointer() {
    use std::{cell::Cell, rc::Rc};

    struct Page {
        covered: bool,
        panels: [ChartView<()>; 3],
    }
    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let row = div().relative().size_full().flex().children(self.panels.clone());
            if self.covered {
                row.child(div().absolute().inset_0().occlude())
            } else {
                row
            }
        }
    }

    let builds = Rc::new([const { Cell::new(0) }; 3]);
    let mut app = themed_app();
    let (page, cx) = app.add_window_view({
        let builds = builds.clone();
        move |_, cx| Page {
            covered: false,
            panels: std::array::from_fn(|i| {
                let builds = builds.clone();
                ChartView::new(
                    (),
                    move |_, _| {
                        builds[i].set(builds[i].get() + 1);
                        if i == 2 {
                            return SegmentedBar::new("track", [("A", 1), ("B", 2), ("C", 3)])
                                .label(|row| row.0)
                                .value(|row| row.1)
                                .w_full()
                                .h(px(16.))
                                .into_any_element();
                        }
                        if i == 1 {
                            return PieChart::new("shares", [1, 2, 3])
                                .donut()
                                .value(|v| *v)
                                .tooltip_content(|tip, _, _| div().child(tip.rows[0].formatted.clone()))
                                .legend(false)
                                .size_full()
                                .into_any_element();
                        }
                        BarChart::new("visits", [1, 2, 3])
                            .series("Visits", |n| *n)
                            .size_full()
                            .into_any_element()
                    },
                    cx,
                )
                .w(px(240.))
                .h(px(160.))
            }),
        }
    });
    let tips = |cx: &mut VisualTestContext| cx.update(|w, cx| bordered(cx.theme().border.opacity(0.5), w).len());
    let cover = |covered, cx: &mut VisualTestContext| {
        page.update(cx, |page, cx| {
            page.covered = covered;
            cx.notify();
        });
        // A full window refresh would mask the problem by bypassing all caches.
        cx.run_until_parked();
    };
    cx.update(redraw);
    cx.simulate_mouse_move(point(px(95.), px(75.)), None, Modifiers::default());
    assert_eq!(tips(cx), 1);
    let sibling = builds[1].get();
    cover(true, cx);
    assert_eq!(tips(cx), 0);
    let hidden = builds[0].get();
    cover(true, cx);
    assert_eq!(builds[0].get(), hidden);
    cover(false, cx);
    assert_eq!(tips(cx), 1);
    assert_eq!(builds[1].get(), sibling);

    // The second panel has never been under the pointer. Enter behind
    // the overlay, then uncover it without dispatching a mouse move.
    cover(true, cx);
    cx.simulate_mouse_move(point(px(420.), px(80.)), None, Modifiers::default());
    assert_eq!(tips(cx), 0);
    let first = builds[0].get();
    cover(false, cx);
    assert_eq!(tips(cx), 1);
    assert_eq!(builds[0].get(), first);
    cover(true, cx);
    assert_eq!(tips(cx), 0);
    cover(false, cx);
    assert_eq!(tips(cx), 1);

    // A fixed-height track uses the root hitbox until keyboard focus
    // adds a ring and moves the plot into its own layout box.
    let track = point(px(520.), px(8.));
    cx.simulate_mouse_move(track, None, Modifiers::default());
    assert_eq!(tips(cx), 1);
    cover(true, cx);
    assert_eq!(tips(cx), 0);
    cover(false, cx);
    assert_eq!(tips(cx), 1);
    cx.simulate_click(track, Modifiers::default());
    press(cx, "end");
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    assert_eq!(datum(cx).as_deref(), Some("C: 3 (50%)"));
}

#[test]
fn cached_chart_refreshes_destinations_between_rapid_keys_and_after_blur() {
    use crate::tests::dispatch_key;

    let mut app = themed_app();
    let panel = app.update(|cx| {
        ChartView::new(
            vec!["A", "B", "C", "D", "E"],
            |rows, _| {
                BarChart::new("visits", rows)
                    .label(|name| **name)
                    .series("Visits", |_| 1)
                    .into_any_element()
            },
            cx,
        )
    });
    let child = panel.clone();
    let (_, cx) = app.add_window_view(move |_, _| Example(move || child.clone()));
    cx.update(redraw);
    // Do not force a draw or turn off subtree caching between keystrokes.
    cx.update(|window, cx| {
        window.focus_next(cx);
        for key in ["end", "escape", "right", "right", "right", "right", "left"] {
            dispatch_key(key, window, cx);
        }
        window.blur(cx);
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    assert_eq!(datum(cx), None);
    cx.update(|_, cx| panel.set_data(vec!["D", "C", "B", "A"], cx));
    focus_chart(cx);
    assert_eq!(datum(cx).as_deref(), Some("C: Visits 1"));
    press(cx, "right");
    assert_eq!(datum(cx).as_deref(), Some("B: Visits 1"));
    // Removing the selection while blurred must clear it even if it later returns.
    cx.update(|w, cx| w.blur(cx));
    cx.update(|_, cx| panel.set_data(vec!["D", "C", "A"], cx));
    cx.update(|_, cx| panel.set_data(vec!["D", "C", "B", "A"], cx));
    focus_chart(cx);
    assert_eq!(datum(cx), None);
}

#[test]
fn cached_panel_tracks_the_focused_row_across_replacements() {
    let mut app = themed_app();
    let panel = app.update(|cx| {
        ChartView::new(
            vec![(1usize, "A", 42), (2, "B", 17)],
            |rows, _| {
                BarChart::new("visits", rows)
                    .row_id(|r| r.0)
                    .label(|r| r.1)
                    .series("Visits", |r| r.2)
                    .into_any_element()
            },
            cx,
        )
    });
    let child = panel.clone();
    let (host, cx) = app.add_window_view(move |_, _| Example(move || child.clone()));
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "end");
    // Switching from replay to a fresh accessibility tree must not lose focus.
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    assert_eq!(datum(cx).as_deref(), Some("B: Visits 17"));
    host.update(cx, |_, cx| cx.notify());
    assert_eq!(datum(cx).as_deref(), Some("B: Visits 17"));
    cx.update(|_, cx| panel.set_data(vec![(2, "Updated", 23), (1, "A", 42)], cx));
    assert_eq!(datum(cx).as_deref(), Some("Updated: Visits 23"));
    cx.update(|_, cx| panel.set_data(vec![(1, "A", 42)], cx));
    assert_eq!(datum(cx), None);
    press(cx, "home");
    assert_eq!(datum(cx).as_deref(), Some("A: Visits 42"));
}

#[test]
fn borrowed_non_clone_rows_and_native_counts_follow_updates() {
    struct Day {
        name: &'static str,
        visits: usize,
        bytes: u64,
    }

    struct Report(Vec<Day>);

    impl Render for Report {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let chart = BarChart::new("days", &self.0)
                .label(|d| d.name)
                .series("Visits", |d| d.visits)
                .series("Bytes", |d| d.bytes)
                .target("Goal", |_| 80_i64);
            div().child(chart)
        }
    }

    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| {
        Report(vec![Day {
            name: "Fri",
            visits: 5,
            bytes: 1234,
        }])
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "home");
    assert_eq!(datum(cx).as_deref(), Some("Fri: Visits 5, Bytes 1,234, Goal 80"));
    view.update(cx, |report, cx| {
        report.0[0].visits = 8;
        cx.notify();
    });
    cx.update(redraw);
    assert_eq!(datum(cx).as_deref(), Some("Fri: Visits 8, Bytes 1,234, Goal 80"));
}

#[test]
fn candles_release_the_borrowed_rows_before_layout() {
    use std::cell::Cell;

    struct Price {
        day: String,
        open: i32,
        close: i32,
    }

    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            let prices = vec![Price {
                day: "Mon".into(),
                open: 2,
                close: 5,
            }];
            let reads = Cell::new(0);
            let chart = CandlestickChart::new("prices", &prices)
                .label(|p| p.day.clone())
                .open(|p| {
                    reads.set(reads.get() + 1);
                    p.open
                })
                .high(|p| p.close + 1)
                .low(|p| p.open - 1)
                .close(|p| p.close)
                .size(px(200.))
                .into_any_element();
            assert_eq!(reads.get(), prices.len());
            drop(prices);
            chart
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "home");
    assert_eq!(datum(cx).as_deref(), Some("Mon: Open 2, High 6, Low 1, Close 5"));
}

#[test]
fn all_charts_accept_the_same_accessibility_format_and_interaction_options() {
    macro_rules! check {
        ($chart:ident, $field:ident) => {{
            let options = $chart::new("visits", [1])
                .accessibility_label("Visits")
                .value_format(|n| format!("{n} visits"))
                .tooltip_content(|_, _, _| div())
                .appear(true)
                .tab_stop(false)
                .interactive(false)
                .$field;
            assert_eq!(options.name.as_deref(), Some("Visits"));
            assert_eq!(options.format.unwrap()(3.).as_ref(), "3 visits");
            assert!(!options.interaction.enabled);
            assert!(!options.interaction.tab_stop);
            assert!(options.appear);
            assert!(options.tooltip.is_some());
        }};
    }
    use super::ScatterChart;
    check!(BarChart, plot);
    check!(ScatterChart, plot);
    check!(LineChart, plot);
    check!(AreaChart, plot);
    check!(CandlestickChart, plot);
    check!(PieChart, parts);
    check!(SegmentedBar, parts);
    check!(RadarChart, plot);
    check!(SankeyChart, flow);
}

#[test]
fn cached_bars_enter_once_from_zero_and_stop_requesting_frames() {
    let mut app = themed_app();
    let (panel, duration) = app.update(|cx| {
        cx.set_reduce_motion(false);
        let chart = ChartView::new(
            [10, -10],
            |data, _| {
                BarChart::new("balances", data)
                    .series("Balance", |row| **row)
                    .y_domain(-10, 10)
                    .grid(false)
                    .x_axis(false)
                    .y_axis(false)
                    .appear(true)
                    .size_full()
                    .into_any_element()
            },
            cx,
        );
        (chart, cx.theme().motion_tokens().duration_enter)
    });
    let child = panel.clone();
    let (_, cx) = app.add_window_view(move |_, _| Example(move || child.clone().w(px(300.)).h(px(200.))));
    cx.update(redraw);
    let bars = |cx: &mut VisualTestContext| cx.update(|w, cx| quads(cx.theme().chart_1, w));
    assert!(bars(cx).is_empty());
    let advance = |cx: &mut VisualTestContext| {
        cx.executor().advance_clock(duration / 2);
        cx.update(|w, cx| assert_eq!(w.simulate_next_frame(cx), 1));
        cx.run_until_parked();
        bars(cx)
    };
    let middle = advance(cx);
    let end = advance(cx);
    assert_eq!((middle.len(), end.len()), (2, 2));
    assert_eq!(middle[0].bottom(), end[0].bottom());
    assert_eq!(middle[1].top(), end[1].top());
    for (growing, full) in middle.iter().zip(&end) {
        assert!(growing.size.height > px(0.) && growing.size.height < full.size.height);
    }
    cx.update(|w, cx| assert_eq!(w.simulate_next_frame(cx), 0));
    cx.update(|_, cx| panel.set_data([-10, 10], cx));
    assert_eq!(bars(cx)[0].size.height, end[1].size.height);
    cx.update(|w, cx| assert_eq!(w.simulate_next_frame(cx), 0));
}

#[test]
fn a_pointer_can_select_a_segment_before_the_reveal_reaches_it() {
    let mut app = themed_app();
    app.update(|cx| cx.set_reduce_motion(false));
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            SegmentedBar::new("track", [("A", 2), ("B", 3)])
                .label(|row| row.0)
                .value(|row| row.1)
                .capacity(10)
                .appear(true)
                .w(px(400.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(|window, cx| {
        redraw(window, cx);
        assert!(quads(cx.theme().chart_2, window).is_empty());
    });
    cx.simulate_mouse_move(point(px(210.), px(16.)), None, Modifiers::default());
    assert_eq!(datum(cx).as_deref(), Some("B: 3 (30%)"));
    cx.simulate_mouse_move(point(px(350.), px(16.)), None, Modifiers::default());
    assert_eq!(datum(cx), None);
    cx.update(|w, cx| {
        assert_eq!(quads(cx.theme().chart_2, w)[0].size.width, px(120.));
    });
}

#[test]
fn reduced_motion_and_keyboard_selection_finish_the_entrance() {
    for reduced in [false, true] {
        let mut app = themed_app();
        app.update(|cx| cx.set_reduce_motion(reduced));
        let (_, cx) = app.add_window_view(|_, _| {
            Example(|| {
                BarChart::new("amount", [5])
                    .series("Amount", |n| *n)
                    .x_axis(false)
                    .y_axis(false)
                    .appear(true)
            })
        });
        cx.simulate_accessibility_activation();
        cx.update(redraw);
        cx.update(|window, cx| {
            assert_eq!(quads(cx.theme().chart_1, window).is_empty(), !reduced);
            assert_eq!(window.simulate_next_frame(cx), usize::from(!reduced));
        });
        focus_chart(cx);
        press(cx, "home");
        assert_eq!(datum(cx).as_deref(), Some("Amount 5"));
        press(cx, "escape");
        cx.update(|window, cx| {
            assert!(!quads(cx.theme().chart_1, window).is_empty());
            window.simulate_next_frame(cx);
            redraw(window, cx);
            assert_eq!(window.simulate_next_frame(cx), 0);
        });
    }
}

#[test]
fn sparkline_defaults_can_be_overridden_individually() {
    let data = [1_usize, 2, 4];
    let chart = LineChart::new("counts", data.as_slice())
        .series("Count", |row| *row)
        .sparkline();
    assert!(!chart.plot.grid && !chart.plot.interaction.enabled);
    assert!(!chart.plot.x_axis && !chart.plot.y_axis);
    assert_eq!(chart.marks.legend, Some(false));
    let chart = chart.interactive(true).legend(true);
    assert!(chart.plot.interaction.enabled);
    assert_eq!(chart.marks.legend, Some(true));
    assert!(!chart.plot.grid);
}

#[test]
fn radar_bounds_ring_count_even_for_untrusted_input() {
    let chart = RadarChart::new("radar", [1, 2, 3]).levels(usize::MAX);
    assert_eq!(chart.plot.levels, super::radar::MAX_LEVELS);
    assert_eq!(chart.levels(0).plot.levels, 1);
}

#[test]
fn plot_labels_and_tick_formatters_accept_platform_line_breaks() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            BarChart::new("bars", [1, 2])
                .label(|_| "Jan\n2026")
                .series("Visits", |v| *v)
                .value_format(|v| format!("{v}\r\nvisits"))
        })
    });
    cx.update(|window, cx| {
        redraw(window, cx);
        let shaper = super::parts::Shaper::new(window);
        let line = shaper.measure(&"一\r\n二\r三\n四".into(), window.text_system());
        let expected = shaper.measure(&"一 二 三 四".into(), window.text_system());
        assert!(std::sync::Arc::ptr_eq(&line, &expected));
        assert_eq!(quads(cx.theme().chart_1, window).len(), 2);
    });
}

#[test]
fn bars_stop_at_the_domain_even_when_zero_is_offscreen() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            BarChart::new("bars", [5., 15., 25.])
                .series("Visits", |v| *v)
                .y_domain(10., 20.)
                .x_axis(false)
                .y_axis(false)
                .w(px(400.))
                .h(px(204.))
        })
    });
    cx.update(|window, cx| {
        redraw(window, cx);
        let color = cx.theme().chart_1;
        let visible = window
            .painted_quads()
            .into_iter()
            .filter(|q| q.background.as_solid() == Some(color))
            .map(|q| q.bounds.intersect(&q.content_mask.bounds))
            .reduce(|a, b| a.union(&b))
            .unwrap()
            .map(|v| px(v.as_f32() / window.scale_factor()));
        assert_eq!((visible.top(), visible.bottom()), (px(12.), px(212.)));
        // The first value lies entirely below the axis.
        assert!(visible.left() > px(150.));
    });
}

#[test]
fn extreme_outliers_do_not_abort_paths_or_place_dots_on_the_boundary() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            let values = [0., 1e40, 0.5, -1e40, 1.];
            div()
                .child(
                    LineChart::new("line", values)
                        .linear()
                        .dots()
                        .y_domain(0, 1)
                        .series("Visits", |v| *v),
                )
                .child(AreaChart::new("area", values).y_domain(0, 1).series("Visits", |v| *v))
        })
    });
    cx.update(redraw);
    cx.update(|window, cx| assert_eq!(quads(cx.theme().chart_1, window).len(), 3));
    focus_chart(cx);
    press(cx, "home");
    cx.update(|window, cx| {
        let dots = bordered(cx.theme().background, window);
        assert_eq!(dots.len(), 1);
        assert_eq!(dots[0].size, size(px(8.), px(8.)));
    });
    press(cx, "right");
    cx.update(|window, cx| assert!(bordered(cx.theme().background, window).is_empty()));
}

#[test]
fn arrows_follow_the_plotted_positions_even_in_rtl_layouts() {
    let mut app = themed_app();
    app.update(|cx| crate::LayoutDirection::Rtl.set_global(cx));
    let (_, cx) = app.add_window_view(|_, _| Board::new(Shape::Lines));
    cx.update(redraw);
    focus_chart(cx);
    let x = |cx: &mut VisualTestContext| cx.update(|window, cx| bordered(cx.theme().background, window)[0].center().x);
    press(cx, "home");
    let start = x(cx);
    press(cx, "right");
    assert!(x(cx) > start);
    press(cx, "left");
    assert_eq!(x(cx), start);
}

#[test]
fn stacked_areas_and_radar_distinguish_missing_values_from_zero() {
    for shape in [Shape::Areas, Shape::Radar] {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(move |_, _| {
            let mut board = Board::new(shape);
            board.rows[1].2 = f64::NAN;
            board.rows[2].2 = 0.;
            board
        });
        cx.simulate_accessibility_activation();
        cx.update(redraw);
        // The gap isolates Jan on an area chart. On a radar, Apr still connects to Jan.
        cx.update(|window, cx| {
            let isolated = quads(cx.theme().chart_2, window);
            assert_eq!(isolated.len(), usize::from(shape == Shape::Areas));
        });
        focus_chart(cx);
        let mobile_dot = |cx: &mut VisualTestContext| {
            cx.update(|window, cx| {
                window.painted_quads().iter().any(|q| {
                    q.background.as_solid() == Some(cx.theme().chart_2)
                        && q.border_color == cx.theme().background
                        && q.border_widths.top.as_f32() > 0.
                })
            })
        };
        press(cx, "home");
        press(cx, "right");
        assert_eq!(datum(cx).as_deref(), Some("Feb: Desktop 2"));
        assert!(!mobile_dot(cx));
        press(cx, "right");
        assert_eq!(datum(cx).as_deref(), Some("Mar: Desktop 4, Mobile 0"));
        assert!(mobile_dot(cx));
    }
}

#[test]
fn incomplete_candles_leave_a_gap_without_rescaling_the_other_prices() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        let mut board = Board::new(Shape::Candles);
        board.rows = vec![("Jan", 1., 3.), ("Feb", 1000., f64::NAN)];
        board
    });
    cx.simulate_accessibility_activation();
    cx.update(|window, cx| {
        redraw(window, cx);
        let candles = quads(cx.theme().success, window);
        assert_eq!(candles.len(), 2);
        assert_eq!(candles[0].size.height, px(200.));
        assert_eq!(candles[0].left(), px(120.));
    });
    focus_chart(cx);
    press(cx, "end");
    assert_eq!(datum(cx).as_deref(), Some("Feb"));
    cx.update(|window, cx| assert!(bordered(cx.theme().border.opacity(0.5), window).is_empty()));
}

#[test]
fn flat_candles_keep_one_pixel_at_the_lower_bound_and_disappear_outside_it() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            CandlestickChart::new("candles", [9., 10., 20., 21.])
                .open(|v| *v)
                .high(|v| *v)
                .low(|v| *v)
                .close(|v| *v)
                .y_domain(10., 20.)
                .x_axis(false)
                .y_axis(false)
                .h(px(204.))
                .w(px(400.))
        })
    });
    cx.update(|window, cx| {
        redraw(window, cx);
        let bodies: Vec<_> = quads(cx.theme().muted_foreground, window)
            .into_iter()
            .filter(|body| body.size.width > px(1.))
            .collect();
        assert_eq!(bodies.len(), 2);
        assert_eq!((bodies[0].top(), bodies[0].bottom()), (px(211.), px(212.)));
        assert_eq!((bodies[1].top(), bodies[1].bottom()), (px(12.), px(13.)));
    });
}

#[test]
fn charts_with_only_missing_values_stay_out_of_the_tab_order() {
    for shape in [Shape::Areas, Shape::Radar, Shape::Candles] {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(move |_, _| {
            let mut board = Board::new(shape);
            board.rows = vec![("Jan", f64::NAN, f64::INFINITY)];
            board
        });
        cx.simulate_accessibility_activation();
        cx.update(redraw);
        focus_chart(cx);
        cx.update(|window, cx| {
            assert!(window.focused(cx).is_none());
            assert!(
                accessibility_nodes(window)
                    .values()
                    .any(|node| node["aria"]["role"] == "Image")
            );
        });
    }
}

#[test]
fn rejected_flow_links_never_create_cursor_stops_or_reserve_space() {
    for empty in [false, true] {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(move |_, _| {
            Example(move || {
                let rejected = [
                    ("X", "Y", 0.),
                    ("Z", "Z", 5.),
                    ("Y", "Z", f64::NAN),
                    ("", "Y", 2.),
                    ("X", "  ", 5.),
                ];
                let valid = (!empty).then_some(("A", "B", 2.));
                SankeyChart::new("flow", rejected.into_iter().chain(valid))
                    .source(|v| v.0)
                    .target(|v| v.1)
                    .value(|v| v.2)
            })
        });
        cx.simulate_accessibility_activation();
        cx.update(redraw);
        focus_chart(cx);
        cx.update(|window, cx| {
            assert_eq!(window.focused(cx).is_none(), empty);
            if !empty {
                assert_eq!(quads(cx.theme().chart_1, window)[0].size.height, px(240.));
            }
        });
        press(cx, "home");
        assert_eq!(datum(cx).as_deref(), (!empty).then_some("A: to B 2"));
        press(cx, "end");
        assert_eq!(datum(cx).as_deref(), (!empty).then_some("B: from A 2"));
    }
}

#[test]
fn a_narrow_flow_still_separates_columns_inside_its_bounds() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            SankeyChart::new("flow", [("A", "B"), ("B", "C")])
                .source(|edge| edge.0)
                .target(|edge| edge.1)
                .value(|_| 2_usize)
                .w(px(60.))
                .node_width(px(80.))
        })
    });
    cx.update(|window, cx| {
        redraw(window, cx);
        let t = cx.theme();
        let [a, b, c] = [t.chart_1, t.chart_2, t.chart_3].map(|color| quads(color, window)[0]);
        assert_eq!(a.left(), px(20.));
        assert!(a.right() < b.left() && b.right() < c.left());
        assert_eq!(c.right(), px(80.));
    });
}

#[test]
fn flow_reuses_the_palette_without_merging_nodes_or_tooltip_entries() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            SankeyChart::new("flow", ["B", "C", "D", "E", "F", "G"])
                .source(|_| "A")
                .target(|name| *name)
                .value(|_| 1)
                .w(px(400.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(|window, cx| {
        redraw(window, cx);
        let first = quads(cx.theme().chart_1, window);
        let second = quads(cx.theme().chart_2, window);
        assert_eq!(first.len(), 2);
        assert_eq!(second.len(), 2);
        assert!(first[0].right() < first[1].left());
        assert!(second[0].bottom() < second[1].top());
    });
    focus_chart(cx);
    press(cx, "home");
    assert_eq!(
        datum(cx).as_deref(),
        Some("A: to B 1, to C 1, to D 1, to E 1, to F 1, to G 1")
    );
    press(cx, "end");
    assert_eq!(datum(cx).as_deref(), Some("G: from A 1"));
}

#[test]
fn grouped_and_stacked_bars_grow_from_the_baseline_in_their_band() {
    for stacked in [false, true] {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Board::new(Shape::Bars { stacked }));
        cx.update(|window, cx| {
            redraw(window, cx);
            let theme = cx.theme();
            let (desktop, mobile) = (quads(theme.chart_1, window), quads(theme.chart_2, window));
            assert_eq!((desktop.len(), mobile.len()), (4, 4));
            // Without axes the plot is the 400 by 200 area inside a 2 px edge, in 100 px bands.
            let (top, bottom) = (px(12.), px(212.));
            if stacked {
                // Totals reach 7, so the axis runs from 0 to 8 at 25 px per unit.
                assert_eq!(
                    desktop[0],
                    Bounds::new(point(px(46.), bottom - px(25.)), size(px(48.), px(25.)))
                );
                assert_eq!(
                    mobile[0],
                    Bounds::new(point(px(46.), bottom - px(100.)), size(px(48.), px(75.)))
                );
                assert_eq!(mobile[3].top(), bottom - px(175.));
                assert_eq!(mobile[3].bottom(), desktop[3].top());
            } else {
                // Values reach 4, so the axis runs from 0 to 4 at 50 px per unit.
                assert_eq!(
                    desktop[0],
                    Bounds::new(point(px(35.), bottom - px(50.)), size(px(34.), px(50.)))
                );
                assert_eq!(
                    mobile[0],
                    Bounds::new(point(px(71.), bottom - px(150.)), size(px(34.), px(150.)))
                );
                assert_eq!((desktop[2].top(), mobile[3].top()), (top, top));
                assert_eq!(desktop[2].left(), px(235.));
            }
        });
    }
}

#[test]
fn arrow_keys_move_one_cursor_that_assistive_technology_follows() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Board::new(Shape::Lines));
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    cx.update(|window, _| {
        let nodes = accessibility_nodes(window);
        assert!(
            nodes
                .values()
                .any(|node| node["aria"]["role"] == "Figure" && node["aria"]["label"] == "Visits")
        );
    });
    assert_eq!(datum(cx), None);

    focus_chart(cx);
    for (key, expected) in [
        ("right", "Jan: Desktop 1, Mobile 3"),
        ("right", "Feb: Desktop 2, Mobile 1"),
        ("end", "Apr: Desktop 3, Mobile 4"),
        ("right", "Apr: Desktop 3, Mobile 4"),
        ("left", "Mar: Desktop 4, Mobile 2"),
        ("home", "Jan: Desktop 1, Mobile 3"),
    ] {
        press(cx, key);
        assert_eq!(datum(cx).as_deref(), Some(expected), "after {key}");
    }
    // The cursor marks each series at the active category. Lines put the first point 4 px in.
    cx.update(|window, cx| {
        let surface = cx.theme().background;
        let mut dots: Vec<_> = window
            .painted_quads()
            .iter()
            .filter(|quad| quad.border_color == surface && quad.border_widths.top.as_f32() > 0.)
            .map(|quad| quad.bounds.map(|v| px(v.as_f32() / window.scale_factor())).center())
            .collect();
        dots.dedup();
        assert_eq!(dots, [point(px(24.), px(162.)), point(px(24.), px(62.))]);
        // Keyboard focus draws a ring around the chart and leaves the chart itself unfilled.
        let ring = cx.theme().ring.opacity(0.5);
        assert_eq!(
            bordered(ring, window),
            [Bounds::new(point(px(16.), px(6.)), size(px(408.), px(212.)))]
        );
        assert!(quads(ring, window).is_empty());
        // The tooltip opens beside the cursor, level with the top of the plot.
        let tooltip = bordered(cx.theme().border.opacity(0.5), window);
        assert_eq!(tooltip.len(), 1);
        assert_eq!(tooltip[0].origin, point(px(36.), px(12.)));
    });
    // It follows the cursor and may extend past the chart while the window has room.
    press(cx, "end");
    cx.update(|window, cx| {
        let tooltip = bordered(cx.theme().border.opacity(0.5), window);
        assert_eq!(tooltip[0].left(), px(428.));
        assert!(tooltip[0].right() <= window.viewport_size().width);
    });
    press(cx, "home");

    press(cx, "escape");
    assert_eq!(datum(cx), None);
    // A keyboard cursor is hidden while focus is elsewhere and returns with it.
    press(cx, "right");
    assert!(datum(cx).is_some());
    cx.update(|window, cx| window.blur(cx));
    cx.update(redraw);
    assert_eq!(datum(cx), None);
}

#[test]
fn the_pointer_selects_the_nearest_category_and_releases_it_on_leaving() {
    for (shape, x, expected) in [
        // Bands split the plot evenly. Points snap to the nearest of four positions.
        (Shape::Bars { stacked: false }, 130., "Feb: Desktop 2, Mobile 1"),
        (Shape::Bars { stacked: false }, 119., "Jan: Desktop 1, Mobile 3"),
        (Shape::Areas, 86., "Jan: Desktop 1, Mobile 3"),
        (Shape::Areas, 87., "Feb: Desktop 2, Mobile 1"),
        (Shape::Lines, 419., "Apr: Desktop 3, Mobile 4"),
    ] {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(move |_, _| Board::new(shape));
        cx.simulate_accessibility_activation();
        cx.update(redraw);
        cx.simulate_mouse_move(point(px(x), px(100.)), None, Modifiers::default());
        cx.update(redraw);
        assert_eq!(datum(cx).as_deref(), Some(expected), "x={x}");
        if matches!(shape, Shape::Bars { .. }) {
            cx.update(|window, cx| {
                let band = quads(cx.theme().muted, window);
                assert_eq!(band.len(), 1);
                assert_eq!(band[0].size, size(px(100.), px(200.)));
            });
        }
        cx.simulate_mouse_move(point(px(x), px(300.)), None, Modifiers::default());
        cx.update(redraw);
        assert_eq!(datum(cx), None);
    }
}

#[test]
fn a_chart_without_interaction_or_data_is_an_image_outside_the_tab_order() {
    for (interactive, rows) in [(false, 4), (true, 0)] {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(move |_, _| {
            let mut board = Board::new(Shape::Bars { stacked: false });
            board.interactive = interactive;
            board.rows.truncate(rows);
            board
        });
        cx.simulate_accessibility_activation();
        cx.update(redraw);
        cx.simulate_mouse_move(point(px(130.), px(100.)), None, Modifiers::default());
        cx.update(|window, cx| {
            window.focus_next(cx);
            assert!(window.focused(cx).is_none());
        });
        press(cx, "right");
        assert_eq!(datum(cx), None);
        cx.update(|window, cx| {
            let nodes = accessibility_nodes(window);
            assert!(
                nodes
                    .values()
                    .any(|node| node["aria"]["role"] == "Image" && node["aria"]["label"] == "Visits")
            );
            assert!(quads(cx.theme().muted, window).is_empty());
        });
    }
}

#[test]
fn axes_reserve_room_for_their_labels_and_missing_values_leave_gaps() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        let mut board = Board::new(Shape::Lines);
        board.axes = true;
        board.rows[1].1 = f64::NAN;
        board
    });
    cx.update(|window, cx| {
        redraw(window, cx);
        let theme = cx.theme();
        // Five ticks from 0 to 4 draw five rules to the right of the value labels.
        let rules = quads(theme.border.opacity(0.5), window);
        assert_eq!(rules.len(), 5);
        assert!(
            rules
                .iter()
                .all(|rule| rule.size.height == px(1.) && rule.left() > px(24.))
        );
        assert!(rules[0].bottom() < px(214.) && rules[4].top() >= px(10.));
        assert!(rules.windows(2).all(|pair| pair[0].top() > pair[1].top()));
        // The missing value splits the first series into a lone point and a run of two.
        assert_eq!(quads(theme.chart_1, window).len(), 3);
        assert_eq!(quads(theme.chart_2, window).len(), 4);
    });
}

#[test]
fn values_read_without_binary_noise() {
    for (value, text) in [
        (0., "0"),
        (-0., "0"),
        (300., "300"),
        (0.1 + 0.2, "0.3"),
        (-2.5, "-2.5"),
        (1234567.891, "1,234,567.891"),
        (-1234.5, "-1,234.5"),
        (999., "999"),
        (-0.0000001, "-1e-7"),
        (0.0000001, "1e-7"),
        (0.0000002, "2e-7"),
        (0.000001, "0.000001"),
    ] {
        assert_eq!(plain(value).as_ref(), text);
    }
}

/// Step the keyboard cursor through a chart and collect what assistive technology reads.
fn read_with_keys(shape: Shape, keys: &[&'static str]) -> Vec<Option<String>> {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(move |_, _| Board::new(shape));
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    keys.iter()
        .map(|key| {
            press(cx, key);
            datum(cx)
        })
        .collect()
}

#[test]
fn candles_fit_their_prices_and_color_by_direction() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Board::new(Shape::Candles));
    cx.update(|window, cx| {
        redraw(window, cx);
        let theme = cx.theme();
        // Jan and Apr close above their open. Feb and Mar close below it.
        let (rising, falling) = (quads(theme.success, window), quads(theme.destructive, window));
        assert_eq!((rising.len(), falling.len()), (4, 4));
        // Prices span 0 to 5 over 200 px, so the axis keeps zero only because the lows reach it.
        // Each wick and square body produces just one quad.
        assert_eq!(
            window
                .painted_quads()
                .iter()
                .filter(|quad| quad.background.as_solid() == Some(theme.success))
                .count(),
            4
        );
        for marks in [&rising, &falling] {
            let widths: Vec<_> = marks.iter().map(|mark| mark.size.width).collect();
            assert_eq!(widths, [px(1.), px(1.), px(16.), px(16.)]);
        }
        let (wick, body) = (rising[0], rising[2]);
        assert_eq!((wick.top(), wick.bottom()), (px(52.), px(212.)));
        assert_eq!((body.top(), body.bottom()), (px(92.), px(172.)));
        assert_eq!(body.center().x, px(70.));
    });
    assert_eq!(
        read_with_keys(Shape::Candles, &["right", "right"]),
        [
            Some("Jan: Open 1, High 4, Low 0, Close 3".to_owned()),
            Some("Feb: Open 2, High 3, Low 0, Close 1".to_owned()),
        ]
    );
}

#[test]
fn overlapping_candles_keep_each_body_below_the_next_wick() {
    // At 9 px the bodies fit their bands, but a wick rounded down to a
    // whole pixel can still cover the previous body at 2x scale.
    for width in [4., 9.] {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(move |_, _| {
            Example(move || {
                CandlestickChart::new("narrow", 0..8)
                    .open(|_| 10)
                    .close(|i| if i % 2 == 0 { 12 } else { 8 })
                    .low(|_| 6)
                    .high(|_| 14)
                    .grid(false)
                    .x_axis(false)
                    .y_axis(false)
                    .w(px(width))
                    .h(px(100.))
            })
        });
        cx.simulate_scale_factor_change(2.);
        cx.update(|window, cx| {
            redraw(window, cx);
            let trend = [cx.theme().success, cx.theme().destructive];
            let mut colors: Vec<_> = window
                .painted_quads()
                .iter()
                .filter_map(|quad| quad.background.as_solid())
                .filter(|color| trend.contains(color))
                .collect();
            colors.dedup();
            assert_eq!(colors, trend.repeat(4));
        });
    }
}

#[test]
fn dense_lines_keep_samples_skipped_by_the_stroke_available_to_the_cursor() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            LineChart::new("samples", 0..=128)
                .label(|i| format!("P{i}"))
                .series("Value", |i| i % 2)
                .y_domain(0, 1)
                .x_axis(false)
                .y_axis(false)
                .grid(false)
                .legend(false)
                .w(px(16.))
                .h(px(104.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    for scale in [1., 1.5, 2.] {
        cx.simulate_scale_factor_change(scale);
        press(cx, "home");
        for row in 1..=4 {
            press(cx, "right");
            assert_eq!(datum(cx), Some(format!("P{row}: Value {}", row % 2)));
        }
        press(cx, "end");
        assert_eq!(datum(cx).as_deref(), Some("P128: Value 0"));
    }
}

#[test]
fn dense_candles_keep_open_extremes_and_close_of_complete_periods() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            // Three periods per device column. The last column is empty.
            let missing = (f64::NAN, 100., 0., 80.);
            let first = (40., 90., 20., 30.);
            let last = (70., 80., 10., 60.);
            let rows = [first, missing, last, last, first, missing, missing, missing, missing];
            CandlestickChart::new("prices", rows)
                .open(|r| r.0)
                .high(|r| r.1)
                .low(|r| r.2)
                .close(|r| r.3)
                .y_domain(0., 100.)
                .grid(false)
                .x_axis(false)
                .y_axis(false)
                .w(px(3.))
                .h(px(104.))
        })
    });
    cx.simulate_scale_factor_change(1.);
    cx.update(|window, cx| {
        redraw(window, cx);
        let rising = quads(cx.theme().success, window);
        let falling = quads(cx.theme().destructive, window);
        assert_eq!((rising.len(), falling.len()), (2, 2));
        assert_eq!(rising[0], Bounds::new(point(px(20.), px(22.)), size(px(1.), px(80.))));
        assert_eq!(rising[1], Bounds::new(point(px(20.), px(52.)), size(px(1.), px(20.))));
        assert_eq!(falling[0], Bounds::new(point(px(21.), px(22.)), size(px(1.), px(80.))));
        assert_eq!(falling[1], Bounds::new(point(px(21.), px(42.)), size(px(1.), px(40.))));
    });
}

#[test]
fn dense_candles_merge_matching_wicks_and_bodies_without_crossing_gaps_or_colors() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            CandlestickChart::new("prices", 0..48)
                .open(|i| if i / 12 == 1 { 60 } else { 40 })
                .close(|i| if i / 12 == 1 { 40 } else { 60 })
                .low(|_| 10)
                .high(|i| if i / 12 == 2 { f64::NAN } else { 90. })
                .y_domain(0, 100)
                .grid(false)
                .x_axis(false)
                .y_axis(false)
                .w(px(8.))
                .h(px(104.))
        })
    });
    for scale in [1., 1.5, 2.] {
        cx.simulate_scale_factor_change(scale);
        cx.update(|window, cx| {
            redraw(window, cx);
            let rising = quads(cx.theme().success, window);
            let falling = quads(cx.theme().destructive, window);
            assert_eq!((rising.len(), falling.len()), (4, 2));
            for [left, right] in rising.as_chunks::<2>().0 {
                assert_eq!((left.left(), right.left()), (px(20.), px(26.)));
            }
            assert!(falling.iter().all(|b| b.left() == px(22.)));
            assert!(rising.iter().chain(&falling).all(|b| b.size.width == px(2.)));
            assert_eq!(falling[0].size.height, px(80.));
            assert_eq!(falling[1].size.height, px(20.));
        });
    }
}

#[test]
fn dense_groups_keep_both_series_inside_the_plot_at_each_scale() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        let mut board = Board::new(Shape::Bars { stacked: false });
        board.rows = vec![("", 3., 3.); 400];
        board
    });
    // A 400 px plot can fit 200 pairs at 1x and all 400 pairs at 2x.
    for (scale, pairs) in [(2., 400), (1., 200), (1.5, 300)] {
        cx.simulate_scale_factor_change(scale);
        cx.update(|window, cx| {
            redraw(window, cx);
            let desktop = quads(cx.theme().chart_1, window);
            let mobile = quads(cx.theme().chart_2, window);
            assert_eq!((desktop.len(), mobile.len()), (pairs, pairs));
            for (i, (a, b)) in desktop.iter().zip(&mobile).enumerate() {
                let left = 20. * scale + (2 * i) as f32;
                assert_eq!((a.left() * scale).round(), px(left));
                assert_eq!((a.right() * scale).round(), px(left + 1.));
                assert_eq!((b.left() * scale).round(), px(left + 1.));
                assert_eq!((b.right() * scale).round(), px(left + 2.));
            }
        });
    }
}

#[test]
fn adjacent_bars_snap_to_the_same_edge_in_a_four_series_group() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            BarChart::new("four", 0..48)
                .series("A", |_| 1)
                .series("B", |_| 2)
                .series("C", |_| 3)
                .series("D", |_| 4)
                .legend(false)
                .grid(false)
                .x_axis(false)
                .y_axis(false)
                .w(px(400.))
        })
    });
    for scale in [1., 1.25, 2.] {
        cx.simulate_scale_factor_change(scale);
        cx.update(|window, cx| {
            redraw(window, cx);
            let t = cx.theme();
            let bars = [t.chart_1, t.chart_2, t.chart_3, t.chart_4].map(|color| quads(color, window));
            assert!(bars.iter().all(|series| series.len() == 48));
            for pair in bars.windows(2) {
                for (a, b) in pair[0].iter().zip(&pair[1]) {
                    assert_eq!((a.right() * scale).round(), (b.left() * scale).round());
                }
            }
        });
    }
}

#[test]
fn dense_groups_keep_extremes_and_fills_but_navigation_uses_original_rows() {
    let mut app = themed_app();
    let (up, down, ink, other) = app.update(|cx| {
        let t = cx.theme();
        (t.chart_1, t.chart_2, t.chart_3, t.chart_4)
    });
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let rows = [("A", 8., 2.), ("B", -4., 6.), ("C", f64::NAN, 0.), ("D", 3., -8.)];
            BarChart::new("bars", rows)
                .label(|r| r.0)
                .series_by_row(|r| {
                    let fill = if r.1 < 0. {
                        ChartFill::striped(down, ink)
                    } else {
                        up.into()
                    };
                    ("Left", r.1, fill)
                })
                .series_with_color("Right", other, |r| r.2)
                .y_domain(-10., 10.)
                .legend(false)
                .grid(false)
                .x_axis(false)
                .y_axis(false)
                .w(px(4.))
                .h(px(104.))
        })
    });
    cx.simulate_scale_factor_change(1.);
    cx.simulate_accessibility_activation();
    cx.update(|window, cx| {
        redraw(window, cx);
        let bar = |x, top, height| Bounds::new(point(px(x), px(top)), size(px(1.), px(height)));
        assert_eq!(quads(up, window), [bar(20., 22., 40.), bar(22., 47., 15.)]);
        assert_eq!(quads(down, window), [bar(20., 62., 20.)]);
        assert_eq!(stripes(ink, window), quads(down, window));
        assert_eq!(quads(other, window), [bar(21., 32., 30.), bar(23., 62., 40.)]);
    });
    cx.simulate_mouse_move(point(px(20.5), px(50.)), None, Modifiers::default());
    cx.update(redraw);
    assert_eq!(datum(cx).as_deref(), Some("A: Left 8, Right 2"));
    focus_chart(cx);
    press(cx, "home");
    press(cx, "right");
    assert_eq!(datum(cx).as_deref(), Some("B: Left -4, Right 6"));
    press(cx, "end");
    assert_eq!(datum(cx).as_deref(), Some("D: Left 3, Right -8"));
}

#[test]
fn dense_solid_bars_join_only_touching_columns_and_keep_the_original_rows() {
    for horizontal in [false, true] {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| {
            Example(move || {
                let bars = BarChart::new("runs", 0..48)
                    .label(|i| i.to_string())
                    .series("Value", |i| match i / 12 {
                        0 | 2 => 4.,
                        1 => f64::NAN,
                        _ => -4.,
                    })
                    .y_domain(-10., 10.)
                    .grid(false)
                    .x_axis(false)
                    .y_axis(false);
                if horizontal {
                    bars.horizontal().w(px(100.)).h(px(8.))
                } else {
                    bars.w(px(8.)).h(px(104.))
                }
            })
        });
        cx.simulate_accessibility_activation();
        for scale in [1., 1.5, 2.] {
            cx.simulate_scale_factor_change(scale);
            cx.update(|window, cx| {
                redraw(window, cx);
                let marks = quads(cx.theme().chart_1, window);
                assert_eq!(marks.len(), 3);
                let along = |b: &Bounds<Pixels>| {
                    if horizontal {
                        (b.top(), b.bottom())
                    } else {
                        (b.left(), b.right())
                    }
                };
                let across = |b: &Bounds<Pixels>| {
                    if horizontal {
                        (b.left(), b.right())
                    } else {
                        (b.top(), b.bottom())
                    }
                };
                let first = along(&marks[0]).0;
                for (mark, start) in marks.iter().zip([0., 4., 6.]) {
                    assert_eq!(along(mark), (first + px(start), first + px(start + 2.)));
                }
                assert_eq!(across(&marks[0]), across(&marks[1]));
                assert_ne!(across(&marks[1]), across(&marks[2]));
            });
        }
        focus_chart(cx);
        press(cx, "home");
        assert_eq!(datum(cx).as_deref(), Some("0: Value 4"));
        press(cx, if horizontal { "down" } else { "right" });
        assert_eq!(datum(cx).as_deref(), Some("1: Value 4"));
        press(cx, "end");
        assert_eq!(datum(cx).as_deref(), Some("47: Value -4"));
    }
}

#[test]
fn dense_bars_follow_device_pixels_but_the_cursor_follows_rows() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            let rows = [
                ("A", -4.),
                ("B", 8.),
                ("C", 3.),
                ("D", 5.),
                ("E", f64::NAN),
                ("F", f64::INFINITY),
                ("G", -2.),
                ("H", -6.),
            ];
            BarChart::new("bars", rows)
                .label(|r| r.0)
                .series("Value", |r| r.1)
                .y_domain(-10., 10.)
                .grid(false)
                .x_axis(false)
                .y_axis(false)
                .w(px(2.))
                .h(px(104.))
        })
    });
    cx.simulate_scale_factor_change(1.);
    cx.simulate_accessibility_activation();
    cx.update(|window, cx| {
        redraw(window, cx);
        let marks = quads(cx.theme().chart_1, window);
        assert_eq!(marks.len(), 2);
        assert_eq!(marks[0], Bounds::new(point(px(20.), px(22.)), size(px(1.), px(60.))));
    });
    cx.simulate_scale_factor_change(2.);
    cx.update(|window, cx| {
        redraw(window, cx);
        let marks = quads(cx.theme().chart_1, window);
        assert_eq!(marks.len(), 3);
        assert_eq!(marks[0], Bounds::new(point(px(20.), px(22.)), size(px(0.5), px(60.))));
        assert_eq!(marks[1], Bounds::new(point(px(20.5), px(37.)), size(px(0.5), px(25.))));
        assert_eq!(marks[2], Bounds::new(point(px(21.5), px(62.)), size(px(0.5), px(30.))));
    });
    for (x, expected) in [(20.1, "A: Value -4"), (20.4, "B: Value 8")] {
        cx.simulate_mouse_move(point(px(x), px(60.)), None, Modifiers::default());
        cx.update(redraw);
        assert_eq!(datum(cx).as_deref(), Some(expected));
    }
    focus_chart(cx);
    press(cx, "home");
    assert_eq!(datum(cx).as_deref(), Some("A: Value -4"));
    press(cx, "right");
    assert_eq!(datum(cx).as_deref(), Some("B: Value 8"));
}

#[test]
fn custom_candle_colors_follow_the_close_and_leave_flat_candles_neutral() {
    let mut app = themed_app();
    let (rising, falling) = app.update(|cx| (cx.theme().chart_1, cx.theme().chart_2));
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            CandlestickChart::new("prices", [12, 8, 10])
                .close(|price| *price)
                .open(|_| 10)
                .low(|_| 6)
                .high(|_| 14)
                .falling(falling)
                .rising(rising)
                .x_axis(false)
                .y_axis(false)
                .w(px(300.))
        })
    });
    cx.update(|window, cx| {
        redraw(window, cx);
        let [up, down, flat] = [rising, falling, cx.theme().muted_foreground].map(|color| {
            let marks = quads(color, window);
            assert_eq!(marks.len(), 2);
            let body = marks.iter().find(|mark| mark.size.width > px(1.)).unwrap();
            body.center().x
        });
        assert!(up < down && down < flat);
    });
}

#[test]
fn filtered_parts_keep_their_original_palette_slots_and_visible_keys() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            PieChart::new("parts", [("A", 0.), ("B", 3.), ("C", f64::NAN), ("D", 1.)])
                .label(|v| v.0)
                .value(|v| v.1)
                .row_id(|v| v.0)
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(|window, cx| {
        redraw(window, cx);
        let theme = cx.theme();
        assert!(quads(theme.chart_1, window).is_empty());
        assert_eq!(quads(theme.chart_2, window).len(), 1);
        assert!(quads(theme.chart_3, window).is_empty());
        assert_eq!(quads(theme.chart_4, window).len(), 1);
    });
    focus_chart(cx);
    press(cx, "home");
    assert_eq!(datum(cx).as_deref(), Some("B: 3 (75%)"));
    press(cx, "right");
    assert_eq!(datum(cx).as_deref(), Some("D: 1 (25%)"));
}

#[test]
fn a_hovered_ring_keeps_its_cursor_when_accessibility_adds_the_datum() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            PieChart::new("ring", [("East", 1), ("West", 1)])
                .accessibility_label("Regions")
                .label(|row| row.0)
                .value(|row| row.1)
                .donut()
                .legend(false)
                .size(px(200.))
        })
    });
    let tips = |cx: &mut VisualTestContext| cx.update(|w, cx| bordered(cx.theme().border.opacity(0.5), w));
    cx.update(redraw);
    cx.simulate_mouse_move(point(px(120.), px(110.)), None, Modifiers::default());
    assert!(tips(cx).is_empty());
    cx.simulate_mouse_move(point(px(200.), px(110.)), None, Modifiers::default());
    let first = tips(cx);
    assert_eq!(first.len(), 1);

    cx.simulate_accessibility_activation();
    cx.update(redraw);
    assert_eq!(tips(cx), first);
    assert_eq!(datum(cx).as_deref(), Some("East: 1 (50%)"));
    cx.simulate_mouse_move(point(px(120.), px(110.)), None, Modifiers::default());
    assert_eq!(datum(cx), None);
    cx.update(|window, _| {
        assert!(
            accessibility_nodes(window)
                .values()
                .any(|node| node["aria"]["role"] == "Figure" && node["aria"]["label"] == "Regions")
        );
    });
    focus_chart(cx);
    press(cx, "end");
    assert_eq!(datum(cx).as_deref(), Some("West: 1 (50%)"));
    press(cx, "escape");
    assert_eq!(datum(cx), None);
}

#[test]
fn cached_pie_keeps_focus_and_palette_slots_when_rows_disappear() {
    for hole in [0., 0.6] {
        let mut app = themed_app();
        let panel = app.update(|cx| {
            ChartView::new(
                [1; 7],
                move |values, _| {
                    PieChart::new("parts", values.iter().enumerate())
                        .label(|(i, _)| i.to_string())
                        .value(|(_, value)| **value)
                        .inner_radius(hole)
                        .legend(false)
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
        cx.simulate_click(point(px(200.), px(110.)), Modifiers::default());
        cx.update(|window, cx| assert!(window.focused(cx).is_some()));
        press(cx, "end");
        // The seventh row wraps to the second theme color, including its tooltip.
        let swatch = |cx: &mut VisualTestContext| cx.update(|w, cx| quads(cx.theme().chart_2, w).len());
        assert_eq!(swatch(cx), 1);
        cx.update(|_, cx| panel.set_data([0, 0, 0, 0, 0, 0, 1], cx));
        assert_eq!(swatch(cx), 1);
        cx.simulate_accessibility_activation();
        cx.update(redraw);
        assert_eq!(datum(cx).as_deref(), Some("6: 1 (100%)"));
    }
}

#[test]
fn pie_hit_testing_follows_the_content_box_after_padding_changes() {
    use std::{cell::Cell, rc::Rc};

    let mut app = themed_app();
    let inset = Rc::new(Cell::new(false));
    let padded = inset.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let pie = PieChart::new("pie", [1, 1]).value(|v| *v).legend(false).size(px(200.));
            if padded.get() { pie.p(px(20.)) } else { pie }
        })
    });
    let tips = |cx: &mut VisualTestContext| cx.update(|w, cx| bordered(cx.theme().border.opacity(0.5), w).len());
    cx.update(redraw);
    // The pointer stays 90 px from the center. Padding reduces the radius to 80 px.
    cx.simulate_mouse_move(point(px(210.), px(110.)), None, Modifiers::default());
    assert_eq!(tips(cx), 1);
    for (padded, expected) in [(true, 0), (false, 1)] {
        inset.set(padded);
        cx.update(redraw);
        cx.run_until_parked();
        assert_eq!(tips(cx), expected);
    }
}

#[test]
fn a_thin_slice_keeps_its_exact_share_and_loses_focus_when_empty() {
    use std::{cell::Cell, rc::Rc};

    let mut app = themed_app();
    let show = Rc::new(Cell::new(true));
    let has_values = show.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let pie = PieChart::new("share", [("Common", 399), ("Rare", 1)])
                .label(|row| row.0)
                .row_id(|row| row.0)
                .color(|_| gpui::black())
                .legend(false)
                .donut();
            if has_values.get() { pie.value(|row| row.1) } else { pie }
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "end");
    // Subtracting rounded f32 endpoints would turn 0.25% into 0.2%.
    assert_eq!(datum(cx).as_deref(), Some("Rare: 1 (0.3%)"));
    show.set(false);
    cx.update(redraw);
    assert_eq!(datum(cx), None);
    cx.update(|window, cx| {
        window.focus_next(cx);
        assert!(window.focused(cx).is_none());
    });
    show.set(true);
    cx.update(redraw);
    focus_chart(cx);
    assert_eq!(datum(cx), None);
    press(cx, "right");
    assert_eq!(datum(cx).as_deref(), Some("Common: 399 (99.8%)"));
}

#[test]
fn slice_formatters_can_return_literal_placeholders() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            PieChart::new("literal", [1, 3])
                .label(|_| "Part")
                .value(|value| *value)
                .value_format(|value| format!("{value} {{percent}}"))
                .legend(false)
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "right");
    assert_eq!(datum(cx).as_deref(), Some("Part: 1 {percent} (25%)"));
}

#[test]
fn pie_reads_each_slice_with_its_share() {
    assert_eq!(
        read_with_keys(Shape::Pie, &["right", "end", "right", "escape"]),
        [
            Some("Jan: 1 (10%)".to_owned()),
            Some("Apr: 3 (30%)".to_owned()),
            Some("Apr: 3 (30%)".to_owned()),
            None,
        ]
    );
    // The pointer picks the slice under it: values 1, 2, 4 and 3 run clockwise from the top.
    for (x, y, expected) in [
        (260., 60., Some("Feb: 2 (20%)")),
        (240., 180., Some("Mar: 4 (40%)")),
        (30., 30., None),
    ] {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(|_, _| Board::new(Shape::Pie));
        cx.simulate_accessibility_activation();
        cx.update(redraw);
        cx.simulate_mouse_move(point(px(x), px(y)), None, Modifiers::default());
        cx.update(redraw);
        assert_eq!(datum(cx).as_deref(), expected, "at {x}, {y}");
    }
}

#[test]
fn radar_reads_every_series_on_a_spoke() {
    assert_eq!(
        read_with_keys(Shape::Radar, &["right", "right", "end"]),
        [
            Some("Jan: Desktop 1, Mobile 3".to_owned()),
            Some("Feb: Desktop 2, Mobile 1".to_owned()),
            Some("Apr: Desktop 3, Mobile 4".to_owned()),
        ]
    );
    // The cursor marks both series on the active spoke.
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Board::new(Shape::Radar));
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "right");
    cx.update(|window, cx| assert_eq!(bordered(cx.theme().background, window).len(), 2));
}

#[test]
fn flow_sizes_nodes_by_what_passes_through_them() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Board::new(Shape::Flow));
    cx.update(|window, cx| {
        redraw(window, cx);
        let theme = cx.theme();
        // Ten units pass through Home, which fills the 204 px height at 20 px per unit
        // once the first column's gap of 4 px is set aside.
        let search = quads(theme.chart_1, window);
        let home = quads(theme.chart_2, window);
        assert_eq!(search[0].size, size(px(12.), px(120.)));
        assert_eq!(home[0].size, size(px(12.), px(200.)));
        assert_eq!((search[0].left(), home[0].left()), (px(20.), px(214.)));
    });
    assert_eq!(
        read_with_keys(Shape::Flow, &["right", "right", "right"]),
        [
            Some("Search: to Home 6".to_owned()),
            Some("Home: from Search 6, from Direct 4, to Paid 7, to Left 3".to_owned()),
            Some("Direct: to Home 4".to_owned()),
        ]
    );
}

#[test]
fn stacked_bars_round_only_the_two_ends_of_a_stack() {
    for stacked in [false, true] {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(move |_, _| Board::new(Shape::Bars { stacked }));
        cx.update(|window, cx| {
            redraw(window, cx);
            let theme = cx.theme();
            // GPUI splits a rounded quad into pieces, and only some of them carry the radii.
            let corners = |color: Hsla| {
                let pieces: Vec<_> = window
                    .painted_quads()
                    .into_iter()
                    .filter(|quad| quad.background.as_solid() == Some(color))
                    .collect();
                let first = pieces[0].bounds;
                let radius = |pick: fn(&gpui::Quad) -> f32| {
                    let same = pieces.iter().filter(|quad| quad.bounds == first);
                    same.map(pick).fold(0., f32::max) / window.scale_factor()
                };
                (
                    radius(|quad| quad.corner_radii.top_left.as_f32()),
                    radius(|quad| quad.corner_radii.bottom_left.as_f32()),
                )
            };
            // Side by side, each bar is rounded all around. Stacked, the first series keeps
            // its base corners and the last keeps the top ones.
            let expected = if stacked {
                [(0., 4.), (4., 0.)]
            } else {
                [(4., 4.), (4., 4.)]
            };
            assert_eq!([corners(theme.chart_1), corners(theme.chart_2)], expected);
        });
    }
}

#[test]
fn path_reuse_tracks_first_paint_policy_and_data_changes() {
    use super::parts::PathCache;
    use gpui::{PathBuilder, canvas};
    use std::{cell::Cell, rc::Rc};

    for (cached, retain) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut app = themed_app();
        let numbers = Rc::new(Cell::new(&[] as &'static [f32]));
        let built = Rc::new(Cell::new(0));
        let input = numbers.clone();
        let counter = built.clone();
        let plot = move || {
            let input = input.clone();
            let counter = counter.clone();
            canvas(
                |_, _, _| (),
                move |_, _, window, _| {
                    if input.get().is_empty() {
                        return;
                    }
                    PathCache::with(None, window, |cache, window| {
                        if retain {
                            cache.retain_outlines();
                        }
                        for (tag, &number) in input.get().iter().enumerate() {
                            cache.paint(tag, [px(number)], gpui::black(), window, || {
                                counter.set(counter.get() + 1);
                                let mut path = PathBuilder::stroke(px(1.));
                                path.move_to(point(px(0.), px(0.)));
                                path.line_to(point(px(number), px(1.)));
                                path.build().ok()
                            });
                        }
                    });
                },
            )
            .size(px(20.))
            .into_any_element()
        };
        let (_, cx) = app.add_window_view(move |_, cx| {
            let plot = Rc::new(plot);
            let panel = cached.then(|| ChartView::new(plot.clone(), |plot, _| plot(), cx));
            Example(move || match &panel {
                Some(panel) => panel.clone().into_any_element(),
                None => plot(),
            })
        });
        let mut frame = |values: &'static [f32]| {
            numbers.set(values);
            cx.update(redraw);
            built.take()
        };
        assert_eq!(frame(&[5., 6.]), 2);
        assert_eq!(frame(&[5., 6.]), if retain { 0 } else { 2 });
        assert_eq!(frame(&[5., 6.]), 0);
        assert_eq!(frame(&[5., 7.]), 1);
        // A path the last frame did not ask for is forgotten.
        assert_eq!(frame(&[5.]), 0);
        assert_eq!(frame(&[5., 7.]), 1);
    }
}

#[test]
fn the_cursor_keeps_following_the_pointer_after_it_first_appears() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Board::new(Shape::Bars { stacked: false }));
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    // The node for the active category covers the chart and must not take the pointer from it.
    for (x, expected) in [(130., "Feb"), (250., "Mar"), (60., "Jan"), (400., "Apr")] {
        cx.simulate_mouse_move(point(px(x), px(100.)), None, Modifiers::default());
        cx.update(redraw);
        assert!(datum(cx).is_some_and(|text| text.starts_with(expected)), "x={x}");
    }
}

#[test]
fn escape_hides_the_cursor_before_a_surrounding_layer_sees_it() {
    use gpui::{InteractiveElement as _, KeyBinding};
    use std::{cell::Cell, rc::Rc};
    use treen_base::PopupAction;

    struct Layer(Rc<Cell<usize>>);

    impl Render for Layer {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let dismissed = self.0.clone();
            let chart = BarChart::new("chart", [("Jan", 1.), ("Feb", 2.)])
                .label(|row| row.0)
                .series("Desktop", |row| row.1);
            // Dialogs and the notification layer bind Escape the same way.
            div()
                .key_context("Layer")
                .on_action(move |_: &PopupAction, _, _| dismissed.set(dismissed.get() + 1))
                .child(chart)
        }
    }

    let mut app = themed_app();
    app.update(|cx| cx.bind_keys([KeyBinding::new("escape", PopupAction::Dismiss, Some("Layer"))]));
    let dismissed = Rc::new(Cell::new(0));
    let seen = dismissed.clone();
    let (_, cx) = app.add_window_view(move |_, _| Layer(seen));
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "right");
    assert!(datum(cx).is_some());
    press(cx, "escape");
    assert_eq!((datum(cx), dismissed.get()), (None, 0));
    // With no cursor left to hide, Escape passes through to the layer.
    press(cx, "escape");
    assert_eq!(dismissed.get(), 1);
}

#[test]
fn a_still_pointer_follows_scrolling_and_leaves_the_keyboard_cursor_alone() {
    struct Scrolled(Pixels);

    impl Render for Scrolled {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let chart = BarChart::new("chart", [("Jan", 1.), ("Feb", 2.), ("Mar", 3.), ("Apr", 4.)])
                .label(|row| row.0)
                .series("Desktop", |row| row.1)
                .w(px(400.))
                .h(px(200.));
            div().pt(self.0).child(chart)
        }
    }

    let mut app = themed_app();
    let (view, cx) = app.add_window_view(|_, _| Scrolled(px(0.)));
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    cx.simulate_mouse_move(point(px(150.), px(100.)), None, Modifiers::default());
    cx.update(redraw);
    assert_eq!(datum(cx).as_deref(), Some("Feb: Desktop 2"));

    // Content scrolls and the chart leaves the pointer, with no mouse event to say so.
    // The window needs a frame to see the new position and another to show the result.
    let scroll_to = |offset: f32, cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.0 = px(offset);
                cx.notify();
            });
        });
        for _ in 0..3 {
            cx.update(redraw);
            cx.run_until_parked();
        }
    };
    scroll_to(400., cx);
    assert_eq!(datum(cx), None);
    // Scrolling back puts the pointer over a category again.
    scroll_to(0., cx);
    assert_eq!(datum(cx).as_deref(), Some("Feb: Desktop 2"));

    // The pointer keeps resting on the chart while the keyboard moves the cursor elsewhere.
    focus_chart(cx);
    press(cx, "end");
    scroll_to(0., cx);
    assert_eq!(datum(cx).as_deref(), Some("Apr: Desktop 4"));
}

#[test]
fn the_keyboard_tracks_a_moved_category_and_forgets_a_removed_one() {
    for shape in [Shape::Lines, Shape::Candles, Shape::Pie, Shape::Radar] {
        let mut app = themed_app();
        let (board, cx) = app.add_window_view(move |_, _| Board::new(shape));
        cx.simulate_accessibility_activation();
        cx.update(redraw);
        focus_chart(cx);
        press(cx, "home");
        press(cx, "right");
        assert!(datum(cx).unwrap().starts_with("Feb:"));
        board.update(cx, |board, cx| {
            board.rows.insert(0, ("Dec", 8., 1.));
            cx.notify();
        });
        cx.update(redraw);
        assert!(datum(cx).unwrap().starts_with("Feb:"));
        // Shrink below the old index, retaining the selected row.
        board.update(cx, |board, cx| {
            board.rows.drain(0..2);
            cx.notify();
        });
        cx.update(redraw);
        assert!(datum(cx).unwrap().starts_with("Feb:"));
        board.update(cx, |board, cx| {
            board.rows.remove(0);
            cx.notify();
        });
        cx.update(redraw);
        assert_eq!(datum(cx), None);
        board.update(cx, |board, cx| {
            board.rows.push(("Feb", 9., 1.));
            cx.notify();
        });
        cx.update(redraw);
        assert_eq!(datum(cx), None);
    }
}

#[test]
fn explicit_ids_survive_duplicate_labels_reordering_and_translation() {
    use std::{cell::Cell, rc::Rc};

    let mut app = themed_app();
    let translated = Rc::new(Cell::new(false));
    let changed = translated.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let rows = if changed.get() {
                [(2_usize, "二月", 90), (1, "一月", 40)]
            } else {
                [(1, "Month", 4), (2, "Month", 9)]
            };
            BarChart::new("bars", rows)
                .row_id(|row| row.0)
                .label(|row| row.1)
                .series("Total", |row| row.2)
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "end");
    assert_eq!(datum(cx).as_deref(), Some("Month: Total 9"));
    translated.set(true);
    cx.update(redraw);
    assert_eq!(datum(cx).as_deref(), Some("二月: Total 90"));
    press(cx, "right");
    assert_eq!(datum(cx).as_deref(), Some("一月: Total 40"));
}

#[test]
fn pie_uses_the_same_shares_for_filtered_slices_and_accessibility() {
    use std::{cell::Cell, rc::Rc};

    let mut app = themed_app();
    let amount = Rc::new(Cell::new(1e308));
    let first = amount.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            PieChart::new("pie", [("A", first.get()), ("B", 1e308)])
                .row_id(|row| row.0)
                .label(|_| "Part")
                .value(|row| row.1)
                .value_format(|amount| {
                    assert_eq!(amount, 1e308);
                    "big"
                })
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "end");
    assert_eq!(datum(cx).as_deref(), Some("Part: big (50%)"));
    amount.set(0.);
    cx.update(redraw);
    assert_eq!(datum(cx).as_deref(), Some("Part: big (100%)"));
}

#[test]
fn flow_tracks_nodes_by_name_and_refreshes_layout_and_tooltips_together() {
    use std::{cell::Cell, rc::Rc};

    let mut app = themed_app();
    let updated = Rc::new(Cell::new(false));
    let changed = updated.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let links = if changed.get() {
                [("C", "B", 3.), ("A", "B", 1.), ("B", "A", 5.)]
            } else {
                [("A", "B", 1.), ("C", "B", 1.), ("B", "A", 5.)]
            };
            SankeyChart::new("flow", links)
                .source(|link| link.0)
                .target(|link| link.1)
                .value(|link| link.2)
                .node_gap(px(0.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "home");
    assert_eq!(datum(cx).as_deref(), Some("A: to B 1"));
    updated.set(true);
    cx.update(redraw);
    assert_eq!(datum(cx).as_deref(), Some("A: to B 1"));
    cx.update(|window, cx| assert_eq!(quads(cx.theme().chart_3, window)[0].size.height, px(60.)));
    press(cx, "left");
    assert_eq!(datum(cx).as_deref(), Some("B: from C 3, from A 1"));
}

#[test]
fn a_new_row_under_a_stationary_pointer_does_not_take_keyboard_selection() {
    let mut app = themed_app();
    let (board, cx) = app.add_window_view(|_, _| Board::new(Shape::Bars { stacked: false }));
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    cx.simulate_mouse_move(point(px(310.), px(100.)), None, Modifiers::default());
    cx.update(redraw);
    assert!(datum(cx).unwrap().starts_with("Mar:"));
    focus_chart(cx);
    press(cx, "home");
    board.update(cx, |board, cx| {
        board.rows.insert(0, ("Dec", 3., 2.));
        cx.notify();
    });
    for _ in 0..3 {
        cx.update(redraw);
        cx.run_until_parked();
    }
    assert!(datum(cx).unwrap().starts_with("Jan:"));
    cx.simulate_mouse_move(point(px(380.), px(100.)), None, Modifiers::default());
    cx.update(redraw);
    assert!(datum(cx).unwrap().starts_with("Apr:"));
}

#[test]
fn a_hidden_value_axis_formats_only_the_active_value_even_with_a_grid() {
    use std::{cell::Cell, rc::Rc};

    let mut app = themed_app();
    let calls = Rc::new(Cell::new(0));
    let formatted = calls.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let formatted = formatted.clone();
            LineChart::new("lines", [7, 11])
                .label(|_| "Day")
                .series("Total", |v| *v)
                .y_axis(false)
                .value_format(move |value| {
                    formatted.set(formatted.get() + 1);
                    format!("{value} visits")
                })
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    assert_eq!(calls.get(), 0);
    press(cx, "home");
    assert_eq!(datum(cx).as_deref(), Some("Day: Total 7 visits"));
}

#[test]
fn radar_connects_across_the_first_spoke_even_with_multiple_gaps() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            RadarChart::new("radar", [1., f64::NAN, 3., f64::NAN, 5.])
                .series("Visits", |v| *v)
                .grid(false)
        })
    });
    cx.update(|window, cx| {
        redraw(window, cx);
        // The first and last points form a line. Only the middle point is isolated.
        assert_eq!(quads(cx.theme().chart_1, window).len(), 1);
    });
}

fn stripes(color: Hsla, window: &Window) -> Vec<Bounds<Pixels>> {
    let pattern = gpui::pattern_slash(color, 2., 4.);
    let mut bounds = Vec::new();
    for quad in window.painted_quads() {
        let rect = quad.bounds.map(|v| px(v.as_f32() / window.scale_factor()));
        if quad.background == pattern && !bounds.contains(&rect) {
            bounds.push(rect);
        }
    }
    bounds
}

#[test]
fn striped_stacks_and_targets_share_the_axis_and_keyboard_cursor() {
    let mut app = themed_app();
    let (base, ink, tick) = app.update(|cx| {
        let t = cx.theme();
        (t.chart_2.opacity(0.25), t.chart_2, t.chart_3)
    });
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            BarChart::new("bars", [("A", 2, 1, 8.), ("B", 3, 2, f64::NAN)])
                .stacked()
                .label(|r| r.0)
                .series("Done", |r| r.1)
                .series_with_fill("Pending", ChartFill::striped(base, ink), |r| r.2)
                .target_color(tick)
                .target("Goal", |r| r.3)
                .value_format(|v| format!("{v} h"))
                .legend(false)
                .x_axis(false)
                .y_axis(false)
                .w(px(400.))
                .h(px(204.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(|window, cx| {
        redraw(window, cx);
        let bars = stripes(ink, window);
        assert_eq!(bars, quads(base, window));
        assert_eq!(bars.len(), 2);
        // The goal at eight sets the range but adds nothing to either stack.
        assert_eq!((bars[0].top(), bars[1].top()), (px(137.), px(87.)));
        assert_eq!(
            quads(tick, window),
            [Bounds::new(point(px(94.), px(12.)), size(px(52.), px(2.)))]
        );
    });
    focus_chart(cx);
    press(cx, "home");
    assert_eq!(datum(cx).as_deref(), Some("A: Done 2 h, Pending 1 h, Goal 8 h"));
    cx.update(|window, _| {
        assert!(stripes(ink, window).iter().any(|b| b.size.height == px(10.)));
        assert!(quads(tick, window).iter().any(|b| b.size == size(px(10.), px(2.))));
    });
    press(cx, "end");
    assert_eq!(datum(cx).as_deref(), Some("B: Done 3 h, Pending 2 h"));
}

#[test]
fn grouped_targets_span_the_group_and_respect_both_axis_limits() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            BarChart::new("bars", [-2., -1., 0., 1., 2.])
                .series("A", |_| 0.5)
                .series("B", |_| -0.5)
                .target("Goal", |v| *v)
                .y_domain(-1., 1.)
                .legend(false)
                .x_axis(false)
                .y_axis(false)
                .w(px(500.))
                .h(px(204.))
        })
    });
    cx.update(|window, cx| {
        redraw(window, cx);
        let marks = quads(cx.theme().foreground, window);
        assert_eq!(marks.len(), 3);
        assert_eq!(marks[0], Bounds::new(point(px(133.), px(210.)), size(px(74.), px(2.))));
        assert_eq!(marks[1].center(), point(px(270.), px(112.)));
        assert_eq!(marks[2].top(), px(12.));
    });
}

#[test]
fn a_color_ramp_keeps_all_bars_and_the_active_value() {
    let mut app = themed_app();
    let color = app.update(|cx| cx.theme().chart_1);
    let shade = move |i: usize| color.opacity(0.25 + 0.75 * i as f32 / 255.);
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            BarChart::new("ramp", 0..256usize)
                .series_by_row(|&i| ("Value", i as u32 + 1, shade(i)))
                .grid(false)
                .x_axis(false)
                .y_axis(false)
                .w(px(360.))
                .h(px(200.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(|window, cx| {
        redraw(window, cx);
        let bars = window.painted_quads();
        for i in 0..256 {
            let color = shade(i);
            let bar = bars.iter().find(|q| q.background.as_solid() == Some(color)).unwrap();
            assert!(bar.bounds.size.width.as_f32() / window.scale_factor() <= 2.);
        }
        assert!(quads(shade(255), window)[0].size.height > px(100.));
    });
    focus_chart(cx);
    press(cx, "end");
    assert_eq!(datum(cx).as_deref(), Some("Value 256"));
}

#[test]
fn the_automatic_legend_is_outside_the_pointer_target() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            BarChart::new("bars", [1, 2])
                .series("A", |v| *v)
                .series("B", |v| *v)
                .x_axis(false)
                .y_axis(false)
                .w(px(360.))
                .h(px(200.))
        })
    });
    let (bar, key) = cx.update(|window, cx| {
        redraw(window, cx);
        let blocks = quads(cx.theme().chart_1, window);
        assert_eq!(blocks.len(), 3);
        (blocks[0].center(), blocks[2].center())
    });
    for (position, count) in [(bar, 1), (key, 0), (bar, 1)] {
        cx.simulate_mouse_move(position, None, Modifiers::default());
        cx.update(|w, cx| assert_eq!(bordered(cx.theme().border.opacity(0.5), w).len(), count));
    }
}

#[test]
fn automatic_bar_legends_follow_height_while_explicit_legends_keep_all_keys() {
    for (height, forced, visible) in [(200., false, true), (48., false, false), (48., true, true)] {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(move |_, _| {
            Example(move || {
                let chart = BarChart::new("bars", [1, 2])
                    .series("A", |v| *v)
                    .series("B", |v| *v)
                    .x_axis(false)
                    .y_axis(false)
                    .w(px(360.))
                    .h(px(height));
                if forced { chart.legend(true) } else { chart }
            })
        });
        cx.update(|window, cx| {
            redraw(window, cx);
            for color in [cx.theme().chart_1, cx.theme().chart_2] {
                let blocks = quads(color, window);
                assert_eq!(blocks.len(), 2 + usize::from(visible));
                assert!(blocks[0].size.height > px(0.));
            }
        });
    }
}

#[test]
fn striped_rows_keep_their_own_bounds_across_overlay_batches() {
    for count in [63, 64, 65, 129] {
        let mut app = themed_app();
        let (base, ink, solid) = app.update(|cx| (cx.theme().muted, cx.theme().chart_2, cx.theme().chart_1));
        let (_, cx) = app.add_window_view(move |_, _| {
            Example(move || {
                BarChart::new("mixed", 0..count * 2)
                    .series_by_row(|i| {
                        let fill = if i % 2 == 0 {
                            ChartFill::striped(base, ink)
                        } else {
                            ChartFill::solid(solid)
                        };
                        ("Count", i % 7 + 1, fill)
                    })
                    .legend(false)
                    .grid(false)
                    .x_axis(false)
                    .y_axis(false)
                    .w(px(720.))
                    .h(px(120.))
            })
        });
        cx.update(|window, cx| {
            redraw(window, cx);
            let patterns = stripes(ink, window);
            assert_eq!(patterns.len(), count);
            assert_eq!(patterns, quads(base, window));
            assert_eq!(quads(solid, window).len(), count);
        });
    }
}

#[test]
fn striped_bars_keep_their_paint_order_when_categories_overlap() {
    let mut app = themed_app();
    let (base, ink, tick) = app.update(|cx| (cx.theme().muted, cx.theme().chart_2, cx.theme().chart_3));
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            BarChart::new("narrow", 0..8)
                .series_with_fill("Part", ChartFill::striped(base, ink), |_| 2)
                .target("Goal", |_| 1)
                .target_color(tick)
                .legend(false)
                .grid(false)
                .x_axis(false)
                .y_axis(false)
                .w(px(2.))
                .h(px(100.))
        })
    });
    cx.update(|window, cx| {
        redraw(window, cx);
        let pattern = gpui::pattern_slash(ink, 2., 4.);
        let mut layers = Vec::new();
        for quad in window.painted_quads() {
            if layers.last() != Some(&quad.background) {
                layers.push(quad.background);
            }
        }
        assert!(layers.starts_with(&[base.into(), pattern, base.into(), pattern]));
        assert_eq!(layers.last().and_then(|bg| bg.as_solid()), Some(tick));
    });
}

#[test]
fn per_row_keys_match_the_bars_legend_and_tooltip_and_ignore_missing_values() {
    let mut app = themed_app();
    let (base, ink, solid) = app.update(|cx| (cx.theme().muted, cx.theme().chart_2, cx.theme().chart_1));
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let pending = ChartFill::striped(base, ink);
            let rows = [
                ("Mon", "Done", 2., solid.into()),
                ("Tue", "Pending", 4., pending),
                ("Wed", "Pending", 1., pending),
                ("Thu", "Absent", f64::NAN, pending),
            ];
            BarChart::new("days", rows)
                .label(|r| r.0)
                .series_by_row(|r| (r.1, r.2, r.3))
                .w(px(400.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(|window, cx| {
        redraw(window, cx);
        // The two pending bars share one legend entry. The absent row has no entry.
        let striped = stripes(ink, window);
        assert_eq!(striped.len(), 3);
        assert_eq!(striped.iter().filter(|b| b.size.height == px(8.)).count(), 1);
        assert_eq!(quads(solid, window).len(), 2);
    });
    focus_chart(cx);
    press(cx, "home");
    assert_eq!(datum(cx).as_deref(), Some("Mon: Done 2"));
    cx.update(|window, _| assert_eq!(stripes(ink, window).len(), 3));
    press(cx, "right");
    assert_eq!(datum(cx).as_deref(), Some("Tue: Pending 4"));
    cx.update(|window, _| assert_eq!(stripes(ink, window).len(), 4));
    press(cx, "end");
    assert_eq!(datum(cx).as_deref(), Some("Thu"));
}

#[test]
fn donut_legend_and_tooltip_follow_the_filtered_slice_fill() {
    let mut app = themed_app();
    let (base, ink) = app.update(|cx| (cx.theme().muted, cx.theme().chart_2));
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            PieChart::new("pie", [("Missing", f64::NAN), ("Waiting", 3.), ("Done", 1.)])
                .donut()
                .label(|r| r.0)
                .value(|r| r.1)
                .color(|_| ink)
                .fill(|r| {
                    if r.0 == "Done" {
                        ink.into()
                    } else {
                        ChartFill::striped(base, ink)
                    }
                })
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "home");
    assert_eq!(datum(cx).as_deref(), Some("Waiting: 3 (75%)"));
    cx.update(|window, _| assert_eq!(stripes(ink, window).len(), 2));
    press(cx, "end");
    assert_eq!(datum(cx).as_deref(), Some("Done: 1 (25%)"));
    cx.update(|window, _| assert_eq!(stripes(ink, window).len(), 1));
}

#[test]
fn horizontal_segments_share_geometry_with_the_pointer_and_skip_unused_capacity() {
    let mut app = themed_app();
    let (base, ink, tick) = app.update(|cx| (cx.theme().chart_3, cx.theme().chart_2, cx.theme().chart_5));
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            SegmentedBar::new("track", [("A", 5.), ("Empty", -1.), ("B", 2.), ("Gap", f64::NAN)])
                .label(|r| r.0)
                .value(|r| r.1)
                .fill(|r| {
                    if r.0 == "A" {
                        base.into()
                    } else {
                        ChartFill::striped(base, ink)
                    }
                })
                .capacity(10)
                .target("Goal", 5)
                .target_color(tick)
                .w(px(400.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(|window, cx| {
        redraw(window, cx);
        let blocks = quads(base, window);
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0], Bounds::new(point(px(20.), px(10.)), size(px(200.), px(12.))));
        assert_eq!(
            stripes(ink, window),
            [Bounds::new(point(px(220.), px(10.)), size(px(80.), px(12.)))]
        );
        assert_eq!(quads(tick, window)[0].center().x, px(220.));
    });
    for (x, text) in [
        (100., Some("A: 5 (50%), Goal 5")),
        (240., Some("B: 2 (20%), Goal 5")),
        (320., None),
    ] {
        cx.simulate_mouse_move(point(px(x), px(16.)), None, Modifiers::default());
        cx.update(redraw);
        assert_eq!(datum(cx).as_deref(), text);
    }
    focus_chart(cx);
    press(cx, "end");
    assert_eq!(datum(cx).as_deref(), Some("B: 2 (20%), Goal 5"));
    cx.update(|window, cx| {
        let panel = bordered(cx.theme().border.opacity(0.5), window)[0];
        assert!(panel.top() > px(22.));
        assert_eq!(panel.center().x, px(260.));
        assert!(quads(tick, window).iter().any(|b| b.size == size(px(2.), px(10.))));
    });
}

#[test]
fn segmented_bars_extend_the_scale_for_overflow_and_ignore_empty_rows() {
    for (value, expected) in [(0., None), (1e308, Some("A: big (50%)"))] {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(move |_, _| {
            Example(move || {
                SegmentedBar::new("track", [("A", value), ("B", value)])
                    .value(|r| r.1)
                    .label(|r| r.0)
                    .capacity(10)
                    .target("Ignored", f64::INFINITY)
                    .value_format(|_| "big")
                    .w(px(400.))
                    .h(px(20.))
            })
        });
        cx.simulate_accessibility_activation();
        cx.update(redraw);
        focus_chart(cx);
        press(cx, "home");
        assert_eq!(datum(cx).as_deref(), expected);
        cx.update(|window, cx| {
            assert_eq!(window.focused(cx).is_some(), expected.is_some());
            if expected.is_some() {
                assert_eq!(quads(cx.theme().chart_1, window)[0].size, size(px(200.), px(20.)));
            }
        });
    }
}

#[test]
fn a_target_extends_a_short_track_and_keeps_its_position_on_an_overflowing_track() {
    for (values, target, tick, share) in [([1., 1.], 4., 419., "25%"), ([1e308, 1e308], 1e308, 220., "50%")] {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(move |_, _| {
            Example(move || {
                div().pt(px(150.)).child(
                    SegmentedBar::new("track", values)
                        .value(|v| *v)
                        .label(|_| "Part")
                        .target("Goal", target)
                        .value_format(|_| "amount")
                        .w(px(400.)),
                )
            })
        });
        cx.simulate_accessibility_activation();
        cx.update(|window, cx| {
            redraw(window, cx);
            assert_eq!(quads(cx.theme().foreground, window)[0].center().x, px(tick));
        });
        focus_chart(cx);
        press(cx, "home");
        assert_eq!(datum(cx), Some(format!("Part: amount ({share}), Goal amount")));
        cx.update(|window, cx| {
            let panel = bordered(cx.theme().border.opacity(0.5), window)[0];
            assert!(panel.bottom() < px(160.));
        });
    }
}

#[test]
fn status_changes_update_the_selected_bar_and_its_key_together() {
    use std::{cell::Cell, rc::Rc};

    let mut app = themed_app();
    let pending = Rc::new(Cell::new(true));
    let changed = pending.clone();
    let (base, ink, solid) = app.update(|cx| (cx.theme().muted, cx.theme().chart_2, cx.theme().chart_1));
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let rows = if changed.get() {
                [("Mon", 3), ("Tue", 4)]
            } else {
                [("Tue", 7), ("Mon", 3)]
            };
            BarChart::new("bars", rows)
                .label(|r| r.0)
                .series_by_row(|r| {
                    if changed.get() && r.0 == "Tue" {
                        ("Pending", r.1, ChartFill::striped(base, ink))
                    } else {
                        ("Done", r.1, solid.into())
                    }
                })
                .legend(true)
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "end");
    assert_eq!(datum(cx).as_deref(), Some("Tue: Pending 4"));
    cx.update(|window, _| assert_eq!(stripes(ink, window).len(), 3));
    pending.set(false);
    cx.update(redraw);
    assert_eq!(datum(cx).as_deref(), Some("Tue: Done 7"));
    cx.update(|window, _| assert!(stripes(ink, window).is_empty()));
}

#[test]
fn custom_content_is_lazy_and_keeps_the_accessible_description() {
    use std::{cell::Cell, rc::Rc};

    let mut app = themed_app();
    let seen = Rc::new(Cell::new(false));
    let rendered = seen.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        let data = [("A", 1.), ("B", f64::NAN)];
        Example(move || {
            let rendered = rendered.clone();
            LineChart::new("orders", data.as_slice())
                .label(|row| row.0)
                .series("Sent", |row| row.1)
                .series("Paid", |row| row.1 * 2.)
                .value_format(|value| format!("{value} items"))
                .tooltip_content(move |tip, _, _| {
                    assert_eq!((tip.index, tip.label), (0, "A"));
                    assert_eq!(tip.rows.len(), 2);
                    assert_eq!(tip.rows[0].name.as_ref(), "Sent");
                    assert_eq!(tip.rows[1].value, 2.);
                    assert_eq!(tip.rows[1].formatted.as_ref(), "2 items");
                    rendered.set(true);
                    div().size(px(11.)).bg(gpui::red())
                })
                .into_any_element()
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    assert!(!seen.get());
    press(cx, "home");
    assert_eq!(datum(cx).as_deref(), Some("A: Sent 1 items, Paid 2 items"));
    assert!(seen.take());
    cx.update(|window, _| assert_eq!(quads(gpui::red(), window).len(), 1));
    press(cx, "end");
    assert_eq!(datum(cx).as_deref(), Some("B"));
    assert!(!seen.get());
    cx.update(|window, _| assert!(quads(gpui::red(), window).is_empty()));
}

#[test]
fn long_tooltips_fit_the_window_without_shortening_accessible_values() {
    let name = "Long reported value ".repeat(40);
    let title = "Accounting period ".repeat(40);
    let expected = format!("{title}: {name} 123");
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            LineChart::new("summary", [123])
                .label(|_| title.clone())
                .series(name.clone(), |n| *n)
                .x_axis(false)
                .y_axis(false)
                .h(px(120.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "home");
    for width in [360., 108., 520.] {
        cx.simulate_resize(size(px(width), px(200.)));
        cx.update(|w, cx| {
            redraw(w, cx);
            let panels = bordered(cx.theme().border.opacity(0.5), w);
            assert_eq!(panels.len(), 1);
            let panel = panels[0];
            assert!(panel.left() >= px(0.) && panel.right() <= w.viewport_size().width);
            assert!(panel.top() >= px(0.) && panel.bottom() <= w.viewport_size().height);
        });
        assert_eq!(datum(cx).as_deref(), Some(expected.as_str()));
    }
}

#[test]
fn oversized_custom_tooltips_are_bounded_in_both_dimensions() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            PieChart::new("parts", [1, 2])
                .value(|n| *n)
                .tooltip_content(|_, _, _| div().flex_none().size(px(900.)).bg(gpui::red()))
                .legend(false)
                .size(px(100.))
        })
    });
    cx.simulate_resize(size(px(240.), px(160.)));
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "home");
    cx.update(|w, cx| {
        let panels = bordered(cx.theme().border.opacity(0.5), w);
        assert_eq!(panels.len(), 1);
        assert!(panels[0].right() <= px(240.) && panels[0].bottom() <= px(160.));
        let content = w
            .painted_quads()
            .into_iter()
            .find(|q| q.background.as_solid() == Some(gpui::red()))
            .unwrap();
        let visible = content
            .bounds
            .intersect(&content.content_mask.bounds)
            .map(|p| px(p.as_f32() / w.scale_factor()));
        assert!(!visible.is_empty() && visible.intersect(&panels[0]) == visible);
    });
}

#[test]
fn custom_tooltips_preserve_original_indices_when_parts_are_filtered() {
    use std::{cell::Cell, rc::Rc};

    let mut app = themed_app();
    let index = Rc::new(Cell::new(None));
    let selected = index.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let selected = selected.clone();
            SegmentedBar::new("capacity", [0., 3., f64::NAN, 1.])
                .value(|value| *value)
                .target("Goal", 4)
                .tooltip_content(move |tip, _, _| {
                    selected.set(Some(tip.index));
                    assert_eq!(tip.rows[1].name.as_ref(), "Goal");
                    assert_eq!(tip.rows[1].value, 4.);
                    div().child(tip.rows[0].formatted.clone())
                })
        })
    });
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "home");
    assert_eq!(index.take(), Some(1));
    press(cx, "end");
    assert_eq!(index.take(), Some(3));
}

#[test]
fn sankey_selection_follows_ids_through_duplicate_and_changing_labels() {
    use std::{cell::Cell, rc::Rc};

    let mut app = themed_app();
    let renamed = Rc::new(Cell::new(false));
    let changed = renamed.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let translated = changed.get();
            SankeyChart::new("flow", [("in", "out", 4)])
                .source(|link| link.0)
                .target(|link| link.1)
                .value(|link| link.2)
                .node_label(move |id| match (translated, id) {
                    (false, _) => "Same",
                    (true, "in") => "Start",
                    _ => "Finish",
                })
                .w(px(400.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "home");
    assert_eq!(datum(cx).as_deref(), Some("Same: to Same 4"));
    press(cx, "right");
    assert_eq!(datum(cx).as_deref(), Some("Same: from Same 4"));
    renamed.set(true);
    cx.update(redraw);
    assert_eq!(datum(cx).as_deref(), Some("Finish: from Start 4"));
}

#[test]
fn horizontal_bars_share_a_zero_line_and_follow_the_vertical_cursor() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            BarChart::new("balance", [("A", -5), ("B", 3)])
                .horizontal()
                .label(|r| r.0)
                .series("Net", |r| r.1)
                .y_domain(-10, 10)
                .reference_line(0)
                .x_axis(false)
                .y_axis(false)
                .grid(false)
                .w(px(200.))
                .h(px(100.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.simulate_scale_factor_change(1.);
    cx.update(|window, cx| {
        redraw(window, cx);
        let bars = quads(cx.theme().chart_1, window);
        assert_eq!(bars.len(), 2);
        assert_eq!((bars[0].left(), bars[0].right()), (px(70.), px(120.)));
        assert_eq!((bars[1].left(), bars[1].right()), (px(120.), px(150.)));
        let line = window
            .painted_quads()
            .into_iter()
            .find(|q| matches!(q.border_style, gpui::BorderStyle::Dashed))
            .unwrap();
        assert_eq!(
            line.bounds.map(|v| px(v.as_f32())),
            Bounds::new(point(px(120.), px(10.)), size(px(1.), px(100.)))
        );
    });
    focus_chart(cx);
    press(cx, "home");
    assert_eq!(datum(cx).as_deref(), Some("A: Net -5"));
    press(cx, "down");
    assert_eq!(datum(cx).as_deref(), Some("B: Net 3"));
    press(cx, "up");
    assert_eq!(datum(cx).as_deref(), Some("A: Net -5"));
    cx.simulate_mouse_move(point(px(130.), px(82.)), None, Modifiers::default());
    cx.update(redraw);
    assert_eq!(datum(cx).as_deref(), Some("B: Net 3"));
}

#[test]
fn references_are_clipped_to_the_value_domain_and_do_not_extend_it() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            BarChart::new("bars", [1, 4])
                .series("Done", |n| *n)
                .reference_line(0)
                .reference_line(2)
                .reference_line(4)
                .reference_line(-10)
                .reference_line(100)
                .reference_line(f64::NAN)
                .reference_line(f64::INFINITY)
                .x_axis(false)
                .y_axis(false)
                .grid(false)
                .w(px(200.))
                .h(px(104.))
        })
    });
    cx.simulate_scale_factor_change(1.);
    cx.update(|window, cx| {
        redraw(window, cx);
        let bars = quads(cx.theme().chart_1, window);
        assert_eq!((bars[1].top(), bars[1].bottom()), (px(12.), px(112.)));
        let mut lines = bordered(cx.theme().muted_foreground, window);
        lines.sort_by_key(|b| b.top());
        assert_eq!(lines.len(), 3);
        for (line, y) in lines.into_iter().zip([12., 62., 111.]) {
            assert_eq!(line, Bounds::new(point(px(20.), px(y)), size(px(200.), px(1.))));
        }
    });
}

#[test]
fn horizontal_stacks_share_a_band_and_keep_the_target_out_of_the_total() {
    let mut app = themed_app();
    let tick = app.update(|cx| cx.theme().chart_4);
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            BarChart::new("progress", [()])
                .horizontal()
                .stacked()
                .series("Done", |_| 2)
                .series("Pending", |_| 1)
                .target_color(tick)
                .target("Goal", |_| 8)
                .legend(false)
                .x_axis(false)
                .y_axis(false)
                .w(px(400.))
                .h(px(100.))
        })
    });
    cx.update(|window, cx| {
        redraw(window, cx);
        let a = quads(cx.theme().chart_1, window)[0];
        let b = quads(cx.theme().chart_2, window)[0];
        let target = quads(tick, window)[0];
        assert_eq!(
            (a.left(), a.right(), b.left(), b.right()),
            (px(20.), px(120.), px(120.), px(170.))
        );
        assert_eq!((a.top(), a.bottom()), (b.top(), b.bottom()));
        assert_eq!((target.left(), target.right()), (px(418.), px(420.)));
    });
}

#[test]
fn dense_horizontal_groups_do_not_overpaint_the_next_row() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            BarChart::new("dense", 0..100)
                .horizontal()
                .series("A", |_| 1)
                .series("B", |_| 2)
                .legend(false)
                .x_axis(false)
                .y_axis(false)
                .w(px(200.))
                .h(px(100.))
        })
    });
    for scale in [1., 1.5, 2.] {
        cx.simulate_scale_factor_change(scale);
        cx.update(|window, cx| {
            redraw(window, cx);
            let a = quads(cx.theme().chart_1, window);
            let b = quads(cx.theme().chart_2, window);
            assert_eq!((a.len(), b.len()), ((50. * scale) as usize, a.len()));
            for (i, (a, b)) in a.iter().zip(&b).enumerate() {
                let y = px(10. * scale + (2 * i) as f32);
                assert_eq!((a.top() * scale).round(), y);
                assert_eq!((a.bottom() * scale).round(), y + px(1.));
                assert_eq!((b.top() * scale).round(), y + px(1.));
                assert_eq!((b.bottom() * scale).round(), y + px(2.));
            }
        });
    }
}

#[test]
fn horizontal_axes_fit_wide_names_and_exclude_the_tick_gutter_from_hits() {
    const LONG: &str = "New releases · 新品上市 · New releases · 新品上市";
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            BarChart::new("names", ["A", LONG, "C"])
                .horizontal()
                .label(|name| *name)
                .series("Visits", |_| 4)
                .w(px(240.))
                .h(px(200.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(|window, cx| {
        redraw(window, cx);
        let lines = quads(cx.theme().border.opacity(0.5), window);
        assert_eq!(lines.len(), 5);
        assert_eq!(lines[0].left(), px(140.));
        assert!(
            lines
                .iter()
                .all(|line| line.size.width == px(1.) && line.bottom() < px(210.))
        );
        assert!(lines.windows(2).all(|pair| pair[0].left() < pair[1].left()));
        let shaper = super::parts::Shaper::new(window);
        let label = LONG.into();
        let short = shaper.fit(&label, px(90.), window, cx).unwrap();
        assert!(short.width <= px(90.) && short.width > px(0.));
        assert!(short.len < LONG.len());
        assert!(shaper.fit(&label, px(0.), window, cx).is_none());
    });
    cx.simulate_mouse_move(point(px(180.), px(100.)), None, Modifiers::default());
    cx.update(redraw);
    assert_eq!(datum(cx).unwrap(), format!("{LONG}: Visits 4"));
    cx.simulate_mouse_move(point(px(180.), px(208.)), None, Modifiers::default());
    cx.update(redraw);
    assert!(datum(cx).is_none());
}

#[test]
fn duplicate_sibling_ids_do_not_share_a_cursor_or_tab_stop() {
    use std::{cell::Cell, rc::Rc};

    let mut app = themed_app();
    let renders = Rc::new(Cell::new(0));
    let count = renders.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            count.set(count.get() + 1);
            assert!(count.get() < 40, "a stationary pointer caused repeated redraws");
            div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .children(["One", "Two"].map(|name| {
                    SegmentedBar::new("same", [name])
                        .label(|v| *v)
                        .value(|_| 1)
                        .w(px(200.))
                        .h(px(20.))
                }))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "home");
    assert_eq!(datum(cx).as_deref(), Some("One: 1 (100%)"));
    focus_chart(cx);
    press(cx, "home");
    assert_eq!(datum(cx).as_deref(), Some("Two: 1 (100%)"));
    press(cx, "escape");
    let before = renders.get();
    cx.simulate_mouse_move(point(px(55.), px(20.)), None, Modifiers::default());
    cx.update(redraw);
    assert_eq!(datum(cx).as_deref(), Some("One: 1 (100%)"));
    assert!(renders.get() < before + 6);
}

#[test]
fn static_marks_have_no_focus_and_keep_nonzero_values_visible() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            div()
                .flex()
                .flex_col()
                .child(
                    BarChart::new_static([-0.01, 0., 0.01, f64::NAN])
                        .series("Small", |v| *v)
                        .y_domain(-100, 100)
                        .min_length(px(3.))
                        .max_bar_width(px(30.))
                        .bar_radius(px(0.))
                        .w(px(400.))
                        .h(px(104.)),
                )
                .child(
                    SegmentedBar::new_static([6.4, 0.])
                        .accessibility_label("Usage")
                        .capacity(7000)
                        .min_length(px(3.))
                        .value(|n| *n)
                        .w(px(400.))
                        .h(px(12.)),
                )
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    cx.update(|w, cx| {
        assert!(w.focused(cx).is_none());
        let marks = quads(cx.theme().chart_1, w);
        assert_eq!(marks.len(), 3);
        assert_eq!(marks[0].size, size(px(30.), px(3.)));
        assert_eq!(marks[1].size, size(px(30.), px(3.)));
        assert_eq!(marks[0].top(), marks[1].bottom());
        assert_eq!(marks[2].size.width, px(3.));
        assert!(
            accessibility_nodes(w)
                .values()
                .any(|n| n["aria"]["role"] == "Image" && n["aria"]["label"] == "Usage")
        );
    });
}

#[test]
fn a_bar_click_reports_the_series_and_keyboard_activation_reports_the_category() {
    use std::{cell::RefCell, rc::Rc};

    let mut app = themed_app();
    let events = Rc::new(RefCell::new(Vec::new()));
    let out = events.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let out = out.clone();
            BarChart::new("click", [("A", 10), ("B", 20)])
                .row_id(|r| r.0)
                .label(|r| r.0)
                .series("One", |r| r.1)
                .series("Two", |r| r.1 / 2)
                .legend(false)
                .x_axis(false)
                .y_axis(false)
                .on_activate(move |row, _, _| out.borrow_mut().push(row.clone()))
                .w(px(400.))
                .h(px(200.))
        })
    });
    cx.update(redraw);
    let second = cx.update(|w, cx| quads(cx.theme().chart_2, w)[1].center());
    cx.simulate_mouse_move(second, None, Modifiers::default());
    assert!(events.borrow().is_empty());
    cx.simulate_click(second, Modifiers::default());
    assert_eq!(
        &*events.borrow(),
        &[super::ChartActivation {
            series_id: None,
            index: 1,
            row_id: Some("B".into()),
            series: Some(1)
        }]
    );
    cx.simulate_click(point(px(25.), px(20.)), Modifiers::default());
    press(cx, "home");
    assert_eq!(events.borrow().len(), 1);
    press(cx, "enter");
    assert_eq!(
        events.borrow()[1],
        super::ChartActivation {
            series_id: None,
            index: 0,
            row_id: Some("A".into()),
            series: None
        }
    );
}

#[test]
fn segment_clicks_keep_original_indices_and_exclude_gaps_and_unused_capacity() {
    use std::{cell::RefCell, rc::Rc};

    let mut app = themed_app();
    let events = Rc::new(RefCell::new(Vec::new()));
    let out = events.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let out = out.clone();
            SegmentedBar::new("click", [("A", 2.), ("Skip", 0.), ("B", 2.)])
                .value(|r| r.1)
                .row_id(|r| r.0)
                .label(|r| r.0)
                .capacity(8)
                .segment_gap(px(4.))
                .target_tick(8)
                .on_activate(move |row, _, _| out.borrow_mut().push(row.clone()))
                .w(px(400.))
                .h(px(28.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    for x in [120., 250., 170.] {
        cx.simulate_click(point(px(x), px(20.)), Modifiers::default());
    }
    assert_eq!(
        &*events.borrow(),
        &[super::ChartActivation {
            series_id: None,
            index: 2,
            row_id: Some("B".into()),
            series: None
        }]
    );
    assert_eq!(datum(cx).as_deref(), Some("B: 2 (25%)"));
    press(cx, "home");
    press(cx, "space");
    assert_eq!(events.borrow()[1].index, 0);
}

#[test]
fn manual_ticks_and_full_tooltip_titles_keep_targets_out_of_totals() {
    use std::{cell::RefCell, rc::Rc};

    let mut app = themed_app();
    let ticks = Rc::new(RefCell::new(Vec::new()));
    let values = ticks.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let ticks = values.clone();
            div().pt(px(200.)).child(
                BarChart::new("hours", [("12/4", "December 4", 1039.)])
                    .label(|r| r.0)
                    .tooltip_title(|r| r.1)
                    .series("Hours", |r| r.2)
                    .series("More", |_| 10)
                    .target("Goal", |_| 1800)
                    .tooltip_total("Total")
                    .tooltip_position(super::ChartTooltipPosition::Above)
                    .value_format(|v| format!("{v:.1} h"))
                    .y_tick_values([2400., 0., f64::NAN, 1200., 1200.])
                    .y_tick_format(move |v| {
                        ticks.borrow_mut().push(v);
                        format!("{v:.0}")
                    })
                    .legend(false)
                    .w(px(400.))
                    .h(px(96.)),
            )
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    ticks.borrow_mut().clear();
    press(cx, "home");
    assert!(ticks.borrow().chunks(3).all(|v| v == [0., 1200., 2400.]));
    assert!(!ticks.borrow().is_empty());
    assert_eq!(
        datum(cx).as_deref(),
        Some("December 4: Hours 1039.0 h, More 10.0 h, Total 1049.0 h, Goal 1800.0 h")
    );
    cx.update(|w, cx| assert!(bordered(cx.theme().border.opacity(0.5), w)[0].bottom() < px(210.)));
}

#[test]
fn explicit_legends_reserve_space_outside_the_plot() {
    use super::ChartLegendPosition::{Bottom, Right, Top};

    for position in [Top, Right, Bottom] {
        let mut app = themed_app();
        let (_, cx) = app.add_window_view(move |_, _| {
            Example(move || {
                BarChart::new("chart", [1])
                    .series("A", |n| *n)
                    .legend_position(position)
                    .legend_align(gpui::JustifyContent::Start)
                    .x_axis(false)
                    .y_axis(false)
                    .w(px(340.))
                    .h(px(200.))
            })
        });
        cx.update(|w, cx| {
            redraw(w, cx);
            let marks = quads(cx.theme().chart_1, w);
            assert_eq!(marks.len(), 2);
            let (bar, key) = (marks[0], marks[1]);
            match position {
                Top => assert!(key.bottom() < bar.top()),
                Right => assert!(key.left() > bar.right()),
                Bottom => assert!(key.top() > bar.bottom()),
            }
        });
    }
}

#[test]
fn labels_format_only_the_visible_ends_of_signed_stacks() {
    use std::{cell::RefCell, rc::Rc};

    let mut app = themed_app();
    let labels = Rc::new(RefCell::new(Vec::new()));
    let values = labels.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let seen = values.clone();
            BarChart::new_static([("A", 5., 2.), ("B", -1., -3.), ("C", 1., -4.)])
                .stacked()
                .label(|r| r.0)
                .x_axis(true)
                .series("A", |r| r.1)
                .series("B", |r| r.2)
                .y_domain(-4., 7.)
                .value_format(move |v| {
                    seen.borrow_mut().push(v);
                    format!("{v}")
                })
                .value_labels(true)
                .w(px(400.))
                .h(px(200.))
        })
    });
    cx.update(|w, cx| {
        labels.borrow_mut().clear();
        redraw(w, cx);
        let mut printed = labels.borrow().clone();
        printed.sort_by(f64::total_cmp);
        assert_eq!(printed, [-4., -4., 1., 7.]);
        let ends = quads(cx.theme().chart_2, w);
        assert!(ends[0].top() >= px(26.));
        assert!(ends[1].bottom() < px(178.));
    });
}

#[test]
fn donut_activation_skips_the_center_and_uses_the_unfiltered_source_row() {
    use std::{cell::RefCell, rc::Rc};

    let mut app = themed_app();
    let events = Rc::new(RefCell::new(Vec::new()));
    let out = events.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let events = out.clone();
            PieChart::new("ring", [("A", 1.), ("Zero", 0.), ("Missing", f64::NAN), ("D", 1.)])
                .row_id(|r| r.0)
                .label(|r| r.0)
                .value(|r| r.1)
                .donut()
                .center_label("2")
                .value_labels(true)
                .legend(false)
                .size(px(200.))
                .on_activate(move |row, _, _| events.borrow_mut().push(row.clone()))
        })
    });
    cx.update(redraw);
    cx.simulate_click(point(px(120.), px(110.)), Modifiers::default());
    assert!(events.borrow().is_empty());
    cx.simulate_click(point(px(42.), px(110.)), Modifiers::default());
    assert_eq!(
        &*events.borrow(),
        &[super::ChartActivation {
            series_id: None,
            index: 3,
            row_id: Some("D".into()),
            series: None
        }]
    );
}

#[test]
fn dense_bar_activation_keeps_the_row_whose_extreme_was_drawn() {
    use std::{cell::Cell, rc::Rc};
    let mut app = themed_app();
    let index = Rc::new(Cell::new(None));
    let recorded = index.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let recorded = recorded.clone();
            BarChart::new("dense", 0..4096)
                .series("Peak", |&i| if i == 2222 { 100 } else { 0 })
                .x_axis(false)
                .y_axis(false)
                .grid(false)
                .w(px(40.))
                .h(px(104.))
                .on_activate(move |row, _, _| recorded.set(Some(row.index)))
        })
    });
    let at = cx.update(|w, cx| {
        redraw(w, cx);
        let marks = quads(cx.theme().chart_1, w);
        assert_eq!(marks.len(), 1);
        marks[0].center()
    });
    cx.simulate_click(at, Modifiers::default());
    assert_eq!(index.get(), Some(2222));
}

#[test]
fn a_business_total_can_override_overlapping_series() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            LineChart::new("hours", [(8, 5, 9)])
                .label(|_| "Fri")
                .series("A", |row| row.0)
                .series("B", |row| row.1)
                .tooltip_total_by("Total", |row| row.2)
                .w(px(400.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "home");
    assert_eq!(datum(cx).as_deref(), Some("Fri: A 8, B 5, Total 9"));
}

#[test]
fn shared_legend_keys_match_the_chart() {
    struct Keys;
    impl Render for Keys {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let fill = ChartFill::solid(cx.theme().chart_3);
            div()
                .flex()
                .flex_col()
                .child(fill.legend_item("Key", cx))
                .child(fill.swatch(px(14.)))
        }
    }
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Keys);
    cx.update(|w, cx| {
        redraw(w, cx);
        let keys = quads(cx.theme().chart_3, w);
        assert_eq!(keys[0].size.width, cx.theme().metrics().chart_legend_swatch);
        assert_eq!(keys[1].size.width, px(14.));
    });
}

#[test]
fn time_gaps_preserve_source_indices_across_sorting_and_filtering() {
    use chrono::NaiveDate;
    use std::{cell::RefCell, rc::Rc};
    let mut app = themed_app();
    let result = Rc::new(RefCell::new(Vec::new()));
    let out = result.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let out = out.clone();
            BarChart::new("dates", [5, 1, 2, 12])
                .row_id(|v| *v as usize)
                .x_time(|&d| NaiveDate::from_ymd_opt(2026, 1, d).unwrap())
                .x_domain(1767225600000i64, 1767571200000i64)
                .series("Count", |d| *d)
                .y_axis(false)
                .x_axis(false)
                .on_activate(move |event, _, _| out.borrow_mut().push(event.clone()))
                .w(px(400.))
                .h(px(180.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    let bars = cx.update(|w, cx| quads(cx.theme().chart_1, w));
    assert_eq!(bars.len(), 3);
    let x = |i: usize| bars[i].center().x;
    assert!(((x(2) - x(1)) / (x(1) - x(0)) - 3.).abs() < 0.02);
    focus_chart(cx);
    press(cx, "home");
    assert_eq!(datum(cx).as_deref(), Some("2026-01-01: Count 1"));
    press(cx, "enter");
    assert_eq!(result.borrow()[0].index, 1);
    assert_eq!(result.borrow()[0].row_id, Some(1usize.into()));
    cx.simulate_click(bars[1].center(), Modifiers::default());
    assert_eq!(result.borrow()[1].index, 2);
}

#[test]
fn scatter_separates_duplicate_x_by_height_and_omits_nonpositive_log_values() {
    use std::{cell::RefCell, rc::Rc};
    let mut app = themed_app();
    let result = Rc::new(RefCell::new(Vec::new()));
    let out = result.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let out = out.clone();
            super::ScatterChart::new("points", [(8., 1.), (4., 100.), (4., 10.), (0., 0.), (f64::NAN, 10.)])
                .x_value(|r| r.0)
                .x_axis(false)
                .y_axis(false)
                .y_domain(1, 100)
                .y_log(true)
                .series("Value", |r| r.1)
                .on_activate(move |event, _, _| out.borrow_mut().push(event.clone()))
                .w(px(400.))
                .h(px(204.))
        })
    });
    cx.update(redraw);
    let dots = cx.update(|w, cx| quads(cx.theme().chart_1, w));
    assert_eq!(dots.len(), 3);
    assert_eq!(dots[0].center().x, dots[1].center().x);
    assert!((dots[1].center().y - (dots[2].center().y + dots[0].center().y) / 2.).abs() <= px(1.));
    for dot in &dots {
        cx.simulate_click(dot.center(), Modifiers::default());
    }
    cx.simulate_click(point(px(80.), px(90.)), Modifiers::default());
    assert_eq!(
        result.borrow().iter().map(|r| (r.index, r.series)).collect::<Vec<_>>(),
        vec![(1, Some(0)), (2, Some(0)), (0, Some(0))]
    );
}

#[test]
fn overlays_references_and_secondary_values_are_not_part_of_bar_totals() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            BarChart::new("combo", [10, 20, 30])
                .label(|v| v.to_string())
                .series("Hours", |v| *v)
                .moving_average(
                    super::ChartSeries::new("Mean")
                        .stroke(super::ChartStroke::new(gpui::black(), px(1.)).dashed(px(3.), px(2.))),
                    3,
                    |v| *v,
                )
                .secondary_series("Rate", |v| *v as f64 / 100.)
                .secondary_domain(0, 1)
                .secondary_format(|v| format!("{:.0}%", v * 100.))
                .secondary_title("Rate")
                .named_reference_line("Goal", 25, gpui::black())
                .reference_band("Band", 18, 25, gpui::black().opacity(0.1))
                .x_axis_title("Day")
                .y_axis_title("Volume")
                .y_unit("h")
                .tooltip_total("Total")
                .w(px(480.))
                .h(px(260.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    press(cx, "end");
    assert_eq!(
        datum(cx).as_deref(),
        Some("30: Hours 30, Total 30, Mean 20, Rate 30%, Goal 25, Band 18 – 25")
    );
    press(cx, "home");
    assert!(!datum(cx).unwrap().contains("Mean"));
}

#[test]
fn controlled_selection_steps_from_the_external_index_and_only_notifies_on_changes() {
    use std::{cell::RefCell, rc::Rc};
    let mut app = themed_app();
    let events = Rc::new(RefCell::new(Vec::new()));
    let out = events.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let out = out.clone();
            PieChart::new("selection", [0, 1, 2, 0, 4])
                .label(|v| v.to_string())
                .row_id(|v| *v as usize)
                .value(|v| *v)
                .selected(Some(2))
                .legend(false)
                .on_selection_change(move |event, _, _| out.borrow_mut().push(event.clone()))
                .size(px(200.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    assert!(events.borrow().is_empty());
    press(cx, "right");
    cx.run_until_parked();
    cx.update(redraw);
    assert_eq!(events.borrow().len(), 1);
    assert_eq!(events.borrow()[0].as_ref().unwrap().index, 4);
    assert!(datum(cx).unwrap().starts_with("2:"));
    press(cx, "escape");
    cx.run_until_parked();
    assert_eq!(events.borrow().last(), Some(&None));
}

#[test]
fn status_placeholders_replace_stale_series_and_skip_chart_focus() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            div()
                .flex()
                .flex_col()
                .child(
                    BarChart::new("busy", [1])
                        .series("A", |v| *v)
                        .status(super::ChartStatus::Loading),
                )
                .child(
                    PieChart::new("empty", [0])
                        .value(|v| *v)
                        .status(super::ChartStatus::Auto),
                )
                .child(
                    super::ScatterChart::new("failed", [2])
                        .series("B", |v| *v)
                        .status(super::ChartStatus::Error("Timeout".into())),
                )
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    cx.update(|w, cx| {
        assert!(w.focused(cx).is_none());
        assert!(quads(cx.theme().chart_1, w).is_empty());
        let nodes = accessibility_nodes(w);
        assert!(
            nodes
                .values()
                .any(|n| n["aria"]["role"] == "Alert" && n["aria"]["label"] == "Timeout")
        );
        assert_eq!(nodes.values().filter(|n| n["aria"]["role"] == "Status").count(), 2);
    });
}

#[test]
fn shared_scale_and_stacked_minima_leave_zero_empty_and_preserve_outer_bounds() {
    let scale = super::SegmentScale::from_rows([[1., 2., f64::NAN], [4., 5., -1.]]).include(8);
    assert_eq!(scale.capacity(), 9.);
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            BarChart::new("stack", [1, -1])
                .series("Big", |v| *v as f64 * 9.999)
                .series("Zero", |_| 0)
                .series("Small", |v| *v as f64 * 0.001)
                .stacked()
                .min_length(px(4.))
                .y_domain(-10, 10)
                .legend(false)
                .x_axis(false)
                .y_axis(false)
                .w(px(320.))
                .h(px(204.))
        })
    });
    cx.update(redraw);
    cx.update(|w, cx| {
        let bars = quads(cx.theme().chart_1, w);
        assert!(quads(cx.theme().chart_2, w).is_empty());
        let small = quads(cx.theme().chart_3, w);
        assert_eq!(small.len(), 2);
        for i in 0..2 {
            assert_eq!(small[i].size.height, px(4.));
            assert_eq!(bars[i].size.height, px(96.));
        }
    });
}

#[test]
fn legend_toggle_preserves_series_numbers_and_can_restore_an_empty_plot() {
    use std::{cell::RefCell, rc::Rc};
    let mut app = themed_app();
    let changes = Rc::new(RefCell::new(Vec::new()));
    let clicks = Rc::new(RefCell::new(Vec::new()));
    let out = changes.clone();
    let events = clicks.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let out = out.clone();
            let events = events.clone();
            BarChart::new("key", [1])
                .series("One", |_| 10)
                .series("Two", |_| 20)
                .status(super::ChartStatus::Auto)
                .legend_height(px(30.))
                .on_legend_change(move |event, _, _| out.borrow_mut().push(*event))
                .on_activate(move |event, _, _| events.borrow_mut().push(event.clone()))
                .w(px(360.))
                .h(px(210.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    let legend = cx.update(|w, cx| {
        quads(cx.theme().chart_1, w)
            .into_iter()
            .find(|q| q.size.width <= px(10.))
            .unwrap()
            .center()
    });
    cx.simulate_click(legend, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(
        changes.borrow().as_slice(),
        &[super::ChartLegendChange {
            index: 0,
            visible: false
        }]
    );
    let bar = cx.update(|w, cx| {
        quads(cx.theme().chart_2, w)
            .into_iter()
            .find(|q| q.size.width > px(10.))
            .unwrap()
            .center()
    });
    cx.simulate_click(bar, Modifiers::default());
    assert_eq!(clicks.borrow().len(), 1);
    assert_eq!(clicks.borrow()[0].series, Some(1));
    let second = cx.update(|w, cx| {
        quads(cx.theme().chart_2, w)
            .into_iter()
            .find(|q| q.size.width <= px(10.) && q.center().y > px(170.))
            .unwrap()
            .center()
    });
    cx.simulate_click(second, Modifiers::default());
    cx.run_until_parked();
    cx.update(|w, cx| {
        assert!(quads(cx.theme().chart_2, w).iter().all(|q| q.size.width <= px(10.)));
        assert_eq!(
            accessibility_nodes(w)
                .values()
                .filter(|n| n["aria"]["role"] == "CheckBox")
                .count(),
            2
        );
    });
    press(cx, "space");
    cx.run_until_parked();
    assert_eq!(
        changes.borrow().last().copied(),
        Some(super::ChartLegendChange {
            index: 1,
            visible: true
        })
    );
    cx.update(|w, cx| assert!(quads(cx.theme().chart_2, w).iter().any(|q| q.size.width > px(10.))));
}

#[test]
fn updates_follow_keys_retarget_midflight_and_stop_scheduling() {
    use std::{cell::Cell, rc::Rc};
    let mut app = themed_app();
    let duration = app.update(|cx| {
        cx.set_reduce_motion(false);
        cx.theme().motion_tokens().duration_enter
    });
    let rows = Rc::new(Cell::new([("A", 20), ("B", 50)]));
    let data = rows.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            BarChart::new("progress", data.get())
                .series("Value", |r| r.1)
                .row_id(|r| r.0)
                .x_axis(false)
                .y_axis(false)
                .animate_changes(true)
                .y_domain(0, 100)
                .w(px(320.))
                .h(px(204.))
        })
    });
    let height = |cx: &mut VisualTestContext| cx.update(|w, cx| quads(cx.theme().chart_1, w)[0].size.height);
    cx.update(redraw);
    assert_eq!(height(cx), px(40.));
    rows.set([("B", 90), ("A", 40)]);
    cx.update(redraw);
    assert_eq!(height(cx), px(100.));
    cx.executor().advance_clock(duration / 2);
    cx.update(|w, cx| assert_eq!(w.simulate_next_frame(cx), 1));
    cx.run_until_parked();
    let half = height(cx);
    assert!(half > px(100.) && half < px(180.));
    rows.set([("B", 10), ("A", 50)]);
    cx.update(redraw);
    assert_eq!(height(cx), half);
    cx.executor().advance_clock(duration);
    cx.update(|w, cx| assert_eq!(w.simulate_next_frame(cx), 1));
    cx.run_until_parked();
    assert_eq!(height(cx), px(20.));
    cx.update(|w, cx| assert_eq!(w.simulate_next_frame(cx), 0));
    rows.set([("B", 100), ("A", 30)]);
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        redraw(w, cx);
    });
    assert_eq!(height(cx), px(200.));
}

#[test]
fn a_minimum_angle_moves_the_hit_area_without_changing_the_value_or_total() {
    use std::{cell::Cell, rc::Rc};
    let mut app = themed_app();
    let result = Rc::new(Cell::new(None));
    let out = result.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let out = out.clone();
            PieChart::new("min-angle", [("Missing", 0.), ("Small", 0.1), ("Rest", 99.9)])
                .series_by_row(|&(name, value)| (name, value, gpui::black()))
                .min_angle(15.)
                .legend(false)
                .tooltip_total("Sum")
                .on_activate(move |event, _, _| out.set(Some(event.index)))
                .size(px(200.))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    let at = point(px(128.), px(45.));
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_click(at, Modifiers::default());
    assert_eq!(result.get(), Some(1));
    assert_eq!(datum(cx).as_deref(), Some("Small: 0.1 (0.1%), Sum 100"));
}

#[test]
fn all_static_chart_kinds_render_without_focus_even_with_interaction_options() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            let rows = [1, 2, 3];
            let style = super::ChartSeries::new("Values")
                .fill(ChartFill::checkerboard(gpui::white(), gpui::black(), 3.))
                .stroke(super::ChartStroke::new(gpui::black(), px(1.)).dashed(px(2.), px(2.)));
            div()
                .flex()
                .flex_wrap()
                .w(px(540.))
                .child(
                    BarChart::new_static(rows)
                        .series("Values", |v| *v)
                        .interactive(true)
                        .size(px(140.)),
                )
                .child(
                    LineChart::new_static(rows)
                        .series("Values", |v| *v)
                        .animate_changes(true)
                        .size(px(140.)),
                )
                .child(
                    AreaChart::new_static(rows)
                        .series_with_style(style.clone(), |v| *v)
                        .size(px(140.)),
                )
                .child(
                    super::ScatterChart::new_static(rows)
                        .series_with_style(style.clone(), |v| *v)
                        .size(px(140.)),
                )
                .child(PieChart::new_static(rows).value(|v| *v).size(px(140.)))
                .child(
                    SegmentedBar::new_static(rows)
                        .value(|v| *v)
                        .interactive_legend(true)
                        .size(px(140.)),
                )
                .child(
                    CandlestickChart::new_static(rows)
                        .open(|_| 1)
                        .low(|_| 0)
                        .high(|_| 4)
                        .close(|v| *v)
                        .size(px(140.)),
                )
                .child(
                    RadarChart::new_static(rows)
                        .series_with_style(style, |v| *v)
                        .size(px(140.)),
                )
                .child(
                    SankeyChart::new_static(rows)
                        .source(|v| v.to_string())
                        .target(|v| (v + 1).to_string())
                        .value(|v| *v)
                        .size(px(140.)),
                )
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    cx.update(|w, cx| assert!(w.focused(cx).is_none()));
}

#[test]
fn duplicate_animated_charts_never_retarget_each_other() {
    let mut app = themed_app();
    app.update(|cx| cx.set_reduce_motion(false));
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            div().flex().flex_col().children([10, 70].map(|v| {
                SegmentedBar::new("shared", [v])
                    .value(|v| *v)
                    .capacity(100)
                    .animate_changes(true)
                    .h(px(12.))
                    .w(px(200.))
            }))
        })
    });
    for _ in 0..3 {
        cx.update(|w, cx| {
            redraw(w, cx);
            let rows = quads(cx.theme().chart_1, w);
            assert_eq!(
                rows.iter().map(|r| r.size.width).collect::<Vec<_>>(),
                [px(20.), px(140.)]
            );
            assert_eq!(w.simulate_next_frame(cx), 0);
        });
    }
}

#[test]
fn radar_and_sankey_activate_the_accessible_spoke_and_node() {
    use std::{cell::RefCell, rc::Rc};
    let mut app = themed_app();
    let result = Rc::new(RefCell::new(Vec::new()));
    let out = result.clone();
    let (_, cx) = app.add_window_view(move |_, _| {
        Example(move || {
            let first = out.clone();
            let second = out.clone();
            div()
                .flex()
                .flex_col()
                .child(
                    RadarChart::new("radar", ["A", "B", "C"])
                        .label(|s| *s)
                        .row_id(|s| *s)
                        .series("Value", |_| 2)
                        .on_activate(move |event, _, _| first.borrow_mut().push(event.row_id.clone()))
                        .size(px(200.)),
                )
                .child(
                    SankeyChart::new("flow", [("Source", "Target", 10)])
                        .source(|r| r.0)
                        .target(|r| r.1)
                        .value(|r| r.2)
                        .node_label(|_| "Same label")
                        .on_activate(move |event, _, _| second.borrow_mut().push(event.row_id.clone()))
                        .size(px(200.)),
                )
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    for _ in 0..2 {
        focus_chart(cx);
        press(cx, "end");
        assert!(datum(cx).is_some());
        press(cx, "enter");
    }
    assert_eq!(result.borrow().as_slice(), [Some("C".into()), Some("Target".into())]);
}

#[test]
fn a_table_can_keep_pointer_tooltips_and_skip_plot_tab_stops() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| {
        Example(|| {
            div().flex().flex_col().children((0..100usize).map(|i| {
                SegmentedBar::new(("row", i), [1, 3])
                    .label(|v| v.to_string())
                    .value(|v| *v)
                    .tab_stop(false)
                    .w(px(200.))
                    .h(px(12.))
                    .flex_none()
            }))
        })
    });
    cx.simulate_accessibility_activation();
    cx.update(redraw);
    focus_chart(cx);
    cx.update(|w, cx| assert!(w.focused(cx).is_none()));
    cx.simulate_mouse_move(point(px(43.), px(16.)), None, Modifiers::default());
    assert_eq!(datum(cx).as_deref(), Some("1: 1 (25%)"));
}
mod contracts;
mod layers;
