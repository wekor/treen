use super::{active_dialog, close};
use crate::alert_dialog::{self, confirm};
use crate::tests::dispatch_key as press;
use crate::{Overlay, Saving, close_dialog, open_alert_dialog, open_dialog};
use gpui::{
    AnyWindowHandle, App, AppContext, ClickEvent, Context, HeadlessAppContext, InputEvent as _,
    InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, MouseUpEvent, NoopTextSystem,
    ParentElement as _, Render, TestAppContext, Window, div, point, px, size,
};
use std::{cell::Cell, rc::Rc, sync::Arc, time::Duration};

struct Host;

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().id("outside").tab_index(0)
    }
}

fn rendered_window() -> (HeadlessAppContext, AnyWindowHandle) {
    let mut app = HeadlessAppContext::new(Arc::new(NoopTextSystem::new()));
    let window = app
        .open_window(size(px(960.), px(640.)), crate::init(|_, _| Host))
        .unwrap();
    (app, window.into())
}

#[test]
fn sheet_travel_matches_the_constrained_width() {
    use crate::ActiveTheme as _;
    use gpui::{Styled as _, canvas, relative};
    for mode in 0..5 {
        let (mut app, handle) = rendered_window();
        let left = Rc::new(Cell::new(px(0.)));
        let seen = left.clone();
        let expected = app
            .update_window(handle, |_, w, cx| {
                cx.set_reduce_motion(mode == 4);
                crate::open_sheet(w, cx, move |sheet, _, _| {
                    let x = seen.clone();
                    let sheet = match mode {
                        0 => sheet.size(px(600.)),
                        1 => sheet.w(px(600.)),
                        2 => sheet.w(relative(0.5)),
                        3 => sheet.w(px(1400.)),
                        _ => sheet.w(px(600.)).size(px(400.)),
                    };
                    sheet.child(canvas(move |bounds, _, _| x.set(bounds.left()), |_, (), _, _| {}).h(px(10.)))
                });
                redraw(w, cx);
                match mode {
                    2 => px(480.),
                    3 => w.viewport_size().width - cx.theme().space().xxl,
                    4 => px(0.),
                    _ => px(600.),
                }
            })
            .unwrap();
        let first = left.get();
        if mode == 4 {
            app.advance_clock(Duration::from_millis(20));
            app.update_window(handle, |_, w, cx| {
                cx.set_reduce_motion(false);
                redraw(w, cx);
            })
            .unwrap();
            assert_eq!(left.get(), first, "restoring motion must not replay sheet entry");
        }
        app.advance_clock(Duration::from_millis(800));
        app.update_window(handle, |_, w, cx| redraw(w, cx)).unwrap();
        assert_eq!(first - left.get(), expected, "width case {mode}");
    }
}

fn redraw(window: &mut Window, cx: &mut App) {
    window.refresh();
    window.draw(cx).clear(cx);
}

fn assert_empty(window: &Window, cx: &App) {
    let overlays = super::ModalStack::get(window, cx).unwrap();
    assert!(overlays.sheet.is_none() && overlays.dialogs.is_empty());
}

#[test]
fn escape_closes_the_select_before_the_dialog_and_tab_stays_inside() {
    let (mut app, handle) = rendered_window();
    let last = app
        .update_window(handle, |_, window, cx| {
            let items = cx.new(|cx| crate::SelectState::new(vec!["A", "B"], Some(0), cx));
            let last = cx.focus_handle();
            let button = last.clone();
            open_dialog(window, cx, move |d, _, _| {
                d.close_button(false)
                    .child(crate::Select::new(&items))
                    .child(crate::Button::new("last").track_focus(&button).label("Last"))
            });
            redraw(window, cx);
            last
        })
        .unwrap();
    app.update_window(handle, |_, window, cx| {
        redraw(window, cx);
        let trigger = window.focused(cx).unwrap();
        assert_ne!(trigger, last);
        press("down", window, cx);
        redraw(window, cx);
        assert!(!trigger.is_focused(window));
        press("escape", window, cx);
        redraw(window, cx);
        assert!(trigger.is_focused(window) && crate::has_dialog(window, cx));
        press("shift-tab", window, cx);
        assert!(last.is_focused(window));
        press("tab", window, cx);
        assert!(trigger.is_focused(window));
        press("space", window, cx);
        redraw(window, cx);
        press("tab", window, cx);
        redraw(window, cx);
        assert!(last.is_focused(window));
        press("escape", window, cx);
        assert!(!crate::has_dialog(window, cx));
    })
    .unwrap();
}

