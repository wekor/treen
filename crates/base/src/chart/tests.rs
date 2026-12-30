use super::{
    CategoryAxis, SankeyGraph, ValueAxis, extent, from_circle, monotone_controls, on_circle, pie_layout, stack,
};
use gpui::{point, px};

#[test]
fn slice_boundaries_skip_empty_parts_and_exclude_the_right_edge() {
    let ends: Vec<_> = pie_layout(&[0., 1., 0., 3., 0.]).map(|s| s.turns.1).collect();
    let at = |position| super::slice_at(&ends, position);
    assert_eq!(at(-0.01), None);
    assert_eq!(at(0.), Some(1));
    assert_eq!(at(0.25), Some(3));
    assert_eq!(at(1.), None);
    assert_eq!(at(f32::NAN), None);
    assert_eq!(super::slice_at(&[], 0.), None);
}

#[test]
fn capacity_and_target_share_the_scale_even_when_the_total_overflows() {
    let (parts, tick) = super::segment_layout(&[1., 3.], 8., Some(6.));
    assert_eq!(tick, Some(0.75));
    assert_eq!(parts.map(|p| p.share).collect::<Vec<_>>(), [0.125, 0.375]);
    assert_eq!(super::slice_at(&[0.125, 0.5], 0.5), None);
    let (parts, tick) = super::segment_layout(&[f64::MAX, f64::MAX], 0., Some(f64::MAX));
    assert_eq!(tick, Some(0.5));
    assert_eq!(parts.last().unwrap().turns, (0.5, 1.));
    let (parts, tick) = super::segment_layout(&[f64::NAN, -1., 0.], f64::INFINITY, Some(0.));
    assert_eq!(tick, Some(0.));
    assert!(parts.into_iter().all(|part| part.share == 0.));
    assert_eq!(super::segment_layout(&[], 0., Some(f64::INFINITY)).1, None);
}

#[test]
fn only_the_focused_chart_prepares_keyboard_destinations() {
    use gpui::{Context, IntoElement, ParentElement as _, Render, TestAppContext, Window, div};
    use std::cell::Cell;

    #[derive(Default)]
    struct Charts {
        reads: [Cell<usize>; 2],
    }

    impl Render for Charts {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let mut page = div();
            for (panel, reads) in self.reads.iter().enumerate() {
                reads.set(0);
                let chart = super::keyed_chart_root(
                    ("chart", panel),
                    None,
                    100_000,
                    true,
                    |i| {
                        reads.set(reads.get() + 1);
                        Some(i.into())
                    },
                    window,
                    cx,
                );
                page = page.child(chart.root);
            }
            page
        }
    }

    let mut app = TestAppContext::single();
    let (view, cx) = app.add_window_view(|_, _| Charts::default());
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let counts = |cx: &gpui::App| view.read(cx).reads.each_ref().map(Cell::get);
        assert_eq!(counts(cx), [0, 0]);
        window.focus_next(cx);
        window.draw(cx).clear(cx);
        assert!(matches!(counts(cx), [1..=4, 0]));
        window.focus_next(cx);
        window.draw(cx).clear(cx);
        assert!(matches!(counts(cx), [0, 1..=4]));
        window.blur(cx);
        window.draw(cx).clear(cx);
        assert_eq!(counts(cx), [0, 0]);
    });
}

#[test]
fn value_axis_ends_on_round_ticks_that_enclose_the_data() {
    for (low, high, ticks, expected) in [
        (0., 305., 4, vec![0., 100., 200., 300., 400.]),
        (0., 0.83, 4, vec![0., 0.2, 0.4, 0.6, 0.8, 1.]),
        (-40., 90., 4, vec![-50., 0., 50., 100.]),
        (0., 5., 5, vec![0., 1., 2., 3., 4., 5.]),
        // Flat and unusable ranges still produce an axis.
        (7., 7., 4, vec![0., 2., 4., 6., 8.]),
        (-7., -7., 4, vec![-8., -6., -4., -2., 0.]),
        (0., 0., 4, vec![0., 0.2, 0.4, 0.6, 0.8, 1.]),
        (f64::NAN, 3., 4, vec![0., 0.2, 0.4, 0.6, 0.8, 1.]),
        (9., 1., 2, vec![0., 0.5, 1.]),
    ] {
        let axis = ValueAxis::fit(low, high, ticks);
        let got: Vec<f64> = axis.ticks().collect();
        assert_eq!(got.len(), expected.len(), "{low}..{high}: {got:?}");
        for (got, expected) in got.iter().zip(&expected) {
            assert!((got - expected).abs() < 1e-9, "{low}..{high}: {got} != {expected}");
        }
        assert!(axis.min <= low.min(high) || !low.is_finite() || low > high);
    }
}

