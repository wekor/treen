//! A single transition expands the schedule and fades in the status.

use treen::{
    Switch, Transition,
    gpui::{Text, ease_in_out},
    prelude::*,
    theme::StatusColor,
};

pub struct SyncSettings {
    enabled: bool,
}

impl SyncSettings {
    pub fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        Self { enabled: false }
    }
}

impl Render for SyncSettings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (label, schedule) = if &*treen::rust_i18n::locale() == "zh-CN" {
            ("自动同步", "每小时同步一次更改")
        } else {
            ("Automatic sync", "Sync changes every hour")
        };
        let switch = Switch::new("sync")
            .label(label)
            .checked(self.enabled)
            .on_change(cx.listener(|this, &enabled, _, cx| {
                this.enabled = enabled;
                cx.notify();
            }));

        // Sample once. Reversing the switch reverses both stages from their current positions.
        let phase = Transition::new(cx.theme().motion_tokens().duration_enter)
            .with_easing(ease_in_out)
            .phase("schedule", self.enabled, window, cx);
        let theme = cx.theme();
        let row = theme.controls().md.height;
        let gap = theme.space().sm;
        let height = phase.interpolate_between_clamped(0.0..=0.75, px(0.), row);
        let opacity = phase.interpolate_between_clamped(0.25..=1.0, 0., 1.);
        let text = if self.enabled {
            Text::new("frequency".into(), schedule.into())
        } else {
            Text::new_inaccessible(schedule.into())
        };
        let details = div()
            .h(height)
            .overflow_hidden()
            .rounded(theme.radius().sm)
            .bg(theme.status(StatusColor::Success).soft)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(row)
                    .gap(gap)
                    .opacity(opacity)
                    .text_sm()
                    .text_color(theme.foreground)
                    .child(div().size(px(6.)).rounded_full().bg(theme.success))
                    .child(text),
            );

        // Reserve both rows so the switch stays under the pointer.
        div().size_full().flex().items_center().justify_center().child(
            div()
                .flex()
                .flex_col()
                .w_full()
                .max_w(px(288.))
                .h(row * 2. + gap)
                .gap(gap)
                .child(div().flex().items_center().justify_center().h(row).child(switch))
                .child(details),
        )
    }
}

pub fn main() {
    treen::application().run(|cx| {
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.activate(true);
        cx.open_window(WindowOptions::default(), treen::init(SyncSettings::new))
            .detach_and_log_err(cx);
    });
}
