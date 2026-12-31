use treen::gpui::prelude::FluentBuilder as _;
use treen::gpui::*;
use treen::theme::ActiveTheme as _;

use super::{Preview, Variant, note, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant("usage", render, |_| {
    r#"treen::Popover::new("more")
    .trigger(treen::Button::new("open").outline().label("打开气泡弹层"))
    .content(|_, _, _| div().child("3 个批次待审核。"))"#
});

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.default", render, USAGE.code),
    variant("examples.with_action", render, |_| {
        r#"treen::Popover::new("more")
    .trigger(Button::new("details").label("详情"))
    .content(|_, _, _| {
        div().flex().flex_col().gap_2()
            .child("3 个批次待审核。")
            .child(Button::new("review").label("审核"))
    })"#
    }),
    variant(
        "examples.file_details",
        |p, _| {
            treen::Popover::new("file")
                .trigger(p.trigger("file_info").outline().icon(treen::IconName::FileText))
                .content(|_, _, _| {
                    treen::v_flex()
                        .gap_1()
                        .child(text!("dawn.png"))
                        .child(treen::Typography::muted("PNG · 480 × 270 · 57 KB"))
                })
                .into_any_element()
        },
        |_| {
            r#"use treen::{Button, IconName, Popover, Typography, prelude::*, v_flex};

Popover::new("file")
    .trigger(Button::new("details").outline().icon(IconName::FileText).label("文件信息"))
    .content(|_, _, _| {
        v_flex().gap_1()
            .child(text!("dawn.png"))
            .child(Typography::muted("PNG · 480 × 270 · 57 KB"))
    })"#
        },
    ),
];

fn render(preview: Preview, _: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    treen::Popover::new(preview.id)
        .trigger(
            preview
                .trigger(if i == 0 { "open_popover" } else { "details" })
                .when(i == 0, |b| b.outline()),
        )
        .content(move |_, _, cx| {
            div()
                .flex()
                .flex_col()
                .gap(cx.theme().space().s8)
                .child(tr("report_detail"))
                .when(i == 1, |d| {
                    d.child(
                        treen::Button::new("review")
                            .label(tr("review"))
                            .on_click(|_, w, cx| note(tr("review"), w, cx)),
                    )
                })
        })
        .into_any_element()
}
