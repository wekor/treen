use treen::gpui::prelude::FluentBuilder as _;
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
        r#"use treen::{Link, Notification, push_notification};

Link::new("more")
    .label("查看详情")
    .on_click(|_, window, cx| push_notification(window, Notification::success("详情"), cx))"#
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
];

fn render(preview: Preview, _: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    treen::Link::new(preview.id)
        .label(tr("view"))
        .when(i > 0, |l| l.child(treen::Icon::new(IconName::ArrowRight).small()))
        .on_click(|_, w, cx| note(tr("details"), w, cx))
        .into_any_element()
}
