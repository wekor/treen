use super::{click, render, toasts, window};
use crate::{ActiveTheme as _, Notification, NotificationPosition::*, push_notification, set_notification_position};
use gpui::{
    App, Bounds, InteractiveElement as _, MouseButton, Pixels, StatefulInteractiveElement as _, Styled as _, Window,
    div, point, px,
};
use std::{cell::Cell, rc::Rc};

fn cards(w: &Window, cx: &App) -> Vec<Bounds<Pixels>> {
    let mut cards = w
        .painted_quads()
        .into_iter()
        .filter(|q| {
            q.background.as_solid() == Some(cx.theme().popover)
                && q.corner_radii == gpui::Corners::all(cx.theme().radius().r18).scale(w.scale_factor())
        })
        .map(|q| q.bounds.map(|p| px(p.as_f32() / w.scale_factor())))
        .collect::<Vec<_>>();
    cards.sort_by_key(|b| (b.top(), b.left()));
    cards.dedup();
    cards
}

fn close_center(card: Bounds<Pixels>, cx: &App) -> gpui::Point<Pixels> {
    let inset = cx.theme().space().s4 + cx.theme().controls().xs.height * 0.5;
    point(card.right() - inset, card.top() + inset)
}

#[test]
fn each_position_anchors_to_the_window_from_the_first_frame() {
    let (mut app, handle) = window();
    app.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(true);
        let margin = cx.theme().space().s16;
        let viewport = w.viewport_size();
        for position in [
            TopLeft,
            TopCenter,
            TopRight,
            Center,
            BottomLeft,
            BottomCenter,
            BottomRight,
        ] {
            push_notification(w, Notification::info("Saved").title("Project").position(position), cx);
            render(w, cx);
            let painted = cards(w, cx);
            assert_eq!(painted.len(), 1, "{position:?}");
            let card = painted[0];
            assert_eq!(card.size.width, cx.theme().metrics().notification_width);
            match position {
                TopLeft | BottomLeft => assert_eq!(card.left(), margin),
                TopRight | BottomRight => assert_eq!(card.right(), viewport.width - margin),
                _ => assert_eq!(card.center().x, viewport.width * 0.5),
            }
            match position {
                TopLeft | TopCenter | TopRight => assert_eq!(card.top(), margin + crate::title_bar::caption_height(w)),
                Center => assert!((card.center().y - viewport.height * 0.5).abs() <= px(0.5)),
                _ => assert_eq!(card.bottom(), viewport.height - margin),
            }
            render(w, cx);
            assert_eq!(cards(w, cx), painted, "{position:?}");
            crate::clear_overlays(w, cx);
        }
    })
    .unwrap();
}

#[test]
fn a_window_default_survives_navigation_and_a_single_override() {
    let (mut app, handle) = window();
    app.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(true);
        set_notification_position(w, TopRight, cx);
        push_notification(w, Notification::info("One"), cx);
        push_notification(w, Notification::info("Two").position(BottomLeft), cx);
        push_notification(w, Notification::info("Three"), cx);
        render(w, cx);
        let original = toasts(w, cx);
        assert_eq!(original.read(cx).position, TopRight);
        assert_eq!(original.read(cx).list.items().len(), 2);
        assert_eq!(cards(w, cx).len(), 3);
        crate::clear_overlays(w, cx);
        push_notification(w, Notification::success("After navigation"), cx);
        assert_eq!(toasts(w, cx).read(cx).position, TopRight);
        set_notification_position(w, None, cx);
        crate::clear_overlays(w, cx);
        push_notification(w, Notification::success("Reset"), cx);
        assert_eq!(toasts(w, cx).read(cx).position, BottomRight);
    })
    .unwrap();
}

#[test]
fn resizing_centers_only_the_automatic_position_in_narrow_windows() {
    let mut app = crate::tests::themed_app();
    let (_, cx) = app.add_window_view(|_, _| super::Host);
    cx.simulate_resize(gpui::size(px(800.), px(600.)));
    cx.update(|w, cx| {
        cx.set_reduce_motion(true);
        push_notification(w, Notification::info("Saved"), cx);
        render(w, cx);
        assert_eq!(cards(w, cx)[0].right(), px(784.));
    });
    cx.simulate_resize(gpui::size(px(500.), px(600.)));
    cx.update(|w, cx| {
        render(w, cx);
        assert_eq!(cards(w, cx)[0].center().x, px(250.));
        crate::clear_overlays(w, cx);
        push_notification(w, Notification::info("Pinned").position(BottomRight), cx);
        render(w, cx);
        assert_eq!(cards(w, cx)[0].right(), px(484.));
    });
}

