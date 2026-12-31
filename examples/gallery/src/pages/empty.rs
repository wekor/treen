use treen::gpui::*;
use treen::{ButtonVariants as _, IconName};

use super::{Preview, Variant, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = example!("usage", treen::Empty::new("No results"));

pub(crate) const VARIANTS: &[Variant] = &[
    variant(
        "examples.default",
        |_, _| {
            treen::Empty::new(tr("empty"))
                .icon(IconName::Folder)
                .description(tr("empty_detail"))
                .into_any_element()
        },
        |_| {
            r#"treen::Empty::new("暂无文件")
    .icon(IconName::Folder)
    .description("添加文件后将在此显示。")"#
        },
    ),
    variant(
        "examples.text_only",
        |_, _| {
            treen::Empty::new(tr("empty"))
                .description(tr("empty_detail"))
                .into_any_element()
        },
        |_| r#"treen::Empty::new("暂无文件").description("添加文件后将在此显示。")"#,
    ),
    variant("examples.with_action", render, |_| {
        r#"use treen::{Button, Empty, IconName, h_flex, prelude::*};

let action = Button::new("sample").track_focus(&self.sample_action).on_click(cx.listener(|this, _, _, cx| {
    this.sample_file = !this.sample_file;
    cx.notify();
}));
if self.sample_file {
    h_flex().gap_3()
        .child("dawn.png")
        .child(action.outline().label("移除示例"))
        .into_any_element()
} else {
    Empty::new("暂无文件").icon(IconName::Folder)
        .description("添加文件后将在此显示。")
        .child(action.primary().icon(IconName::Plus).label("添加示例文件"))
        .into_any_element()
}"#
    }),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let empty = treen::Empty::new(tr("empty")).description(tr("empty_detail"));
    // The action moves between two parent elements. Keep keyboard focus across that move.
    let focus = preview.examples.sample_action.get_or_init(|| cx.focus_handle());
    let action = treen::Button::new("sample")
        .track_focus(focus)
        .on_click(cx.listener(|this, _, _, cx| {
            this.examples.sample_file = !this.examples.sample_file;
            cx.notify();
        }));
    if preview.examples.sample_file {
        treen::h_flex()
            .gap_3()
            .child("dawn.png")
            .child(action.outline().label(tr("remove_sample")))
            .into_any_element()
    } else {
        empty
            .icon(IconName::Folder)
            .child(action.primary().icon(IconName::Plus).label(tr("add_sample")))
            .into_any_element()
    }
}
