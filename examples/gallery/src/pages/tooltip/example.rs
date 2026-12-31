//! The first tooltip waits for its own delay. Neighbouring controls share the open hint.
use std::time::Duration;
use treen::{Button, gpui::*, h_flex, prelude::FluentBuilder as _};

pub fn row() -> impl IntoElement {
    let choices = if &*treen::rust_i18n::locale() == "zh-CN" {
        [
            ("立即", "移入后立即显示", Some(Duration::ZERO)),
            ("默认", "使用默认延迟，等待半秒后显示", None),
            ("慢速", "等待 1 秒后显示", Some(Duration::from_secs(1))),
        ]
    } else {
        [
            ("Immediate", "Appears on entry", Some(Duration::ZERO)),
            ("Default", "Uses the default half-second delay", None),
            ("Slow", "Appears after 1 second", Some(Duration::from_secs(1))),
        ]
    };
    h_flex()
        .py_8()
        .gap_3()
        .children(choices.into_iter().map(|(label, hint, delay)| {
            Button::new(label)
                .outline()
                .label(label)
                .tooltip(hint)
                .when_some(delay, |button, delay| button.tooltip_show_delay(delay))
        }))
}

struct Demo;

impl Render for Demo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        h_flex().size_full().justify_center().child(row())
    }
}

pub fn main() {
    treen::application().run(|cx| {
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.activate(true);
        cx.open_window(WindowOptions::default(), treen::init(|_, _| Demo))
            .detach_and_log_err(cx);
    });
}
