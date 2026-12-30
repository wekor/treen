use gpui::{Modifiers, ScrollStrategy, point};

use super::*;

#[test]
fn both_layouts_reveal_the_last_row_and_return_to_the_first() {
    for list in [VirtualList::uniform(), VirtualList::measured(px(50.))] {
        let mut app = TestAppContext::single();
        let (rows, cx) = Rows::new(list.clone(), 100_000).mount(&mut app);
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
        let (rows, cx) = Rows::new(list.clone(), 100).mount(&mut app);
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
fn revealing_an_unseen_row_recovers_from_a_short_estimate() {
    let mut app = TestAppContext::single();
    let mut rows = Rows::new(VirtualList::measured(px(50.)), 100);
    rows.heights = vec![50.; rows.count];
    rows.heights[74] = 125.;
    let (rows, cx) = rows.mount(&mut app);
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
        let (rows, cx) = Rows::new(list.clone(), 100_000).mount(&mut app);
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
    let (rows, cx) = Rows {
        width: 230.,
        heights: vec![50.; 100],
        ..Rows::new(list.clone(), 100)
    }
    .mount(&mut app);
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
fn discarded_lists_cannot_consume_a_jump_or_change_the_visible_rows() {
    use ScrollStrategy::*;
    for list in [VirtualList::uniform(), VirtualList::measured(px(50.))] {
        let mut app = TestAppContext::single();
        let (rows, cx) = Rows::new(list.clone(), 100).mount(&mut app);
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            for (strategy, y) in [(Center, 45.), (Bottom, 90.), (Nearest, 90.), (Top, 0.)] {
                list.scroll_to_top();
                w.refresh();
                w.draw(cx).clear(cx);
                list.scroll_to_item(80, strategy);
                drop(list.render("discarded", 100, |_, _, _| div()));
                w.refresh();
                w.draw(cx).clear(cx);
                assert!(rows.read(cx).placed.contains(&(80, px(y))), "{strategy:?}");

                let before = rows.read(cx).placed.clone();
                drop(list.render("empty", 0, |_, _, _| div()));
                w.refresh();
                w.draw(cx).clear(cx);
                assert_eq!(rows.read(cx).placed, before);
            }
        });
    }
}

#[test]
fn measuring_an_unused_list_cannot_consume_a_pending_jump() {
    struct Sample(VirtualList);
    impl Render for Sample {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let list = self.0.clone();
            canvas(
                move |bounds, w, cx| {
                    let mut sample = list.render("measure", 0, |_, _, _| div()).into_any_element();
                    sample.layout_as_root(bounds.size.into(), w, cx);
                },
                |_, _, _, _| {},
            )
            .size_full()
        }
    }
    for list in [VirtualList::uniform(), VirtualList::measured(px(50.))] {
        let mut app = TestAppContext::single();
        let (_, cx) = app.add_window_view(|_, _| Sample(list.clone()));
        cx.update(|w, cx| {
            list.scroll_to_item(80, ScrollStrategy::Center);
            w.refresh();
            w.draw(cx).clear(cx);
            let rows = w.replace_root(cx, |_, _| Rows::new(list, 100));
            w.draw(cx).clear(cx);
            assert!(rows.read(cx).placed.contains(&(80, px(45.))));
        });
    }
}

#[test]
fn scroll_requests_resolve_against_the_next_count_only_once() {
    for list in [VirtualList::uniform(), VirtualList::measured(px(50.))] {
        let mut app = TestAppContext::single();
        let (rows, cx) = Rows::new(list.clone(), 10).mount(&mut app);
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
        let (rows, cx) = Rows {
            heights: vec![260.; 10],
            ..Rows::new(list.clone(), 10)
        }
        .mount(&mut app);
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