#[test]
fn exact_axis_keeps_its_ends_and_reports_positions_outside_them() {
    let axis = ValueAxis::exact(20., 60., 4);
    assert_eq!(axis.ticks().collect::<Vec<_>>(), [20., 30., 40., 50., 60.]);
    assert_eq!(axis.fraction(20.), 0.);
    assert_eq!(axis.fraction(50.), 0.75);
    assert_eq!(axis.fraction(70.), 1.25);
    assert_eq!(axis.baseline(), 20.);
    assert_eq!(ValueAxis::exact(-10., 10., 2).baseline(), 0.);
    assert_eq!(ValueAxis::exact(-10., -2., 2).baseline(), -2.);
    // Reversed or empty ranges fall back instead of dividing by zero.
    assert_eq!(
        ValueAxis::exact(5., 5., 0),
        ValueAxis {
            min: 0.,
            max: 1.,
            step: 1.
        }
    );
}

#[test]
fn dense_ticks_cover_the_domain_uniformly_without_repeating_endpoints() {
    for axis in [
        ValueAxis::exact(0., 2000., 2000),
        ValueAxis::fit(0., 2000., usize::MAX),
        ValueAxis {
            min: 0.,
            max: 2000.,
            step: 1.,
        },
    ] {
        let ticks: Vec<_> = axis.ticks().collect();
        assert_eq!(ticks.len(), 1001);
        assert_eq!(ticks.first(), Some(&0.));
        assert_eq!(ticks.last(), Some(&2000.));
        assert!(ticks.windows(2).all(|pair| pair[1] - pair[0] == 2.));
    }
    let offset = 1e16;
    let ticks = ValueAxis::exact(offset, offset + 4., 4).ticks().collect::<Vec<_>>();
    assert_eq!(ticks, [offset, offset + 2., offset + 4.]);
    assert_eq!(ValueAxis::exact(-0.3, 0.3, 6).ticks().nth(3), Some(0.));
}

#[test]
fn extreme_finite_values_keep_positions_and_ticks_finite() {
    for axis in [
        ValueAxis::fit(0., f64::MAX, 4),
        ValueAxis::fit(-f64::MAX, f64::MAX, 4),
        ValueAxis::exact(-f64::MAX, f64::MAX, 1),
        ValueAxis::exact(0., f64::from_bits(1), 4),
    ] {
        assert!(axis.step.is_finite() && axis.step > 0.);
        assert_eq!(axis.fraction(axis.min), 0.);
        assert_eq!(axis.fraction(axis.max), 1.);
        let ticks: Vec<_> = axis.ticks().collect();
        assert_eq!(ticks.first(), Some(&axis.min));
        assert_eq!(ticks.last(), Some(&axis.max));
        assert!(ticks.iter().all(|tick| tick.is_finite()));
        assert!(ticks.windows(2).all(|pair| pair[0] < pair[1]));
    }
    assert_eq!(ValueAxis::exact(-f64::MAX, f64::MAX, 4).fraction(0.), 0.5);
    let unit = ValueAxis::exact(0., 1., 4);
    assert!(unit.fraction(1e40).is_finite() && unit.fraction(1e40) > 1.);
    assert!(unit.fraction(-1e40).is_finite() && unit.fraction(-1e40) < 0.);
}