#[test]
fn neighboring_stacks_do_not_overlap_or_share_hover_and_dismissal() {
    let (mut app, handle) = window();
    app.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(true);
        for position in [TopLeft, TopCenter, TopRight] {
            push_notification(w, Notification::info("Ready").position(position), cx);
        }
        render(w, cx);
        render(w, cx);
        let boxes = cards(w, cx);
        assert_eq!(boxes.len(), 3);
        assert!(boxes[0].right() < boxes[1].left() && boxes[1].right() < boxes[2].left());
        assert_eq!(boxes[1].center().x, w.viewport_size().width * 0.5);
        let stacks = super::WindowLayers::get(w, cx).unwrap().toasts.clone();
        w.simulate_mouse_move(boxes[0].center(), cx);
        render(w, cx);
        assert!(stacks[0].read(cx).list.is_paused());
        assert!(!stacks[1].read(cx).list.is_paused());
        assert!(!stacks[2].read(cx).list.is_paused());
        push_notification(
            w,
            Notification::success("Newest").title("Project").position(TopLeft),
            cx,
        );
        render(w, cx);
        render(w, cx);
        let expanded = cards(w, cx);
        assert_eq!(expanded.len(), 4);
        assert!(expanded[0].size.height > expanded[3].size.height);
        assert_eq!(
            expanded[3].top(),
            expanded[0].bottom() + cx.theme().metrics().notification_gap
        );
        stacks[1].read(cx).focus.handle.clone().focus(w, cx);
        render(w, cx);
        crate::tests::dispatch_key("escape", w, cx);
        render(w, cx);
        assert!(stacks[1].read(cx).list.is_empty());
        assert_eq!(stacks[0].read(cx).list.items().len(), 2);
        assert_eq!(stacks[2].read(cx).list.items().len(), 1);
    })
    .unwrap();
}

#[test]
fn expanding_reveals_older_cards_without_replaying_their_entrance() {
    let (mut app, handle) = window();
    app.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(false);
        for message in ["First", "Second", "Third", "Fourth", "Fifth"] {
            push_notification(w, Notification::info(message).position(TopLeft), cx);
        }
        render(w, cx);
    })
    .unwrap();
    app.run_until_parked();
    app.advance_clock(treen_theme::Motion::default().duration_enter);
    app.update_window(handle, |_, w, cx| {
        render(w, cx);
        render(w, cx);
        let collapsed = cards(w, cx);
        assert_eq!(collapsed.len(), 3);
        w.simulate_mouse_move(collapsed[0].center(), cx);
        render(w, cx);
        assert_eq!(cards(w, cx).len(), 5);
    })
    .unwrap();
    app.run_until_parked();
    app.advance_clock(treen_theme::Motion::default().duration_enter);
    app.update_window(handle, |_, w, cx| {
        render(w, cx);
        let expanded = cards(w, cx);
        assert_eq!(expanded.len(), 5);
        for pair in expanded.windows(2) {
            assert_eq!(pair[1].top(), pair[0].bottom() + cx.theme().metrics().notification_gap);
        }
    })
    .unwrap();
}

#[test]
fn only_the_hovered_card_exposes_its_close_button_until_keyboard_focus() {
    let (mut app, handle) = window();
    app.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(true);
        for message in ["First", "Second"] {
            push_notification(w, Notification::info(message).position(TopLeft), cx);
        }
        render(w, cx);
        render(w, cx);
        let top = cards(w, cx)[0];
        w.simulate_mouse_move(top.center(), cx);
        render(w, cx);
        let expanded = cards(w, cx);
        assert_eq!(expanded.len(), 2);
        let (newer, older) = (expanded[0], expanded[1]);
        let close = close_center(older, cx);
        // A press without a preceding move must not activate the hidden button.
        click(w, MouseButton::Left, close, cx);
        let stack = toasts(w, cx);
        assert_eq!(stack.read(cx).list.items().len(), 2);
        w.simulate_mouse_move(close, cx);
        render(w, cx);
        click(w, MouseButton::Left, close, cx);
        w.simulate_mouse_move(point(px(1.), px(1.)), cx);
        render(w, cx);
        let remaining = stack.read(cx).list.items().next().unwrap();
        assert_eq!(remaining.value.note.message, "Second");
        assert_eq!(cards(w, cx), [newer]);
        stack.read(cx).focus.handle.clone().focus(w, cx);
        render(w, cx);
        w.focus_next(cx);
        render(w, cx);
        crate::tests::dispatch_key("enter", w, cx);
        assert!(stack.read(cx).list.is_empty());
    })
    .unwrap();
}

#[test]
fn closing_a_notification_does_not_click_the_sheet_footer_underneath() {
    let (mut app, handle) = window();
    app.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(true);
        let clicks = Rc::new(Cell::new(0));
        let footer_clicks = clicks.clone();
        crate::open_sheet(w, cx, move |sheet, _, _| {
            let clicks = footer_clicks.clone();
            sheet.w(px(480.)).footer(
                div()
                    .id("footer")
                    .w_full()
                    .h(px(80.))
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
            )
        });
        push_notification(w, Notification::success("Saved"), cx);
        render(w, cx);
        render(w, cx);
        let card = cards(w, cx)
            .into_iter()
            .find(|b| b.size.width == cx.theme().metrics().notification_width)
            .unwrap();
        let close = close_center(card, cx);
        w.simulate_mouse_move(close, cx);
        render(w, cx);
        click(w, MouseButton::Left, close, cx);
        render(w, cx);
        assert!(toasts(w, cx).read(cx).list.is_empty());
        assert!(crate::overlay::active_sheet(w, cx).is_some());
        assert_eq!(clicks.get(), 0);
        click(w, MouseButton::Left, close, cx);
        assert_eq!(clicks.get(), 1);
    })
    .unwrap();
}
