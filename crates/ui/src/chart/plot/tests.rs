use super::{Labels, Shaper};
use crate::chart::parts::LabelWidths;
use crate::tests::themed_app;
use gpui::{
    Context, Empty, InteractiveElement, IntoElement, ParentElement, Pixels, Render, SharedString, Styled,
    VisualTestContext, Window, canvas, div, px,
};
use std::{cell::Cell, rc::Rc, sync::Arc};

struct Axis {
    labels: Vec<SharedString>,
    size: Pixels,
    width: Rc<Cell<LabelWidths>>,
}

impl Render for Axis {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let labels = Labels::shared(self.labels.clone(), cx);
        let width = self.width.clone();
        div().id("axis").text_size(self.size).child(canvas(
            move |_, window, cx| {
                let shaper = Shaper::new(window);
                width.set(labels.widths(window.viewport_size().width, &shaper, window, cx));
            },
            |_, _, _, _| {},
        ))
    }
}

#[test]
fn category_width_tracks_text_and_type_size_across_redraws() {
    let mut app = themed_app();
    let width = Rc::new(Cell::new(LabelWidths::default()));
    let (axis, cx) = app.add_window_view(|_, _| Axis {
        labels: vec!["A".into(); 48],
        size: px(10.),
        width: width.clone(),
    });
    let draw = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        width.get().widest
    };
    let unit = draw(cx);
    assert!(unit > px(0.));
    assert_eq!(draw(cx), unit);
    // Changing a label between displayed ticks still changes the spacing.
    axis.update(cx, |axis, _| axis.labels[17] = "B\r\nB".into());
    assert_eq!(draw(cx), unit * 3.);
    axis.update(cx, |axis, _| axis.size = px(20.));
    assert_eq!(draw(cx), unit * 6.);
    axis.update(cx, |axis, _| axis.labels[0] = "AAAA".into());
    assert_eq!(draw(cx), unit * 8.);
    axis.update(cx, |axis, _| axis.labels.clear());
    assert_eq!(draw(cx), px(0.));
}

#[test]
fn cached_margins_follow_both_endpoints_even_outside_the_sample() {
    let mut app = themed_app();
    let width = Rc::new(Cell::new(LabelWidths::default()));
    // At 512 rows the stride of the length scan is two, so index 511 is skipped.
    let mut labels = vec![SharedString::from("A"); 512];
    labels[100] = "Longest category".into();
    labels[511] = "最后一项".into();
    let (axis, cx) = app.add_window_view(|_, _| Axis {
        labels,
        size: px(12.),
        width: width.clone(),
    });
    let draw = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        width.get()
    };
    let a = draw(cx);
    assert!(a.widest > a.last && a.last > a.first);
    axis.update(cx, |axis, _| axis.labels.swap(0, 511));
    let b = draw(cx);
    assert_eq!((b.first, b.last, b.widest), (a.last, a.first, a.widest));
}

#[test]
fn shared_labels_use_the_text_style_of_each_window() {
    let mut app = themed_app();
    let mut labels = vec![SharedString::from("A"); 48];
    labels[17] = "Longest".into();
    let shared = app.update(|cx| Labels::shared(labels.clone(), cx));
    let widths = [10., 20., 10.].map(|size| {
        let width = Rc::new(Cell::new(LabelWidths::default()));
        let (_, cx) = app.add_window_view(|_, cx| {
            assert!(Rc::ptr_eq(&shared, &Labels::shared(labels.clone(), cx)));
            Axis {
                labels: labels.clone(),
                size: px(size),
                width: width.clone(),
            }
        });
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        width.get().widest
    });
    assert!(widths[0] > px(0.));
    assert_eq!(widths[1], widths[0] * 2.);
    assert_eq!(widths[2], widths[0]);
}

#[test]
fn loading_fonts_invalidates_the_layout_used_to_recognize_cached_widths() {
    let mut app = themed_app();
    let (_, cx) = app.add_window_view(|_, _| Empty);
    cx.update(|window, _| {
        let shaper = Shaper::new(window);
        let label = SharedString::from("A");
        let first = shaper.measure(&label, window.text_system());
        assert!(Arc::ptr_eq(&first, &shaper.measure(&label, window.text_system())));
        window.text_system().add_fonts(Vec::new()).unwrap();
        assert!(!Arc::ptr_eq(&first, &shaper.measure(&label, window.text_system())));
    });
}

#[test]
fn remounts_reuse_the_first_tick_unless_it_is_wider_than_the_chart() {
    for (label, retained) in [(SharedString::from("January"), true), ("W".repeat(1024).into(), false)] {
        let mut app = themed_app();
        let (axis, cx) = app.add_window_view(|_, _| Axis {
            labels: vec![label.clone(); 48],
            size: px(12.),
            width: Rc::default(),
        });
        let draw = |window: &mut Window, cx: &mut gpui::App| {
            window.refresh();
            window.draw(cx).clear(cx);
        };
        let layout = cx.update(|window, cx| {
            draw(window, cx);
            let run = window.text_style().to_run(label.len());
            let first = window.text_system().layout_line(label.clone(), px(12.), &[run], None);
            Arc::downgrade(&first)
        });
        axis.update(cx, |axis, _| axis.labels.clear());
        for _ in 0..3 {
            cx.update(draw);
        }
        assert_eq!(layout.upgrade().is_some(), retained);
    }
}

#[test]
fn requested_categories_are_distinct_and_preserve_the_last_row() {
    use super::category_ticks;
    assert_eq!(category_ticks(0, 2), Vec::<usize>::new());
    assert_eq!(category_ticks(6, 1), [5]);
    assert_eq!(category_ticks(31, 2), [0, 30]);
    assert_eq!(category_ticks(10, 3), [0, 5, 9]);
    assert_eq!(category_ticks(3, usize::MAX), [0, 1, 2]);
}

