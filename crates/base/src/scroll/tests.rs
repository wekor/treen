use crate::VirtualList;
use gpui::{Bounds, Pixels, ScrollDelta, ScrollEvent, ScrollStrategy, canvas};
use gpui::{
    Context, InteractiveElement, IntoElement, Modifiers, ParentElement, Render, StatefulInteractiveElement, Styled,
    TestAppContext, Window, div, point, px,
};

#[derive(Default)]
struct Rows {
    list: VirtualList,
    count: usize,
    width: f32,
    rendered: Vec<usize>,
    placed: Vec<(usize, Pixels)>,
    clicked: Option<usize>,
    heights: Vec<f32>,
}

impl Render for Rows {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.rendered.clear();
        self.placed.clear();
        self.list
            .render(
                "rows",
                self.count,
                cx.processor(|this, ix, _, cx| {
                    this.rendered.push(ix);
                    let height = this.heights.get(ix).copied().unwrap_or(50.);
                    div()
                        .id(("row", ix))
                        .w_full()
                        .h(px(height))
                        .child(
                            canvas(
                                cx.processor(move |s, bounds: Bounds<Pixels>, _, _| s.placed.push((ix, bounds.top()))),
                                |_, _, _, _| {},
                            )
                            .size_full(),
                        )
                        .on_click(cx.listener(move |s, _, _, _| s.clicked = Some(ix)))
                }),
            )
            .w(px(self.width))
            .h(px(140.))
    }
}

#[test]
fn measured_rows_keep_the_scroll_extent_through_resize_and_shrink() {
    let mut app = TestAppContext::single();
    let (rows, cx) = app.add_window_view(|_, _| Rows {
        list: VirtualList::measured(px(50.)),
        count: 100_001,
        width: 200.,
        heights: vec![40.],
        ..Default::default()
    });
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        assert_eq!(rows.read(cx).rendered, [0, 1, 2]);
        let scroll = rows.read(cx).list.scroll();
        assert_eq!(scroll.max_offset().y, px(4_999_900.));
        rows.update(cx, |s, cx| {
            s.width = 150.;
            cx.notify();
        });
        w.draw(cx).clear(cx);
        assert_eq!(scroll.max_offset().y, px(4_999_900.));
        scroll.set_offset(point(Pixels::ZERO, px(-4_999_900.)));
        w.refresh();
        w.draw(cx).clear(cx);
        assert_eq!(rows.read(cx).rendered, [99_998, 99_999, 100_000]);
    });
    cx.simulate_click(point(px(10.), px(120.)), Modifiers::default());
    cx.update(|w, cx| {
        assert_eq!(rows.read(cx).clicked, Some(100_000));
        rows.update(cx, |s, cx| {
            s.count = 2;
            cx.notify();
        });
        w.draw(cx).clear(cx);
        assert_eq!(rows.read(cx).list.scroll().offset().y, px(0.));
        assert_eq!(rows.read(cx).list.scroll().max_offset().y, px(0.));
        assert_eq!(rows.read(cx).rendered.len(), 2);
    });
}