#[test]
fn categories_are_centered_in_bands_or_spread_between_the_edges() {
    let bands = CategoryAxis { len: 4, banded: true };
    assert_eq!([0, 1, 3].map(|i| bands.center(i)), [0.125, 0.375, 0.875]);
    assert_eq!(bands.spacing(), 0.25);
    assert_eq!(
        [-0.2, 0., 0.24, 0.25, 0.99, 1.7].map(|f| bands.index_at(f)),
        [0, 0, 0, 1, 3, 3].map(Some)
    );

    let points = CategoryAxis { len: 5, banded: false };
    assert_eq!([0, 1, 4].map(|i| points.center(i)), [0., 0.25, 1.]);
    assert_eq!(
        [-1., 0.12, 0.13, 0.6, 2.].map(|f| points.index_at(f)),
        [0, 0, 1, 2, 4].map(Some)
    );

    let single = CategoryAxis { len: 1, banded: false };
    assert_eq!(
        (single.center(0), single.spacing(), single.index_at(0.9)),
        (0.5, 1., Some(0))
    );
    for banded in [false, true] {
        let empty = CategoryAxis { len: 0, banded };
        assert_eq!((empty.spacing(), empty.index_at(0.5)), (0., None));
        assert_eq!(CategoryAxis { len: 3, banded }.index_at(f32::NAN), None);
    }
}

#[test]
fn stacks_grow_away_from_zero_and_skip_missing_values() {
    let spans = stack(&[&[1., -2., f64::NAN], &[3., 4., 5.], &[-1., -1.]]);
    assert_eq!(spans[0], [(0., 1.), (0., -2.), (0., 0.)]);
    assert_eq!(spans[1], [(1., 4.), (0., 4.), (0., 5.)]);
    assert_eq!(spans[2], [(0., -1.), (-2., -3.), (5., 5.)]);
    assert!(stack(&[]).is_empty());
}

#[test]
fn extent_ignores_values_that_cannot_be_drawn() {
    assert_eq!(extent([3., f64::NAN, -2., f64::INFINITY]), Some((-2., 3.)));
    assert_eq!(extent([f64::NAN]), None);
    assert_eq!(extent([]), None);
}

#[test]
fn smooth_curves_stay_between_neighboring_points() {
    let at = |x: f32, y: f32| point(px(x), px(y));
    // A spike between flat runs would overshoot with a natural spline.
    let points = [at(0., 10.), at(10., 10.), at(20., 90.), at(30., 90.), at(40., 0.)];
    let controls = monotone_controls(&points);
    assert_eq!(controls.len(), points.len() - 1);
    for (i, [first, second]) in controls.iter().enumerate() {
        let (low, high) = (points[i].y.min(points[i + 1].y), points[i].y.max(points[i + 1].y));
        for control in [first, second] {
            assert!(control.y >= low && control.y <= high, "segment {i}: {control:?}");
            assert!(control.x > points[i].x && control.x < points[i + 1].x);
        }
    }
    // Flat segments stay flat and straight lines keep their slope.
    assert_eq!(controls[0].map(|c| c.y), [px(10.), px(10.)]);
    let line = monotone_controls(&[at(0., 0.), at(30., 60.)]);
    assert_eq!(line, [[at(10., 20.), at(20., 40.)]]);
    assert!(monotone_controls(&points[..1]).is_empty());
    // Coincident points must not divide by zero.
    let stacked = monotone_controls(&[at(5., 0.), at(5., 8.), at(9., 8.)]);
    assert!(stacked.iter().flatten().all(|c| f32::from(c.y).is_finite()));
}

#[test]
fn pie_layout_shares_one_turn_and_skips_values_that_take_no_room() {
    let turns = |values: &[f64]| pie_layout(values).map(|slice| slice.turns).collect::<Vec<_>>();
    assert_eq!(turns(&[1., 1., 2.]), [(0., 0.25), (0.25, 0.5), (0.5, 1.)]);
    assert_eq!(
        turns(&[3., -1., f64::NAN, 1.]),
        [(0., 0.75), (0.75, 0.75), (0.75, 0.75), (0.75, 1.)]
    );
    assert_eq!(turns(&[0., -2.]), [(0., 0.), (0., 0.)]);
    assert!(turns(&[]).is_empty());
}

