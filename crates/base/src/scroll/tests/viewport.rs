use gpui::{Modifiers, ScrollDelta, ScrollEvent, point};

use super::*;

#[test]
fn measured_rows_keep_the_scroll_extent_through_resize_and_shrink() {
    let mut app = TestAppContext::single();
    let (rows, cx) = Rows {
        heights: vec![40.],
        ..Rows::new(VirtualList::measured(px(50.)), 100_001)
    }
    .mount(&mut app);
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
        let (_, cx) = Rows::new(list.clone(), 10).mount(&mut app);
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
    let (_, cx) = Rows {
        heights: vec![35., 65.],
        ..Rows::new(list, 10)
    }
    .mount(&mut app);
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
fn measured_rows_update_the_thumb_when_content_changes_height() {
    let mut app = TestAppContext::single();
    let (rows, cx) = Rows {
        heights: vec![20., 70., 35., 55.],
        ..Rows::new(VirtualList::measured(px(50.)), 10)
    }
    .mount(&mut app);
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
fn an_unmounted_render_cannot_consume_the_estimates_for_appended_rows() {
    let mut app = TestAppContext::single();
    let list = VirtualList::measured(px(50.));
    let (rows, cx) = Rows::new(list.clone(), 10).mount(&mut app);
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        // A parent can replace a prepared element before GPUI lays it out.
        drop(list.render("discarded", 20, |_, _, _| gpui::div()));
        rows.update(cx, |s, cx| {
            s.count = 20;
            cx.notify();
        });
        w.draw(cx).clear(cx);
        assert_eq!(list.scroll().max_offset().y, px(860.));
    });
}

#[test]
fn following_new_rows_keeps_measured_heights_and_estimates_only_unseen_rows() {
    let mut app = TestAppContext::single();
    let list = VirtualList::measured(px(50.));
    let (rows, cx) = Rows::new(list.clone(), 10).mount(&mut app);
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        let scroll = list.scroll();
        for (count, last_height, total) in [(11, 90., 590.), (12, 30., 620.), (100, 80., 5050.)] {
            rows.update(cx, |s, cx| {
                s.heights.resize(count, 50.);
                s.heights[count - 1] = last_height;
                s.count = count;
                s.list.scroll_to_bottom();
                cx.notify();
            });
            w.draw(cx).clear(cx);
            assert_eq!(scroll.max_offset().y, px(total - 140.));
            assert_eq!(scroll.offset().y, -scroll.max_offset().y);
            assert_eq!(rows.read(cx).placed.last(), Some(&(count - 1, px(140. - last_height))));
        }
    });
}

#[test]
fn appending_rows_keeps_offscreen_measurements_and_the_reading_position() {
    let mut app = TestAppContext::single();
    let list = VirtualList::measured(px(50.));
    let (rows, cx) = Rows {
        heights: vec![110.],
        ..Rows::new(list.clone(), 10)
    }
    .mount(&mut app);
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