#[test]
fn wheel_input_moves_both_layouts_by_the_requested_pixels() {
    for list in [VirtualList::uniform(), VirtualList::measured(px(50.))] {
        let mut app = TestAppContext::single();
        let (_, cx) = app.add_window_view(|_, _| Rows {
            list: list.clone(),
            count: 10,
            width: 200.,
            ..Default::default()
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let scroll = list.scroll();
        for (dx, dy, expected) in [
            (-48., 0., 0.),
            (-48., -2., 0.),
            (0., -65., -65.),
            (48., 2., -65.),
            (0., 25., -40.),
            (0., 60., 0.),
        ] {
            cx.simulate_event(ScrollEvent {
                position: scroll.bounds().center(),
                delta: ScrollDelta::Pixels(point(px(dx), px(dy))),
                touch_phase: gpui::TouchPhase::Started,
                ..Default::default()
            });
            cx.update(|w, cx| w.draw(cx).clear(cx));
            assert_eq!(scroll.offset().y, px(expected));
            assert_eq!(scroll.max_offset().y, px(360.));
        }
    }
}

#[test]
fn measured_rows_discard_horizontal_drift_even_with_multiple_events_before_paint() {
    use gpui::InputEvent as _;

    let mut app = TestAppContext::single();
    let list = VirtualList::measured(px(50.));
    let scroll = list.scroll();
    let (_, cx) = app.add_window_view(|_, _| Rows {
        list,
        count: 10,
        width: 200.,
        heights: vec![35., 65.],
        ..Default::default()
    });
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        for (dx, dy) in [(0., -60.), (-32., -2.), (0., -20.)] {
            w.dispatch_event(
                ScrollEvent {
                    position: scroll.bounds().center(),
                    delta: ScrollDelta::Pixels(point(px(dx), px(dy))),
                    touch_phase: gpui::TouchPhase::Started,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
        }
        w.draw(cx).clear(cx);
        assert_eq!(scroll.offset().y, px(-80.));
    });
}

#[test]
fn both_layouts_reveal_the_last_row_and_return_to_the_first() {
    for list in [VirtualList::uniform(), VirtualList::measured(px(50.))] {
        let mut app = TestAppContext::single();
        let (rows, cx) = app.add_window_view(|_, _| Rows {
            list: list.clone(),
            count: 100_000,
            width: 200.,
            ..Default::default()
        });
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            let scroll = list.scroll();
            assert_eq!(scroll.max_offset().y, px(4_999_860.));
            list.reveal(99_999);
            w.refresh();
            w.draw(cx).clear(cx);
            assert_eq!(scroll.offset().y, -scroll.max_offset().y);
            assert_eq!(
                rows.read(cx).placed,
                [(99_997, px(-10.)), (99_998, px(40.)), (99_999, px(90.))]
            );
            // GPUI may also sample the first row to measure uniform lists.
            assert!(rows.read(cx).rendered.len() <= 5);
            list.reveal(99_998);
            w.refresh();
            w.draw(cx).clear(cx);
            assert_eq!(scroll.offset().y, -scroll.max_offset().y);
            list.scroll_to_top();
            w.refresh();
            w.draw(cx).clear(cx);
            assert_eq!(scroll.offset().y, px(0.));
            assert!(rows.read(cx).rendered.ends_with(&[0, 1, 2]));
        });
    }
}

#[test]
fn reveal_before_the_first_layout_uses_the_requested_row() {
    for list in [VirtualList::uniform(), VirtualList::measured(px(50.))] {
        let mut app = TestAppContext::single();
        list.reveal(76);
        let (rows, cx) = app.add_window_view(|_, _| Rows {
            list: list.clone(),
            count: 100,
            width: 200.,
            ..Default::default()
        });
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            assert!(rows.read(cx).rendered.contains(&76), "{:?}", rows.read(cx).rendered);
            rows.update(cx, |s, cx| {
                s.count = 0;
                cx.notify();
            });
            w.draw(cx).clear(cx);
            assert!(rows.read(cx).rendered.is_empty());
            assert_eq!(list.scroll().offset().y, Pixels::ZERO);
            assert_eq!(list.scroll().max_offset().y, Pixels::ZERO);
        });
    }
}

#[test]
fn measured_rows_update_the_thumb_when_content_changes_height() {
    let mut app = TestAppContext::single();
    let (rows, cx) = app.add_window_view(|_, _| Rows {
        list: VirtualList::measured(px(50.)),
        count: 10,
        width: 200.,
        heights: vec![20., 70., 35., 55.],
        ..Default::default()
    });
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let scroll = rows.read(cx).list.scroll();
        assert_eq!(rows.read(cx).rendered, [0, 1, 2, 3]);
        assert_eq!(scroll.max_offset().y, px(340.));
        rows.update(cx, |s, cx| {
            s.heights[1] = 100.;
            cx.notify();
        });
        w.draw(cx).clear(cx);
        assert_eq!(rows.read(cx).rendered, [0, 1, 2]);
        assert_eq!(scroll.max_offset().y, px(370.));
    });
}

