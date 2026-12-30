use super::*;

fn swipe(position: Point<Pixels>, dx: f32, dy: f32, w: &mut Window, cx: &mut App) {
    w.dispatch_event(
        gpui::ScrollEvent {
            position,
            delta: gpui::ScrollDelta::Pixels(point(px(dx), px(dy))),
            touch_phase: gpui::TouchPhase::Started,
            ..Default::default()
        }
        .to_platform_input(),
        cx,
    );
    redraw(w, cx);
}

#[test]
fn horizontal_swipes_never_advance_the_overview() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        let grid = view.read(cx).overview.clone();
        let position = grid.bounds().origin + point(px(8.), px(80.));
        swipe(position, -48., 0., w, cx);
        assert_eq!(grid.offset().y, px(0.));
        swipe(position, 0., -48., w, cx);
        assert_eq!(grid.offset().y, px(-48.));
    })
    .unwrap();
}

#[test]
fn horizontal_swipes_stay_in_the_preview_even_at_its_edge() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Scrollbar), w, cx));
        redraw(w, cx);
        preview(&view, 1, w, cx);
        let strip = view.read(cx).examples.scroll[1].clone();
        let page = view.read(cx).detail.clone();
        let start = page.offset();
        let position = strip.bounds().center();

        swipe(position, -48., 0., w, cx);
        assert_eq!(strip.offset().x, px(-48.));
        assert_eq!(page.offset(), start);
        swipe(position, -48., -2., w, cx);
        assert_eq!(strip.offset().x, px(-96.));
        assert_eq!(page.offset(), start);

        strip.set_offset(point(-strip.max_offset().x, px(0.)));
        redraw(w, cx);
        swipe(position, -48., -2., w, cx);
        assert_eq!(strip.offset().x, -strip.max_offset().x);
        assert_eq!(page.offset(), start);

        swipe(position, 0., -48., w, cx);
        assert_eq!(strip.offset().x, -strip.max_offset().x);
        assert_eq!(page.offset().y, start.y - px(48.));
    })
    .unwrap();
}

#[test]
fn a_vertical_preview_hands_the_next_swipe_to_the_page_at_the_edge() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Scrollbar), w, cx));
        redraw(w, cx);
        let list = view.read(cx).examples.scroll[0].clone();
        let page = view.read(cx).detail.clone();
        let position = list.bounds().center();
        swipe(position, 0., -1000., w, cx);
        assert_eq!(list.offset().y, -list.max_offset().y);
        assert_eq!(page.offset().y, px(0.));
        swipe(position, 0., -48., w, cx);
        assert_eq!(list.offset().y, -list.max_offset().y);
        assert_eq!(page.offset().y, px(-48.));
    })
    .unwrap();
}

#[test]
fn horizontal_swipes_do_not_move_text_in_a_wrapping_editor() {
    use treen::gpui::{Bounds, EntityInputHandler as _};

    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Textarea), w, cx));
        redraw(w, cx);
        let position = preview(&view, 0, w, cx);
        let input = view.read(cx).examples.areas[0].get().unwrap().clone();
        input.update(cx, |s, cx| {
            s.replace_all(&"line\n".repeat(12), w, cx);
            s.set_selected_text_range(0..0, w, cx);
        });
        redraw(w, cx);
        let top = |w: &mut Window, cx: &mut App| {
            input.update(cx, |s, cx| {
                s.bounds_for_range(0..0, Bounds::default(), w, cx).unwrap().top()
            })
        };
        let before = top(w, cx);
        let page = view.read(cx).detail.clone();
        let start = page.offset();
        swipe(position, -48., -2., w, cx);
        assert_eq!(top(w, cx), before);
        swipe(position, 0., -32., w, cx);
        assert_eq!(top(w, cx), before - px(32.));
        assert_eq!(page.offset(), start);
    })
    .unwrap();
}

#[test]
fn virtual_lists_scroll_and_pick_independently_at_the_last_record() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::VirtualList), w, cx));
        redraw(w, cx);
        let [tall, compact, measured] = view
            .read(cx)
            .examples
            .lists
            .devices
            .each_ref()
            .map(treen::VirtualList::scroll);
        // GPUI rounds the scroll extent, even for a fractional viewport.
        for (list, extent) in [(&tall, 4_400_000.), (&compact, 3_200_000.)] {
            assert!((list.max_offset().y + list.bounds().size.height - px(extent)).abs() <= px(0.5));
        }
        swipe(tall.bounds().center(), 0., -5_000_000., w, cx);
        assert_eq!(tall.offset().y, -tall.max_offset().y);
        assert_eq!(compact.offset().y, px(0.));
        assert_eq!(view.read(cx).detail.offset().y, px(0.));
        click(point(tall.bounds().center().x, tall.bounds().bottom() - px(20.)), w, cx);
        redraw(w, cx);
        assert_eq!(view.read(cx).examples.lists.selected, [Some(99_999), None, Some(0)]);

        // Another downward gesture at the boundary now belongs to the gallery.
        swipe(tall.bounds().center(), 0., -5_000_000., w, cx);
        let detail = &view.read(cx).detail;
        assert_eq!(detail.offset().y, -detail.max_offset().y);
        let first = measured.bounds().origin + point(px(40.), px(20.));
        let expanded = measured.max_offset().y;
        click(first, w, cx);
        redraw(w, cx);
        assert_eq!(view.read(cx).examples.lists.selected[2], None);
        assert!(measured.max_offset().y < expanded);
        click(first, w, cx);
        redraw(w, cx);
        assert_eq!(measured.max_offset().y, expanded);
        assert_eq!(tall.offset().y, -tall.max_offset().y);
    })
    .unwrap();
}