#[test]
fn form_tab_traversal_leaves_the_textarea_skips_disabled_fields_and_respects_composition() {
    use gpui::{EntityInputHandler as _, Focusable as _};
    let (mut app, handle) = rendered_window();
    let (notes, name) = app
        .update_window(handle, |_, w, cx| {
            let notes = cx.new(|cx| crate::TextareaState::new(w, cx));
            let skipped = cx.new(|cx| crate::InputState::new(w, cx));
            let name = cx.new(|cx| crate::InputState::new(w, cx));
            let fields = (notes.clone(), name.clone());
            open_dialog(w, cx, move |d, _, _| {
                d.close_button(false)
                    .child(crate::Textarea::new(&notes))
                    .child(crate::Input::new(&skipped).disabled(true))
                    .child(crate::Input::new(&name))
            });
            redraw(w, cx);
            fields
        })
        .unwrap();
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        assert!(notes.focus_handle(cx).is_focused(w));
        press("tab", w, cx);
        redraw(w, cx);
        assert!(name.focus_handle(cx).is_focused(w));
        press("shift-tab", w, cx);
        redraw(w, cx);
        assert!(notes.focus_handle(cx).is_focused(w));
        notes.update(cx, |s, cx| s.replace_and_mark_text_in_range(None, "draft", None, w, cx));
        press("escape", w, cx);
        redraw(w, cx);
        assert!(!notes.read(cx).is_composing());
        assert!(notes.read(cx).value().is_empty());
        assert!(crate::has_dialog(w, cx));
        press("escape", w, cx);
        assert!(!crate::has_dialog(w, cx));
    })
    .unwrap();
}

#[test]
fn a_dialog_without_tab_stops_keeps_focus_off_the_page() {
    let (mut app, handle) = rendered_window();
    let scope = app
        .update_window(handle, |_, window, cx| {
            open_dialog(window, cx, |d, _, _| d.close_button(false).title("Details"));
            redraw(window, cx);
            window.focused(cx).unwrap()
        })
        .unwrap();
    app.update_window(handle, |_, window, cx| {
        for key in ["tab", "shift-tab"] {
            press(key, window, cx);
            assert!(scope.is_focused(window));
        }
    })
    .unwrap();
}

#[test]
fn a_destructive_alert_with_cancel_requires_moving_focus_to_confirm() {
    for confirm in [false, true] {
        let (mut app, handle) = rendered_window();
        let accepted = Rc::new(Cell::new(0));
        app.update_window(handle, |_, window, cx| {
            let count = accepted.clone();
            open_alert_dialog(window, cx, move |alert, _, _| {
                let count = count.clone();
                alert
                    .title("Delete draft?")
                    .show_cancel(true)
                    .ok_variant(crate::ButtonVariant::Destructive)
                    .on_ok(move |_, _, _| {
                        count.set(count.get() + 1);
                        true
                    })
            });
            redraw(window, cx);
        })
        .unwrap();
        app.update_window(handle, |_, window, cx| {
            redraw(window, cx);
            if confirm {
                press("tab", window, cx);
            }
            press("enter", window, cx);
            assert!(!crate::has_dialog(window, cx));
        })
        .unwrap();
        assert_eq!(accepted.get(), usize::from(confirm));
    }
}

#[test]
fn rejecting_confirmation_preserves_focus_and_allows_one_retry() {
    let (mut app, handle) = rendered_window();
    let attempts = Rc::new(Cell::new(0));
    app.update_window(handle, |_, w, cx| {
        let attempts = attempts.clone();
        open_alert_dialog(w, cx, move |alert, _, _| {
            let attempts = attempts.clone();
            alert.title("Save").on_ok(move |_, _, _| {
                attempts.set(attempts.get() + 1);
                attempts.get() == 2
            })
        });
        redraw(w, cx);
    })
    .unwrap();
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        let focus = w.focused(cx).expect("confirmation button");
        let id = active_dialog(w, cx).expect("open confirmation");
        press("enter", w, cx);
        redraw(w, cx);
        assert_eq!(attempts.get(), 1);
        assert_eq!(active_dialog(w, cx), Some(id));
        assert!(focus.is_focused(w));
        press("enter", w, cx);
        assert_eq!(attempts.get(), 2);
        assert!(!crate::has_dialog(w, cx));
    })
    .unwrap();
}