#[test]
fn revealing_an_unseen_row_recovers_from_a_short_estimate() {
    let mut app = TestAppContext::single();
    let mut heights = vec![50.; 100];
    heights[74] = 125.;
    let (rows, cx) = app.add_window_view(|_, _| Rows {
        list: VirtualList::measured(px(50.)),
        count: heights.len(),
        width: 200.,
        heights,
        ..Default::default()
    });
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        rows.read(cx).list.reveal(76);
        w.refresh();
        w.draw(cx).clear(cx);
        assert_eq!(rows.read(cx).placed, [(74, px(-85.)), (75, px(40.)), (76, px(90.))]);
        assert_eq!(rows.read(cx).rendered.len(), 3);
        rows.read(cx).list.scroll_to_top();
        w.refresh();
        w.draw(cx).clear(cx);
        assert_eq!(rows.read(cx).list.scroll().offset().y, px(0.));
    });
}

#[test]
fn both_layouts_align_an_already_visible_row_and_clamp_at_either_edge() {
    use ScrollStrategy::*;
    for list in [VirtualList::uniform(), VirtualList::measured(px(30.))] {
        let mut app = TestAppContext::single();
        list.scroll_to_item(50_000, Center);
        let (rows, cx) = app.add_window_view(|_, _| Rows {
            list: list.clone(),
            count: 100_000,
            width: 200.,
            ..Default::default()
        });
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            assert!(rows.read(cx).placed.contains(&(50_000, px(45.))));
            for (index, strategy, y) in [
                (50_000, Top, 0.),
                (50_000, Nearest, 0.),
                (50_000, Bottom, 90.),
                (50_000, Nearest, 90.),
                (50_000, Center, 45.),
                (49_999, Nearest, 0.),
                (0, Center, 0.),
                (1, Bottom, 50.),
                (99_999, Top, 90.),
                (99_999, Center, 90.),
            ] {
                list.scroll_to_item(index, strategy);
                w.refresh();
                w.draw(cx).clear(cx);
                let frame = rows.read(cx);
                assert!(
                    frame.placed.contains(&(index, px(y))),
                    "{index} {strategy:?} {:?}",
                    frame.placed
                );
                assert!(frame.rendered.len() <= 6);
            }
        });
    }
}

#[test]
fn measured_alignment_uses_current_heights_after_resize_and_keeps_pointer_targets() {
    let mut app = TestAppContext::single();
    let list = VirtualList::measured(px(12.));
    let (rows, cx) = app.add_window_view(|_, _| Rows {
        list: list.clone(),
        count: 100,
        width: 230.,
        heights: vec![50.; 100],
        ..Default::default()
    });
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        rows.update(cx, |s, cx| {
            s.width = 125.;
            s.heights[72..=76].copy_from_slice(&[35., 32., 74., 16., 68.]);
            cx.notify();
        });
        list.scroll_to_item(76, ScrollStrategy::Center);
        w.draw(cx).clear(cx);
        let frame = rows.read(cx);
        assert_eq!(
            frame.placed,
            [(74, px(-54.)), (75, px(20.)), (76, px(36.)), (77, px(104.))]
        );
        assert_eq!(frame.rendered.len(), 4);
    });
    cx.simulate_click(point(px(60.), px(70.)), Modifiers::default());
    cx.update(|w, cx| {
        assert_eq!(rows.read(cx).clicked, Some(76));
        list.scroll_to_item(76, ScrollStrategy::Bottom);
        w.refresh();
        w.draw(cx).clear(cx);
        assert_eq!(rows.read(cx).placed, [(74, px(-18.)), (75, px(56.)), (76, px(72.))]);
        list.scroll().set_offset(point(px(0.), px(0.)));
        w.refresh();
        w.draw(cx).clear(cx);
        assert_eq!(rows.read(cx).placed[0], (0, px(0.)));
    });
}