#[test]
fn turns_run_clockwise_from_twelve_and_round_trip_through_points() {
    let center = point(px(50.), px(40.));
    for (turn, expected) in [
        (0., (50., 30.)),
        (0.25, (60., 40.)),
        (0.5, (50., 50.)),
        (0.75, (40., 40.)),
    ] {
        let at = on_circle(center, px(10.), turn);
        assert!((f32::from(at.x) - expected.0).abs() < 1e-3 && (f32::from(at.y) - expected.1).abs() < 1e-3);
        let (back, distance) = from_circle(center, at);
        assert!(
            (back - turn).abs() < 1e-3 && (f32::from(distance) - 10.).abs() < 1e-3,
            "turn {turn}"
        );
    }
    assert_eq!(from_circle(center, center), (0., px(0.)));
}

#[test]
fn sankey_places_nodes_by_depth_and_sizes_them_by_flow() {
    // A splits into B and C, which both feed D. E hangs off B alone.
    let links = [(0, 1, 6.), (0, 2, 4.), (1, 3, 4.), (2, 3, 4.), (1, 4, 2.)];
    let layout = SankeyGraph::new(5, &links).layout(200., 10.);
    assert_eq!(layout.columns, 3);
    // D and E have nothing leaving them, so both sit in the last column.
    assert_eq!(
        layout.nodes.iter().map(|node| node.column).collect::<Vec<_>>(),
        [0, 1, 1, 2, 2]
    );
    assert_eq!(
        layout.nodes.iter().map(|node| node.value).collect::<Vec<_>>(),
        [10., 6., 4., 8., 2.]
    );
    // The busiest column fills the height: ten units and one gap in 200 px.
    let unit = 19.;
    for (node, value) in layout.nodes.iter().zip([10., 6., 4., 8., 2.]) {
        assert!((node.height - value * unit).abs() < 1e-3);
        assert!(node.top >= -1e-3 && node.top + node.height <= 200. + 1e-3);
    }
    // Nodes of a column keep their gap, and each band is as thick as its share of the node.
    for (first, second) in [(1, 2), (3, 4)] {
        let (first, second) = (layout.nodes[first], layout.nodes[second]);
        let (above, below) = if first.top < second.top {
            (first, second)
        } else {
            (second, first)
        };
        assert!(below.top - (above.top + above.height) >= 10. - 1e-3);
    }
    for link in &layout.links {
        assert!((link.width - link.value as f32 * unit).abs() < 1e-3);
        let (source, target) = (layout.nodes[link.source], layout.nodes[link.target]);
        assert!(link.source_y - link.width / 2. >= source.top - 1e-3);
        assert!(link.source_y + link.width / 2. <= source.top + source.height + 1e-3);
        assert!(link.target_y - link.width / 2. >= target.top - 1e-3);
        assert!(link.target_y + link.width / 2. <= target.top + target.height + 1e-3);
    }
    // Bands leave A in the order of their targets, so they do not cross beside it.
    let b_above_c = layout.nodes[1].top < layout.nodes[2].top;
    assert_eq!(layout.links[0].source_y < layout.links[1].source_y, b_above_c);
}

#[test]
fn sankey_skips_links_it_cannot_draw() {
    let links = [
        (0, 1, 5.),
        (1, 2, 5.),
        (2, 0, 5.),
        (1, 1, 3.),
        (0, 9, 1.),
        (0, 2, f64::NAN),
        (2, 1, -4.),
    ];
    let graph = SankeyGraph::new(3, &links);
    assert_eq!(graph.outgoing(0).collect::<Vec<_>>(), [(1, 5.)]);
    assert_eq!(graph.incoming(2).collect::<Vec<_>>(), [(1, 5.)]);
    let layout = graph.layout(100., 8.);
    // The link back to the first node would close a cycle.
    assert_eq!(layout.links.iter().map(|link| link.index).collect::<Vec<_>>(), [0, 1]);
    assert_eq!(
        layout.nodes.iter().map(|node| node.column).collect::<Vec<_>>(),
        [0, 1, 2]
    );
    assert!(layout.nodes.iter().all(|node| node.height == 100. && node.top == 0.));

    let empty = SankeyGraph::new(2, &[]).layout(100., 8.);
    assert_eq!((empty.columns, empty.links.len()), (1, 0));
    assert!(empty.nodes.iter().all(|node| node.height == 0.));
    assert_eq!(SankeyGraph::new(0, &[(0, 1, 1.)]).layout(100., 8.), Default::default());
    // More nodes than the gap allows still fit inside the height.
    let crowded: Vec<_> = (1..40).map(|target| (0, target, 1.)).collect();
    let layout = SankeyGraph::new(40, &crowded).layout(100., 8.);
    assert!(
        layout
            .nodes
            .iter()
            .all(|node| node.top >= -1e-3 && node.top + node.height <= 100. + 1e-3)
    );
}