#[test]
fn enter_only_accepts_an_alert_and_escape_and_backdrop_obey_dismissal() {
    let (mut app, handle) = rendered_window();
    let accepted = Rc::new(Cell::new(0));
    let closed = Rc::new(Cell::new(0));
    app.update_window(handle, |_, window, cx| {
        let done = closed.clone();
        Overlay::dialog(|d, _, _| d.close_button(false).title("Form"))
            .on_close(move |_, _| done.set(done.get() + 1))
            .open(window, cx);
        redraw(window, cx);
    })
    .unwrap();
    app.update_window(handle, |_, window, cx| {
        press("enter", window, cx);
        assert!(crate::has_dialog(window, cx));
        press("escape", window, cx);
    })
    .unwrap();
    assert_eq!(closed.get(), 1);
    app.update_window(handle, |_, window, cx| {
        assert!(!crate::has_dialog(window, cx));
        let clicks = accepted.clone();
        let done = closed.clone();
        Overlay::alert_dialog(move |alert, _, _| {
            let clicks = clicks.clone();
            alert.title("Confirm").on_ok(move |_, _, _| {
                clicks.set(clicks.get() + 1);
                true
            })
        })
        .on_close(move |_, _| done.set(done.get() + 1))
        .open(window, cx);
        redraw(window, cx);
    })
    .unwrap();
    app.update_window(handle, |_, window, cx| {
        redraw(window, cx);
        let position = point(px(20.), px(20.));
        let button = MouseButton::Left;
        window.dispatch_event(
            MouseDownEvent {
                button,
                position,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            MouseUpEvent {
                button,
                position,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        assert!(crate::has_dialog(window, cx));
        press("enter", window, cx);
        press("enter", window, cx);
    })
    .unwrap();
    assert_eq!(accepted.get(), 1);
    assert_eq!(closed.get(), 2);
}

#[test]
fn early_dialog_exit_only_takes_time_for_the_visible_distance() {
    let (mut app, handle) = rendered_window();
    app.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(false);
        open_dialog(w, cx, |d, _, _| d.title("Details"));
        redraw(w, cx);
    })
    .unwrap();
    // A quarter of the default 100 ms entry shows 1 - 0.75^3 of the dialog.
    app.advance_clock(Duration::from_millis(25));
    app.update_window(handle, |_, w, cx| {
        close_dialog(w, cx);
        redraw(w, cx);
    })
    .unwrap();
    for (ms, remaining) in [(55, 1), (5, 0)] {
        app.advance_clock(Duration::from_millis(ms));
        app.update_window(handle, |_, w, cx| redraw(w, cx)).unwrap();
        app.update_window(handle, |_, w, cx| {
            assert_eq!(super::ModalStack::get(w, cx).unwrap().dialogs.len(), remaining);
        })
        .unwrap();
    }
}

#[test]
fn redrawing_and_finishing_the_exit_cannot_repeat_the_close_handler() {
    let (mut app, handle) = rendered_window();
    for overlay in [
        Overlay::sheet(|s, _, _| s.title("Sheet")),
        Overlay::dialog(|d, _, _| d.title("Dialog")),
        Overlay::alert_dialog(|a, _, _| a.title("Alert")),
    ] {
        let closed = Rc::new(Cell::new(0));
        let done = closed.clone();
        let id = app
            .update_window(handle, |_, window, cx| {
                let id = overlay.on_close(move |_, _| done.set(done.get() + 1)).open(window, cx);
                redraw(window, cx);
                redraw(window, cx);
                id
            })
            .unwrap();
        app.advance_clock(Duration::from_millis(250));
        app.update_window(handle, |_, window, cx| {
            redraw(window, cx);
            id.close(window, cx);
            redraw(window, cx);
        })
        .unwrap();
        assert_eq!(closed.get(), 1);
        app.advance_clock(Duration::from_millis(250));
        app.update_window(handle, |_, window, cx| {
            redraw(window, cx);
            id.close(window, cx);
        })
        .unwrap();
        app.update_window(handle, |_, window, cx| {
            assert_empty(window, cx);
        })
        .unwrap();
        assert_eq!(closed.get(), 1);
    }
}

#[test]
fn sheet_dismissal_can_be_vetoed_and_an_old_confirmation_cannot_close_its_replacement() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    let asked = Rc::new(Cell::new(None));
    cx.update(|window, cx| {
        let request = asked.clone();
        Overlay::sheet(|s, _, _| s)
            .on_cancel(move |id, window, cx| {
                request.set(Some(id));
                open_alert_dialog(window, cx, |a, _, _| a);
            })
            .open(window, cx);
        crate::cancel_sheet(window, cx);
    });
    cx.update(|window, cx| {
        let old = asked.get().unwrap();
        assert_eq!(super::active_sheet(window, cx), Some(old.0));
        assert!(crate::has_dialog(window, cx));
        crate::open_sheet(window, cx, |s, _, _| s);
        let replacement = super::active_sheet(window, cx).unwrap();
        old.close(window, cx);
        close_dialog(window, cx);
        assert_eq!(super::active_sheet(window, cx), Some(replacement));
    });
}

