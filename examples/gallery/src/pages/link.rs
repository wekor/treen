use treen::gpui::*;
use treen::{IconName, Sizable as _};

use super::{Preview, Variant, note, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = example!(
    "usage",
    treen::Link::new("gpui-docs")
        .label("docs.rs/gpui")
        .href("https://docs.rs/gpui")
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.text", render, |_| {
        r#"treen::Link::new("gpui")
    .label("阅读 GPUI 文档")
    .href("https://docs.rs/gpui")"#
    }),
    variant("examples.with_icon", render, |_| {
        r#"use treen::gpui::ParentElement;
use treen::{Icon, IconName, Link, Notification, Sizable, push_notification};

Link::new("more")
    .label("查看详情")
    .child(Icon::new(IconName::ArrowRight).small())
    .on_click(|_, window, cx| push_notification(window, Notification::success("详情"), cx))"#
    }),
    example!(
        "examples.disabled",
        treen::Link::new("disabled-docs")
            .label("docs.rs/gpui")
            .href("https://docs.rs/gpui")
            .disabled(true)
    ),
    variant("examples.inline_link", render, |_| {
        r#"use treen::{Link, h_flex, prelude::*};

h_flex().gap_1()
    .child("想了解窗口和事件处理？")
    .child(Link::new("gpui").label("阅读 GPUI 文档").href("https://docs.rs/gpui"))"#
    }),
];

fn render(preview: Preview, _: &mut Context<Gallery>) -> AnyElement {
    let link = treen::Link::new(preview.id);
    if preview.index == 1 {
        return link
            .label(tr("view"))
            .child(treen::Icon::new(IconName::ArrowRight).small())
            .on_click(|_, w, cx| note(tr("details"), w, cx))
            .into_any_element();
    }
    let docs = link.label(tr("gpui_docs")).href("https://docs.rs/gpui");
    if preview.index == 0 {
        docs.into_any_element()
    } else {
        treen::h_flex()
            .gap_1()
            .child(tr("gpui_intro"))
            .child(docs)
            .into_any_element()
    }
}