#[test]
fn centered_rows_receive_clicks_in_the_gallery_and_its_scrolled_detail() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::VirtualList), w, cx));
        redraw(w, cx);
        let [uniform, _, measured] = view.read(cx).examples.lists.devices.clone();
        uniform.scroll_to_item(50_000, gpui::ScrollStrategy::Center);
        redraw(w, cx);
        click(uniform.scroll().bounds().center(), w, cx);
        assert_eq!(view.read(cx).examples.lists.selected[0], Some(50_000));

        let detail = &view.read(cx).detail;
        detail.set_offset(point(px(0.), -detail.max_offset().y));
        measured.scroll_to_item(123, gpui::ScrollStrategy::Center);
        redraw(w, cx);
        click(measured.scroll().bounds().center(), w, cx);
        assert_eq!(view.read(cx).examples.lists.selected[2], Some(123));
        redraw(w, cx);
        measured.scroll_to_bottom();
        redraw(w, cx);
        let scroll = measured.scroll();
        assert_eq!(scroll.offset().y, -scroll.max_offset().y);
        click(
            point(scroll.bounds().center().x, scroll.bounds().bottom() - px(20.)),
            w,
            cx,
        );
        assert_eq!(view.read(cx).examples.lists.selected[2], Some(199));
    })
    .unwrap();
}

#[test]
fn scrollbar_previews_use_their_own_handles_and_only_move_the_requested_axis() {
    let (mut app, handle, view) = gallery(size(px(1140.), px(780.)));
    app.update_window(handle, |_, w, cx| {
        view.update(cx, |gallery, cx| gallery.open(Some(Component::Scrollbar), w, cx));
        redraw(w, cx);
        let [vertical, horizontal, both, auto] = view.read(cx).examples.scroll.clone();
        for (scroll, x, y) in [
            (&vertical, false, true),
            (&horizontal, true, false),
            (&both, true, true),
            (&auto, false, true),
        ] {
            assert_eq!(scroll.max_offset().x > px(0.), x, "{:?}", scroll.max_offset());
            assert_eq!(scroll.max_offset().y > px(0.), y, "{:?}", scroll.max_offset());
        }
        preview(&view, 2, w, cx);
        let bounds = both.bounds();
        let page = view.read(cx).detail.clone();
        let start = page.offset();
        swipe(bounds.center(), -48., -2., w, cx);
        assert_eq!(both.offset(), point(px(-48.), px(0.)));
        swipe(bounds.center(), 48., 0., w, cx);
        swipe(bounds.center(), -2., -48., w, cx);
        assert_eq!(both.offset(), point(px(0.), px(-48.)));
        assert_eq!(page.offset(), start);
        // The dual-axis preview reserves a gutter along both edges of the viewport.
        let right = point(bounds.right() + px(8.), bounds.bottom() - px(8.));
        click(right, w, cx);
        redraw(w, cx);
        assert_eq!(both.offset(), point(px(0.), -both.max_offset().y));
        click(point(bounds.right() - px(8.), bounds.bottom() + px(4.)), w, cx);
        redraw(w, cx);
        assert_eq!(both.offset().x, -both.max_offset().x);
        assert_eq!(both.offset().y, -both.max_offset().y);
        preview(&view, 3, w, cx);
        let outer_offset = view.read(cx).detail.offset();
        let track_end = point(auto.bounds().right() - px(8.), auto.bounds().bottom() - px(6.));
        click(track_end, w, cx);
        redraw(w, cx);
        assert_eq!(auto.offset().y, px(0.), "a hidden bar must not capture clicks");
        swipe(auto.bounds().center(), 0., -40., w, cx);
        assert_eq!(auto.offset().y, px(-40.));
        click(track_end, w, cx);
        redraw(w, cx);
        assert_eq!(auto.offset().y, -auto.max_offset().y, "scrolling activates the track");
        assert_eq!(vertical.offset().y, px(0.));
        assert_eq!(horizontal.offset().x, px(0.));
        assert_eq!(view.read(cx).detail.offset(), outer_offset);
    })
    .unwrap();
}