#[test]
fn horizontal_swipes_move_the_nested_strip_without_scrolling_the_dialog_or_sheet() {
    use crate::tests::dispatch_swipe;
    use gpui::{ScrollHandle, StatefulInteractiveElement as _, Styled as _};

    for sheet in [false, true] {
        let (mut app, handle) = rendered_window();
        app.update_window(handle, |_, w, cx| {
            cx.set_reduce_motion(true);
            let strip = ScrollHandle::new();
            let scroll = strip.clone();
            let content = move || {
                div().flex_none().h(px(1600.)).child(
                    div()
                        .id("strip")
                        .h(px(80.))
                        .overflow_x_scroll()
                        .restrict_scroll_to_axis()
                        .track_scroll(&scroll)
                        .child(div().w(px(1400.)).h(px(80.))),
                )
            };
            if sheet {
                crate::open_sheet(w, cx, move |s, _, _| s.child(content()));
            } else {
                open_dialog(w, cx, move |d, _, _| d.child(content()));
            }
            redraw(w, cx);
            let bounds = strip.bounds();
            dispatch_swipe(bounds.center(), -48., 0., w, cx);
            redraw(w, cx);
            assert_eq!(strip.offset().x, px(-48.));
            assert_eq!(strip.bounds(), bounds, "sheet={sheet}");
            dispatch_swipe(bounds.center(), 0., -48., w, cx);
            redraw(w, cx);
            assert_eq!(strip.bounds().top(), bounds.top() - px(48.));
            assert_eq!(strip.offset().x, px(-48.));
        })
        .unwrap();
    }
}

#[test]
fn sheet_scrolls_only_its_body_and_stops_building_as_soon_as_it_closes() {
    use gpui::{PlatformInput, ScrollDelta, ScrollEvent, ScrollSource, Styled, TouchPhase, canvas};

    let (mut app, handle) = rendered_window();
    let positions = Rc::new(std::array::from_fn::<_, 3, _>(|_| Cell::new(px(0.))));
    let observed = positions.clone();
    let form = Rc::downgrade(&positions);
    app.update_window(handle, |_, w, cx| {
        cx.set_reduce_motion(false);
        crate::open_sheet(w, cx, move |sheet, _, _| {
            let marker = |index: usize| {
                let observed = observed.clone();
                canvas(move |bounds, _, _| observed[index].set(bounds.top()), |_, _, _, _| {}).h(px(32.))
            };
            sheet
                .title(marker(0))
                .child(marker(1))
                .child(div().h(px(2000.)))
                .footer(marker(2))
        });
        redraw(w, cx);
    })
    .unwrap();
    app.advance_clock(Duration::from_millis(250));
    let before = app
        .update_window(handle, |_, w, cx| {
            redraw(w, cx);
            let before = positions.each_ref().map(Cell::get);
            w.dispatch_event(
                PlatformInput::Scroll(ScrollEvent {
                    position: point(px(850.), px(200.)),
                    delta: ScrollDelta::Pixels(point(px(0.), px(-405.))),
                    modifiers: Default::default(),
                    touch_phase: TouchPhase::Moved,
                    source: ScrollSource::Pointer,
                }),
                cx,
            );
            before
        })
        .unwrap();
    app.update_window(handle, |_, w, cx| {
        redraw(w, cx);
        let [heading, body, footer] = positions.each_ref().map(Cell::get);
        assert_eq!((heading, footer), (before[0], before[2]));
        assert!(body < before[1]);
        crate::close_sheet(w, cx);
        assert_empty(w, cx);
        redraw(w, cx);
    })
    .unwrap();
    drop(positions);
    assert!(form.upgrade().is_none(), "a closed sheet still holds its form");
}

