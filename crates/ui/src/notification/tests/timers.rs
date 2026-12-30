use super::{MOST, Notification, STAY, push_notification, toasts, window};
use std::{cell::Cell, rc::Rc, time::Duration};

#[test]
fn ten_thousand_pushes_reuse_the_first_wakeup_without_expiring_newer_cards() {
    let (mut app, handle) = window();
    app.update(|cx| cx.set_reduce_motion(true));
    let first = app.background_executor.now() + STAY;
    let step = Duration::from_millis(1);
    // Distinct timestamps exercise timer reuse as each batch evicts the previous one.
    for _ in 0..10 {
        app.update_window(handle, |_, w, cx| {
            for _ in 0..1_000 {
                push_notification(w, Notification::info("Saved"), cx);
            }
            let stack = toasts(w, cx);
            assert_eq!(stack.read(cx).timer.as_ref().unwrap().0, first);
        })
        .unwrap();
        app.advance_clock(step);
    }

    let stack = app.update_window(handle, |_, w, cx| toasts(w, cx)).unwrap();
    let updates = Rc::new(Cell::new(0));
    let hits = updates.clone();
    let _observer = app.update(|cx| cx.observe(&stack, move |_, _| hits.set(hits.get() + 1)));
    app.advance_clock(STAY - step * 10);
    app.run_until_parked();
    app.update(|cx| {
        let stack = stack.read(cx);
        assert!(stack.list.items().map(|item| item.id).eq(10_000 - MOST..10_000));
        assert_eq!(stack.timer.as_ref().unwrap().0, first + step * 9);
    });
    assert_eq!(updates.get(), 0);

    app.advance_clock(step * 9);
    app.run_until_parked();
    app.update(|cx| {
        assert!(stack.read(cx).list.is_empty());
        assert!(stack.read(cx).timer.is_none());
    });
    assert_eq!(updates.get(), 1);
}

#[test]
fn manual_dismissal_moves_the_wakeup_forward_to_finish_the_exit() {
    let (mut app, handle) = window();
    let stack = app
        .update_window(handle, |_, w, cx| {
            cx.set_reduce_motion(false);
            push_notification(w, Notification::info("First"), cx);
            push_notification(w, Notification::info("Second"), cx);
            let stack = toasts(w, cx);
            stack.update(cx, |list, cx| list.dismiss(0, w, cx));
            stack
        })
        .unwrap();
    app.run_until_parked();
    app.advance_clock(treen_theme::Motion::default().duration_panel);
    app.run_until_parked();
    app.update(|cx| {
        let stack = stack.read(cx);
        assert!(stack.list.items().map(|item| item.id).eq([1]));
        assert_eq!(stack.timer.as_ref().unwrap().0, stack.list.next_deadline().unwrap());
    });
}
