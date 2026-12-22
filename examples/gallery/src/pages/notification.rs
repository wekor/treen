use treen::IconName;
use treen::gpui::*;

use super::{Preview, Variant, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant("usage", render, |_| {
    r#"use treen::{Notification, push_notification};

push_notification(window, Notification::info("有新版本可用"), cx);"#
});

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.info", render, |_| {
        r#"treen::push_notification(
    window,
    treen::Notification::info("有新版本可用"),
    cx,
);"#
    }),
    variant("examples.success", render, |_| {
        r#"treen::push_notification(
    window,
    treen::Notification::success("更改已保存"),
    cx,
);"#
    }),
    variant("examples.warning", render, |_| {
        r#"treen::push_notification(
    window,
    treen::Notification::warning("存储空间不足"),
    cx,
);"#
    }),
    variant("examples.error", render, |_| {
        r#"treen::push_notification(
    window,
    treen::Notification::error("上传失败"),
    cx,
);"#
    }),
];

fn render(preview: Preview, _: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    treen::Button::new(preview.id)
        .label(tr(VARIANTS[i].title))
        .icon(IconName::Bell)
        .on_click(move |_, w, cx| {
            treen::push_notification(
                w,
                match i {
                    0 => treen::Notification::info(tr("info")),
                    1 => treen::Notification::success(tr("saved")),
                    2 => treen::Notification::warning(tr("warning")),
                    _ => treen::Notification::error(tr("error")),
                },
                cx,
            )
        })
        .into_any_element()
}
