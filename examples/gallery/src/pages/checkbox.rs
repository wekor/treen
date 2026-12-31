use treen::gpui::*;

use super::{Preview, Variant, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = example!("usage", treen::Checkbox::new("terms").label("Terms"));

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.default", render, |_| {
        r#"treen::Checkbox::new("notify").label("发布时通知团队成员")
    .checked(self.notify_team)
    .on_change(cx.listener(|this, checked: &bool, _, cx| {
        this.notify_team = *checked;
        cx.notify();
    }))"#
    }),
    variant(
        "examples.checked",
        render,
        |_| r#"treen::Checkbox::new("sync").label("同步").checked(true)"#,
    ),
    variant(
        "examples.indeterminate",
        render,
        |_| r#"treen::Checkbox::new("sync").label("同步").indeterminate(true)"#,
    ),
    variant(
        "examples.disabled",
        render,
        |_| r#"treen::Checkbox::new("sync").label("同步").disabled(true)"#,
    ),
    variant("examples.with_description", render, |_| {
        r#"use treen::{Checkbox, Typography, prelude::*, v_flex};

let enabled = self.notify_team;
let hint = if enabled { "团队成员将收到一封更新邮件。" } else { "这次更新不会发送邮件。" };
Checkbox::new("notify").accessibility_label("发布时通知团队成员")
    .checked(enabled)
    .child(v_flex().gap_1()
        .child(text!("发布时通知团队成员"))
        .child(Typography::muted(hint)))
    .on_change(cx.listener(|this, checked: &bool, _, cx| {
        this.notify_team = *checked;
        cx.notify();
    }))"#
    }),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    let checkbox = treen::Checkbox::new(preview.id)
        .checked(preview.examples.checks[i] == Some(true))
        .indeterminate(preview.examples.checks[i].is_none())
        .disabled(i == 3)
        .on_change(cx.listener(move |this, on: &bool, _, cx| {
            this.examples.checks[i] = Some(*on);
            cx.notify();
        }));
    if i != 4 {
        return checkbox
            .label(tr(if i == 0 { "notify_team" } else { "sync" }))
            .into_any_element();
    }
    let hint = if preview.examples.checks[i] == Some(true) {
        "notify_on"
    } else {
        "notify_off"
    };
    checkbox
        .accessibility_label(tr("notify_team"))
        .child(
            treen::v_flex()
                .gap_1()
                .child(text!(tr("notify_team")))
                .child(treen::Typography::muted(tr(hint))),
        )
        .into_any_element()
}