#[test]
fn an_old_completion_is_scoped_to_its_window_and_does_not_survive_a_screen_change() {
    let mut app = TestAppContext::single();
    let mut first = app.add_empty_window().clone();
    let second = app.add_empty_window();
    let id = first.update(|window, cx| open_dialog(window, cx, |d, _, _| d));
    second.update(|window, cx| {
        let other = open_dialog(window, cx, |d, _, _| d);
        id.close(window, cx);
        assert_eq!(active_dialog(window, cx), Some(other.0));
    });
    first.update(|window, cx| {
        crate::clear_overlays(window, cx);
        let next = open_dialog(window, cx, |d, _, _| d);
        id.close(window, cx);
        assert_eq!(active_dialog(window, cx), Some(next.0));
    });
}

#[test]
fn closing_a_covered_form_keeps_the_alert_focused_and_skips_the_form_on_return() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let page = cx.focus_handle();
        page.focus(window, cx);
        let saving = Saving::default();
        open_dialog(window, cx, |d, _, _| d);
        let form = active_dialog(window, cx).unwrap();
        assert!(saving.start(window, cx));
        open_alert_dialog(window, cx, |a, _, _| a);
        let alert = active_dialog(window, cx).unwrap();
        let focus = window.focused(cx).unwrap();
        saving.end(true, window, cx);
        super::forget(form, window, cx);
        assert!(focus.is_focused(window));
        close_dialog(window, cx);
        super::forget(alert, window, cx);
        assert!(page.is_focused(window));
    });
}

#[test]
fn a_replacement_dialog_returns_focus_to_the_page_after_both_exits() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let page = cx.focus_handle();
        page.focus(window, cx);
        open_dialog(window, cx, |d, _, _| d);
        let first = active_dialog(window, cx).unwrap();
        close_dialog(window, cx);
        open_dialog(window, cx, |d, _, _| d);
        let second = active_dialog(window, cx).unwrap();
        super::forget(first, window, cx);
        close_dialog(window, cx);
        super::forget(second, window, cx);
        assert!(page.is_focused(window));
    });
}

#[test]
fn a_sheet_opened_under_a_dialog_waits_its_turn_for_focus() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let page = cx.focus_handle();
        page.focus(window, cx);
        open_dialog(window, cx, |d, _, _| d);
        let dialog = active_dialog(window, cx).unwrap();
        let focus = window.focused(cx).unwrap();
        crate::open_sheet(window, cx, |s, _, _| s);
        let sheet = super::active_sheet(window, cx).unwrap();
        assert!(focus.is_focused(window));
        close_dialog(window, cx);
        super::forget(dialog, window, cx);
        assert!(
            super::ModalStack::get(window, cx)
                .unwrap()
                .sheet
                .as_ref()
                .unwrap()
                .focus
                .is_focused(window)
        );
        crate::close_sheet(window, cx);
        super::forget(sheet, window, cx);
        assert!(page.is_focused(window));
    });
}

#[test]
fn a_closing_alert_cannot_confirm_again() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        open_alert_dialog(window, cx, |d, _, _| d);
        let id = active_dialog(window, cx).unwrap();
        let ok: alert_dialog::OnOk = Rc::new(|_, _, _| true);
        let event = ClickEvent::default();
        assert!(confirm(id, &ok, &event, window, cx));
        close(id, window, cx);
        assert!(!confirm(id, &ok, &event, window, cx));
    });
}