#[test]
fn scroll_requests_resolve_against_the_next_count_only_once() {
    for list in [VirtualList::uniform(), VirtualList::measured(px(50.))] {
        let mut app = TestAppContext::single();
        let (rows, cx) = app.add_window_view(|_, _| Rows {
            list: list.clone(),
            count: 10,
            width: 200.,
            ..Default::default()
        });
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            list.scroll_to_item(4, ScrollStrategy::Center);
            list.scroll_to_bottom();
            rows.update(cx, |s, cx| {
                s.count = 12;
                cx.notify();
            });
            w.draw(cx).clear(cx);
            assert_eq!(rows.read(cx).placed.last(), Some(&(11, px(90.))));
            rows.update(cx, |s, cx| {
                s.count = 20;
                cx.notify();
            });
            w.draw(cx).clear(cx);
            assert_eq!(rows.read(cx).placed.last(), Some(&(11, px(90.))));
            list.scroll_to_top();
            list.reveal(3);
            w.refresh();
            w.draw(cx).clear(cx);
            assert_eq!(rows.read(cx).placed[0], (3, px(0.)));
            list.scroll_to_item(usize::MAX, ScrollStrategy::Center);
            w.refresh();
            w.draw(cx).clear(cx);
            assert_eq!(rows.read(cx).placed[0], (3, px(0.)));
            list.scroll_to_bottom();
            rows.update(cx, |s, cx| {
                s.count = 0;
                cx.notify();
            });
            w.draw(cx).clear(cx);
            assert!(rows.read(cx).placed.is_empty());
            rows.update(cx, |s, cx| {
                s.count = 12;
                cx.notify();
            });
            w.draw(cx).clear(cx);
            assert_eq!(rows.read(cx).placed[0], (0, px(0.)));
        });
    }
}

#[test]
fn a_row_taller_than_the_viewport_can_show_each_edge_or_its_center() {
    for list in [VirtualList::uniform(), VirtualList::measured(px(10.))] {
        let mut app = TestAppContext::single();
        let (rows, cx) = app.add_window_view(|_, _| Rows {
            list: list.clone(),
            count: 10,
            width: 200.,
            heights: vec![260.; 10],
            ..Default::default()
        });
        cx.update(|w, cx| {
            for (strategy, y) in [
                (ScrollStrategy::Center, -60.),
                (ScrollStrategy::Top, 0.),
                (ScrollStrategy::Bottom, -120.),
            ] {
                list.scroll_to_item(7, strategy);
                w.refresh();
                w.draw(cx).clear(cx);
                assert_eq!(rows.read(cx).placed, [(7, px(y))]);
            }
        });
    }
}

#[test]
fn appending_rows_keeps_offscreen_measurements_and_the_reading_position() {
    let mut app = TestAppContext::single();
    let list = VirtualList::measured(px(50.));
    let (rows, cx) = app.add_window_view(|_, _| Rows {
        list: list.clone(),
        count: 10,
        width: 200.,
        heights: vec![110.],
        ..Default::default()
    });
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        list.scroll_to_bottom();
        w.refresh();
        w.draw(cx).clear(cx);
        let scroll = list.scroll();
        assert_eq!(scroll.offset().y, px(-420.));
        rows.update(cx, |s, cx| {
            s.count += 1;
            cx.notify();
        });
        w.draw(cx).clear(cx);
        assert_eq!(scroll.offset().y, px(-420.));
        assert_eq!(scroll.max_offset().y, px(470.));
        assert_eq!(rows.read(cx).placed.last(), Some(&(9, px(90.))));
    });
}
