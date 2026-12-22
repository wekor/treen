use treen::gpui::prelude::FluentBuilder as _;
use treen::gpui::*;
use treen::{ButtonVariants as _, IconName};

use super::{Preview, Variant, note, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = example!("usage", treen::Empty::new("No results"));

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.default", render, |_| {
        r#"use treen::gpui::ParentElement;
use treen::{Button, ButtonVariants, Empty, IconName, Notification, push_notification};

Empty::new("暂无文件")
    .description("添加文件后将在此显示。")
    .icon(IconName::Folder)
    .child(
        Button::new("add").primary().icon(IconName::Plus).label("添加")
            .on_click(|_, window, cx| {
                push_notification(window, Notification::success("已点击按钮"), cx);
            }),
    )"#
    }),
    variant(
        "examples.text_only",
        render,
        |_| r#"treen::Empty::new("暂无文件").description("添加文件后将在此显示。")"#,
    ),
];

fn render(preview: Preview, _: &mut Context<Gallery>) -> AnyElement {
    let compact = preview.compact;
    let i = preview.index;
    treen::Empty::new(tr("empty"))
        .id((preview.id, i))
        .description(tr("empty_detail"))
        .when(i == 0 && !compact, |e| {
            e.icon(IconName::Folder).child(
                preview
                    .trigger("add")
                    .primary()
                    .icon(IconName::Plus)
                    .on_click(|_, w, cx| note(tr("clicked"), w, cx)),
            )
        })
        .into_any_element()
}