#[test]
fn a_hidden_or_invalid_confirmation_does_not_dismiss_another_layer() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        open_alert_dialog(window, cx, |d, _, _| d);
        let id = active_dialog(window, cx).unwrap();
        let invalid: alert_dialog::OnOk = Rc::new(|_, _, _| false);
        let event = ClickEvent::default();
        assert!(!confirm(id, &invalid, &event, window, cx));
        assert_eq!(active_dialog(window, cx), Some(id));
        open_dialog(window, cx, |d, _, _| d);
        let hidden: alert_dialog::OnOk = Rc::new(|_, _, _| panic!("hidden alert was activated"));
        assert!(!confirm(id, &hidden, &event, window, cx));
    });
}

#[test]
fn a_sheet_closed_by_its_owner_notifies_it_once_after_the_update() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    let owner = cx.update(|window, cx| {
        let owner = cx.new(|_| 0);
        let weak = owner.downgrade();
        Overlay::sheet(|sheet, _, _| sheet)
            .on_close(move |_, cx| {
                weak.update(cx, |closed, _| *closed += 1).unwrap();
            })
            .open(window, cx);
        owner.update(cx, |_, cx| {
            crate::close_sheet(window, cx);
            crate::close_sheet(window, cx);
        });
        owner
    });
    cx.update(|_, cx| assert_eq!(*owner.read(cx), 1));
}

#[test]
fn replacing_a_sheet_finalizes_the_old_form_without_clearing_the_new_one() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    let original = Saving::default();
    let next = Saving::default();
    let closed = Rc::new(Cell::new(0));
    let owner = cx.update(|window, cx| {
        let owner = cx.new(|_| Some(original.clone()));
        let weak = owner.downgrade();
        let calls = closed.clone();
        Overlay::sheet(|s, _, _| s)
            .on_close(move |_, cx| {
                calls.set(calls.get() + 1);
                weak.update(cx, |draft, _| {
                    draft.take_if(|d| d.same_form(&original));
                })
                .unwrap();
            })
            .open(window, cx);
        owner.update(cx, |draft, cx| {
            *draft = Some(next.clone());
            crate::open_sheet(window, cx, |s, _, _| s);
        });
        owner
    });
    assert_eq!(closed.get(), 1);
    cx.update(|_, cx| assert!(owner.read(cx).as_ref().unwrap().same_form(&next)));
}

#[test]
fn an_exiting_dialog_stops_receiving_input_and_respects_explicit_focus_changes() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let page = cx.focus_handle();
        let other = cx.focus_handle();
        page.focus(window, cx);
        let dialog = open_dialog(window, cx, |d, _, _| d);
        dialog.close(window, cx);
        assert!(window.focused(cx).is_none());
        other.focus(window, cx);
        super::forget(dialog.0, window, cx);
        assert!(other.is_focused(window));
    });
}

#[test]
fn a_closed_sheet_does_not_take_focus_from_the_next_dialog() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        crate::open_sheet(window, cx, |sheet, _, _| sheet);
        let id = super::ModalStack::get(window, cx).unwrap().sheet.as_ref().unwrap().id;
        crate::close_sheet(window, cx);
        open_dialog(window, cx, |d, _, _| d);
        let focus = window.focused(cx).unwrap();
        super::forget(id, window, cx);
        assert!(focus.is_focused(window));
        assert!(super::ModalStack::get(window, cx).unwrap().sheet.is_none());
    });
}

#[test]
fn a_late_sheet_response_cannot_dismiss_or_set_errors_on_the_next_form() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let saving = Saving::default();
        for saved in [true, false] {
            crate::open_sheet(window, cx, |sheet, _, _| sheet);
            assert!(saving.start_sheet(window, cx));
            assert!(!saving.start_sheet(window, cx));
            crate::close_sheet(window, cx);
            crate::open_sheet(window, cx, |sheet, _, _| sheet);
            let next = super::active_sheet(window, cx).unwrap();
            assert!(!saving.end(saved, window, cx));
            assert_eq!(super::active_sheet(window, cx), Some(next));
            assert!(saving.start_sheet(window, cx));
            assert!(saving.end(saved, window, cx));
            assert_eq!(super::active_sheet(window, cx), (!saved).then_some(next));
        }
    });
}

