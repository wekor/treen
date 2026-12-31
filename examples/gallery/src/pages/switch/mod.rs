pub mod example;

use treen::gpui::*;

use super::{Preview, Variant, standalone, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = example!("usage", treen::Switch::new("sync").label("Sync"));

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.on", render, |_| {
        r#"treen::Switch::new("sync").label("自动同步")
    .checked(self.auto_sync)
    .on_change(cx.listener(|this, enabled: &bool, _, cx| {
        this.auto_sync = *enabled;
        cx.notify();
    }))"#
    }),
    variant("examples.off", render, |_| {
        r#"treen::Switch::new("sync").label("同步")
    .checked(false)"#
    }),
    variant("examples.disabled", render, |_| {
        r#"treen::Switch::new("sync").label("同步")
    .checked(true).disabled(true)"#
    }),
    variant(
        "examples.small",
        render,
        |_| r#"treen::Switch::new("sync").small().label("同步").checked(true)"#,
    ),
    variant("examples.with_description", render, |_| {
        r#"use treen::{Switch, Typography, h_flex, prelude::*, v_flex};

let enabled = self.auto_sync;
let hint = if enabled { "保存时同步到其他设备。" } else { "更改只保存在这台设备上。" };
h_flex().w_full().max_w(px(336.)).justify_between()
    .child(v_flex().gap_1()
        .child(text!("自动同步"))
        .child(Typography::muted(hint)))
    .child(Switch::new("sync").accessibility_label("自动同步")
        .checked(enabled)
        .on_change(cx.listener(|this, on: &bool, _, cx| {
            this.auto_sync = *on;
            cx.notify();
        })))"#
    }),
    standalone(
        "examples.transition",
        |p, _| super::demo(&p.examples.transition_example, example::SyncSettings::new),
        |_| include_str!("example.rs"),
    ),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    let switch = treen::Switch::new(preview.id);
    let switch = if i == 3 { switch.small() } else { switch };
    let switch = switch
        .checked(preview.examples.switches[i])
        .disabled(i == 2)
        .on_change(cx.listener(move |this, on: &bool, _, cx| {
            this.examples.switches[i] = *on;
            cx.notify();
        }));
    if i != 4 {
        return switch
            .label(tr(if i == 0 { "auto_sync" } else { "sync" }))
            .into_any_element();
    }
    let hint = if preview.examples.switches[i] {
        "sync_on"
    } else {
        "sync_off"
    };
    treen::h_flex()
        .w_full()
        .max_w(px(336.))
        .justify_between()
        .child(
            treen::v_flex()
                .gap_1()
                .child(text!(tr("auto_sync")))
                .child(treen::Typography::muted(tr(hint))),
        )
        .child(switch.accessibility_label(tr("auto_sync")))
        .into_any_element()
}
