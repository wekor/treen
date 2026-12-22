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