#[test]
fn a_late_save_leaves_the_new_dialog_open() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let saving = Saving::default();
        open_dialog(window, cx, |d, _, _| d);
        assert!(saving.start(window, cx));
        assert!(!saving.start(window, cx));
        close_dialog(window, cx);
        open_dialog(window, cx, |d, _, _| d);
        let second = active_dialog(window, cx).unwrap();
        saving.end(true, window, cx);
        assert_eq!(active_dialog(window, cx), Some(second));
        assert!(saving.start(window, cx));
        saving.end(false, window, cx);
        assert!(!saving.busy());
        assert_eq!(active_dialog(window, cx), Some(second));
        assert!(saving.start(window, cx));
        saving.end(true, window, cx);
        assert!(active_dialog(window, cx).is_none());
    });
}

/// The content builder must be unnecessary even for forms opened and closed during an owner update.
fn unrendered_overlays() -> [Overlay; 3] {
    [
        Overlay::sheet(|_, _, _| panic!("rendered a closed sheet")),
        Overlay::dialog(|_, _, _| panic!("rendered a closed dialog")),
        Overlay::alert_dialog(|_, _, _| panic!("rendered a closed confirmation")),
    ]
}

#[test]
fn closing_before_first_draw_notifies_once_and_releases_focus() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    for overlay in unrendered_overlays() {
        let count = Rc::new(Cell::new(0));
        let calls = count.clone();
        let page = cx.update(|window, cx| {
            let page = cx.focus_handle();
            page.focus(window, cx);
            let id = overlay
                .on_close(move |_, _| calls.set(calls.get() + 1))
                .open(window, cx);
            id.close(window, cx);
            id.close(window, cx);
            assert_eq!(count.get(), 0);
            page
        });
        assert_eq!(count.get(), 1);
        cx.update(|window, cx| {
            assert!(page.is_focused(window));
            assert_empty(window, cx);
        });
    }
}

#[test]
fn a_sheet_replaced_before_first_draw_notifies_once() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    let count = Rc::new(Cell::new(0));
    let calls = count.clone();
    let next = cx.update(|window, cx| {
        let old = Overlay::sheet(|_, _, _| panic!("rendered a replaced sheet"))
            .on_close(move |_, _| calls.set(calls.get() + 1))
            .open(window, cx);
        let next = crate::open_sheet(window, cx, |s, _, _| s);
        old.close(window, cx);
        next
    });
    assert_eq!(count.get(), 1);
    cx.update(|window, cx| assert_eq!(super::active_sheet(window, cx), Some(next.0)));
}

#[test]
fn cancellation_checks_live_state_and_only_a_committed_close_notifies() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    for overlay in unrendered_overlays() {
        let dirty = Rc::new(Cell::new(false));
        let checked = Rc::new(Cell::new(false));
        let closed = Rc::new(Cell::new(false));
        let (unsaved, asked, done) = (dirty.clone(), checked.clone(), closed.clone());
        cx.update(|window, cx| {
            let id = overlay
                .on_cancel(move |id, window, cx| {
                    asked.set(true);
                    if !unsaved.get() {
                        id.close(window, cx);
                    }
                })
                .on_close(move |_, _| done.set(true))
                .open(window, cx);
            dirty.set(true);
            id.dismiss(window, cx);
        });
        assert!(checked.get());
        assert!(!closed.get());
        dirty.set(false);
        cx.update(|window, cx| {
            if crate::has_dialog(window, cx) {
                crate::cancel_dialog(window, cx);
            } else {
                crate::cancel_sheet(window, cx);
            }
        });
        assert!(closed.get());
    }
}

#[test]
fn clearing_the_screen_discards_queued_and_active_callbacks() {
    let mut app = TestAppContext::single();
    let cx = app.add_empty_window();
    let next = cx.update(|window, cx| {
        let sheet = Overlay::sheet(|s, _, _| s)
            .on_close(|_, _| panic!("old sheet notified the new screen"))
            .open(window, cx);
        sheet.close(window, cx);
        let dialog = Overlay::dialog(|d, _, _| d)
            .on_cancel(|_, _, _| panic!("old dialog intercepted dismissal on the new screen"))
            .on_close(|_, _| panic!("screen reset fired the old close handler"))
            .open(window, cx);
        dialog.dismiss(window, cx);
        crate::clear_overlays(window, cx);
        open_dialog(window, cx, |d, _, _| d)
    });
    cx.update(|window, cx| assert_eq!(active_dialog(window, cx), Some(next.0)));
}