#[test]
fn labels_are_thinned_until_the_widest_fits_between_its_neighbors() {
    // Twelve bands on 240 px are 20 px apart.
    let bands = CategoryAxis { len: 12, banded: true };
    assert_eq!(
        [10., 20., 20.5, 41., 300.].map(|room| bands.label_stride(room, 240.)),
        [1, 1, 2, 3, 15]
    );
    // Five points on 240 px are 60 px apart, edge to edge.
    let points = CategoryAxis { len: 5, banded: false };
    assert_eq!([59., 61., 120.].map(|room| points.label_stride(room, 240.)), [1, 2, 2]);
    // Nothing to measure against: show every label instead of dividing by zero.
    assert_eq!(bands.label_stride(30., 0.), 1);
    assert_eq!(bands.label_stride(f32::NAN, 240.), 1);
    assert_eq!(CategoryAxis { len: 0, banded: true }.label_stride(30., 240.), 1);
}

#[test]
fn pie_and_flow_scale_large_and_small_weights_without_losing_the_amounts() {
    for amount in [1e308, f64::MAX, f64::from_bits(1)] {
        let values = [amount, f64::NAN, amount];
        assert_eq!(
            pie_layout(&values).map(|s| (s.turns, s.share)).collect::<Vec<_>>(),
            [((0., 0.5), 0.5), ((0.5, 0.5), 0.), ((0.5, 1.), 0.5)]
        );
        let layout = SankeyGraph::new(3, &[(0, 1, amount), (0, 2, amount)]).layout(110., 10.);
        assert_eq!(layout.nodes[0].value, (amount + amount).min(f64::MAX));
        assert_eq!(layout.nodes[0].height, 100.);
        for link in &layout.links {
            assert_eq!(link.value, amount);
            assert_eq!(link.width, 50.);
            assert!(link.source_y.is_finite() && link.target_y.is_finite());
        }
    }
}

#[test]
fn sankey_keeps_the_input_order_for_parallel_links_and_skips_only_cycle_closers() {
    let links = [
        (2, 0, 1.),
        (0, 1, 2.),
        (1, 2, 3.),
        (0, 1, 4.),
        (1, 3, 5.),
        (3, 0, 6.),
        (2, 3, 7.),
    ];
    let graph = SankeyGraph::new(4, &links);
    assert_eq!(graph.incoming(1).collect::<Vec<_>>(), [(0, 2.), (0, 4.)]);
    assert_eq!(graph.outgoing(2).collect::<Vec<_>>(), [(0, 1.), (3, 7.)]);
    assert_eq!(graph.outgoing(1).collect::<Vec<_>>(), [(3, 5.)]);
    for height in [100., 300.] {
        let layout = graph.layout(height, 5.);
        assert_eq!(
            layout.links.iter().map(|link| link.index).collect::<Vec<_>>(),
            [0, 1, 3, 4, 6]
        );
        assert_eq!(
            layout.nodes.iter().map(|node| node.column).collect::<Vec<_>>(),
            [1, 2, 0, 3]
        );
    }
}

