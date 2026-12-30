use super::{PopupAction, combo_box};
use crate::{Step, test_support::press};
use gpui::{Context, FocusHandle, IntoElement, Render, Styled, TestAppContext, Window, px};

struct Field {
    focus: FocusHandle,
    open: bool,
    requests: Vec<PopupAction>,
}

impl Render for Field {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        combo_box(
            "filter",
            &self.focus,
            self.open,
            false,
            cx.processor(|this, request, _, _| {
                this.requests.push(request);
            }),
        )
        .size(px(40.))
    }
}

#[test]
fn only_the_current_exit_can_return_focus_and_only_while_unfocused() {
    let mut app = TestAppContext::single();
    app.add_empty_window().update(|window, cx| {
        let mut focus = super::ModalFocus::default();
        let page = cx.focus_handle();
        let mut first = focus.open(cx.focus_handle(), Some(page.clone()), None);
        assert!(focus.close(1, &mut first, None, None, window));
        let mut replacement = focus.open(cx.focus_handle(), None, None);
        assert!(focus.close(2, &mut replacement, None, None, window));
        assert!(focus.take_return(1, false).is_none());
        assert_eq!(focus.take_return(2, false).unwrap().upgrade(), Some(page.clone()));
        assert!(focus.take_return(2, false).is_none());

        let mut last = focus.open(cx.focus_handle(), Some(page), None);
        assert!(focus.close(3, &mut last, None, None, window));
        assert!(focus.take_return(3, true).is_none());
        assert!(focus.take_return(3, false).is_none());
    });
}

#[test]
fn closed_combo_requests_open_until_the_host_accepts_it() {
    let mut app = TestAppContext::single();
    app.update(crate::bind_keys);
    let (view, cx) = app.add_window_view(|_, cx| Field {
        focus: cx.focus_handle(),
        open: false,
        requests: Vec::new(),
    });
    cx.update(|w, cx| {
        w.draw(cx).clear(cx);
        w.focus_next(cx);
    });
    for key in ["down", "enter", "escape"] {
        press(cx, key);
    }
    view.update(cx, |field, cx| {
        assert_eq!(field.requests, [PopupAction::Open, PopupAction::Open]);
        field.requests.clear();
        field.open = true;
        cx.notify();
    });
    cx.update(|w, cx| w.draw(cx).clear(cx));
    for key in ["down", "enter", "escape"] {
        press(cx, key);
    }
    cx.update(|_, cx| {
        assert_eq!(
            view.read(cx).requests,
            [
                PopupAction::Move(Step::Next),
                PopupAction::Confirm,
                PopupAction::Dismiss
            ]
        );
    });
}
