use treen::IconName;
use treen::gpui::*;

use super::{Variant, variant};
use crate::tr;

pub(crate) const USAGE: Variant = example!(
    "usage",
    treen::Button::new("refresh")
        .tooltip("Refresh")
        .icon(IconName::RefreshCw)
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant(
        "examples.text_trigger",
        |p, _| {
            p.trigger("hover")
                .outline()
                .tooltip(tr("tooltip_hint"))
                .into_any_element()
        },
        |_| {
            r#"treen::Button::new("hint").outline()
    .label("悬停查看")
    .tooltip("也可以用 Tab 键聚焦")"#
        },
    ),
    variant(
        "examples.icon_trigger",
        |preview, _| {
            treen::Button::new(preview.id)
                .tooltip(tr("refresh"))
                .icon(IconName::RefreshCw)
                .into_any_element()
        },
        |_| {
            r#"treen::Button::new("refresh")
    .icon(IconName::RefreshCw)
    .tooltip("刷新")"#
        },
    ),
    variant(
        "examples.with_action",
        |preview, _| {
            treen::Button::new(preview.id)
                .tooltip(tr("copy_image_name"))
                .label(tr("copy"))
                .icon(IconName::Copy)
                .on_click(|_, w, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string("dawn.png".into()));
                    super::note(tr("filename_copied"), w, cx);
                })
                .into_any_element()
        },
        |_| {
            r#"use treen::{Button, IconName, Notification, gpui::ClipboardItem, push_notification};

Button::new("copy").icon(IconName::Copy).label("复制")
    .tooltip("复制 dawn.png 的文件名")
    .on_click(|_, w, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string("dawn.png".into()));
        push_notification(w, Notification::success("已复制文件名"), cx);
    })"#
        },
    ),
];