#[test]
fn sankey_bands_stay_inside_their_nodes_for_varied_acyclic_graphs() {
    for count in 2..=40 {
        // Supply the edges in reverse depth order to exercise the topological sort.
        let mut links = Vec::new();
        for source in (0..count).rev() {
            for target in source + 1..count {
                let seed = source * 17 + target * 31 + count;
                if seed % 5 == 0 || target == count - 1 {
                    links.push((source, target, (seed % 13 + 1) as f64));
                }
            }
        }
        let layout = SankeyGraph::new(count, &links).layout(240., 6.);
        assert_eq!(layout.links.len(), links.len());
        for (i, node) in layout.nodes.iter().enumerate() {
            assert!(node.top >= -1e-3 && node.top + node.height <= 240. + 1e-3);
            for other in &layout.nodes[..i] {
                if other.column == node.column {
                    assert!(node.top + node.height <= other.top + 1e-3 || other.top + other.height <= node.top + 1e-3);
                }
            }
        }
        for band in layout.links {
            assert!(layout.nodes[band.source].column < layout.nodes[band.target].column);
            for (index, y) in [(band.source, band.source_y), (band.target, band.target_y)] {
                let node = layout.nodes[index];
                assert!(y - band.width / 2. >= node.top - 1e-3);
                assert!(y + band.width / 2. <= node.top + node.height + 1e-3);
            }
        }
    }
}

#[test]
fn viewport_clamps_pan_preserves_zoom_anchor_and_tracks_the_live_edge() {
    use super::ChartViewport;
    let app = gpui::TestAppContext::single();
    app.update(|cx| {
        let v = ChartViewport::new(0., 100., cx);
        v.zoom(2., 0.25, cx);
        assert_eq!(v.range(cx), (12.5, 62.5));
        v.pan(-100., cx);
        assert_eq!(v.range(cx), (0., 50.));
        v.set_selection(Some((-5., 18.)), cx);
        v.set_domain(10., 110., cx);
        assert_eq!(v.selection(cx), Some((10., 18.)));
        assert_eq!(v.range(cx), (10., 60.));
        v.pan(200., cx);
        v.set_domain(20., 120., cx);
        assert_eq!(v.range(cx), (70., 120.));
        assert_eq!(v.selection(cx), None);
        v.zoom(0., 0.5, cx);
        v.set_range(50., f64::NAN, cx);
        assert_eq!(v.range(cx), (70., 120.));
        v.reset(cx);
        assert_eq!(v.range(cx), v.domain(cx));
    });
}

#[test]
fn sankey_alignment_and_sqrt_widths_keep_raw_amounts_and_valid_edges() {
    use super::{SankeyAlign, SankeyOptions, SankeyValueScale};
    let edges = [(0, 1, 100.), (0, 2, 1.), (1, 3, 100.), (3, 4, 100.), (5, 4, 3.)];
    for (align, sink, source) in [
        (SankeyAlign::Left, 1, 0),
        (SankeyAlign::Right, 3, 2),
        (SankeyAlign::Justify, 3, 0),
        (SankeyAlign::Center, 2, 1),
    ] {
        let graph = SankeyGraph::with_options(
            6,
            &edges,
            SankeyOptions {
                align,
                scale: SankeyValueScale::Sqrt,
                iterations: 0,
            },
        );
        let layout = graph.layout(200., 4.);
        assert_eq!(layout.nodes[2].column, sink);
        assert_eq!(layout.nodes[5].column, source);
        for link in &layout.links {
            assert!(layout.nodes[link.source].column < layout.nodes[link.target].column);
            assert_eq!(link.value, edges[link.index].2);
        }
        assert!((layout.links[0].width / layout.links[1].width - 10.).abs() < 1e-5);
        assert_eq!(layout.nodes[0].value, 101.);
        assert_eq!(graph.incoming(2).collect::<Vec<_>>(), vec![(0, 1.)]);
    }
}

#[test]
fn chart_commands_deserialize_for_native_keymaps() {
    use super::ChartAction;
    use gpui::Action;
    for (name, expected) in [
        ("NextPoint", ChartAction::NextPoint),
        ("ZoomValuesOut", ChartAction::ZoomValuesOut),
    ] {
        let action = ChartAction::build(serde_json::json!(name)).unwrap();
        assert_eq!(action.as_any().downcast_ref::<ChartAction>(), Some(&expected));
    }
}