#[test]
fn exact_steps_respect_fixed_limits_and_bound_excessive_tick_requests() {
    let mut options = super::AxisOptions::new(Some("days".into()), 2);
    options.tick_step = Some(1200.);
    let axis = options.axis(Some((0., 2159.)));
    assert_eq!(axis.ticks().collect::<Vec<_>>(), [0., 1200., 2400.]);
    options.domain = Some((100., 2700.));
    let axis = options.axis(None);
    assert_eq!((axis.min, axis.max), (100., 2700.));
    assert_eq!(options.tick_values.as_deref(), Some([100., 1300., 2500.].as_slice()));
    options.tick_values = None;
    options.tick_step = Some(1e-9);
    assert!(options.axis(None).ticks().count() <= 1001);
    assert!(options.tick_values.is_none());
}

#[test]
fn exact_projection_handles_a_float_boundary_outliers_and_replaced_columns() {
    use super::{AxisOptions, Input, Kind, SeriesSet};
    let mut plot = AxisOptions::new(None, 4);
    let mut marks = SeriesSet::new(Kind::Bar);
    let a = (1u64 << 53) - 1;
    let values = plot.column(marks.next_series(), [a, a + 1, a + 2, a + 3].into_iter());
    marks.push("boundary".into(), None, values);
    // A distant final point requires falling back from compact integer displacements.
    let values = plot.column(marks.next_series(), [a + 3, a + 1, a + 2, u64::MAX].into_iter());
    marks.push("outlier".into(), None, values);
    plot.set_domain(Input::YDomain, a, a + 3);
    plot.extra().x = Some(plot.column(Input::X, [u128::MAX, u128::MAX - 1].into_iter()));
    plot.extra().x = Some(plot.column(Input::X, [2., 1., 3., 0.].into_iter()));
    plot.precision.take().unwrap().prepare_series(&mut plot, &mut marks);
    assert_eq!(marks.series[0].values, [0., 1., 2., 3.]);
    assert_eq!(marks.series[1].values[..3], [3., 1., 2.]);
    assert_eq!(plot.extra().x.as_deref(), Some(&[2., 1., 3., 0.][..]));
    let axis = plot.axis(None);
    let labels: Vec<_> = axis.ticks().map(|v| plot.format(v).to_string()).collect();
    assert_eq!(labels, (a..=a + 3).map(|v| v.to_string()).collect::<Vec<_>>());
}

#[test]
fn negative_domains_use_the_upper_endpoint_and_do_not_translate_stacks_or_logarithms() {
    use super::{AxisOptions, Input, Kind, SeriesSet};
    let lo = i128::MIN;
    let mut plot = AxisOptions::new(None, 2);
    let mut marks = SeriesSet::new(Kind::Bar);
    let values = plot.column(marks.next_series(), [lo, lo + 1].into_iter());
    marks.push("negative".into(), None, values);
    plot.set_domain(Input::YDomain, lo, lo + 2);
    plot.precision.take().unwrap().prepare_series(&mut plot, &mut marks);
    assert_eq!(marks.series[0].values, [-2., -1.]);
    assert_eq!(plot.domain, Some((-2., 0.)));
    assert_eq!(plot.format(-1.).as_ref(), (lo + 1).to_string());
    for stack in [true, false] {
        let mut plot = AxisOptions::new(None, 2);
        let mut marks = SeriesSet::new(Kind::Bar);
        marks.stacked = stack;
        plot.extra().log = !stack;
        let a = 1u128 << 70;
        let values = plot.column(marks.next_series(), [a, a + 1].into_iter());
        marks.push("absolute".into(), None, values);
        plot.set_domain(Input::YDomain, a, a * 2);
        plot.precision.take().unwrap().prepare_series(&mut plot, &mut marks);
        assert_eq!(marks.series[0].values[0], a as f64);
        assert!(plot.source().is_none());
    }
}

#[cfg(feature = "decimal")]
#[test]
fn fixed_point_columns_rebase_with_mixed_scales_gaps_or_no_explicit_domain() {
    use super::{AxisOptions, Input, Kind, SeriesSet};
    use crate::{ChartValue, Decimal};
    let min: Decimal = "9007199254740992.00".parse().unwrap();
    let one: Decimal = "9007199254740992.01".parse().unwrap();
    let two: Decimal = "9007199254740992.02".parse().unwrap();
    let mixed: Decimal = "9007199254740992.005".parse().unwrap();
    for explicit in [true, false] {
        let mut plot = AxisOptions::new(None, 4);
        let mut marks = SeriesSet::new(Kind::Bar);
        for r in [
            [Some(two), None, Some(one), Some(min)],
            [Some(two), None, Some(one), Some(mixed)],
        ] {
            let col = plot.column(marks.next_series(), r.into_iter());
            marks.push("Price".into(), None, col);
        }
        if explicit {
            plot.set_domain(Input::YDomain, min, two);
        }
        plot.precision.take().unwrap().prepare_series(&mut plot, &mut marks);
        for series in &marks.series {
            assert!(series.values[1].is_nan());
            if explicit {
                assert_eq!(series.values[0], 0.02);
                assert_eq!(series.values[2], 0.01);
            } else {
                assert_eq!(series.values[0], two.into_chart_value());
                assert_eq!(series.values[2], one.into_chart_value());
            }
        }
        if explicit {
            assert_eq!(marks.series[0].values[3], 0.);
            assert_eq!(marks.series[1].values[3], 0.005);
        }
    }
}
