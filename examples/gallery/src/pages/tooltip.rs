mod content;
pub mod example;
mod forms;

use std::time::Duration;

use treen::gpui::*;
use treen::{Button, ButtonGroup, IconName, rust_i18n};

use super::{Variant, standalone, variant};
use crate::tr;

fn localized(en: &'static str, zh: &'static str) -> &'static str {
    if &*rust_i18n::locale() == "en" { en } else { zh }
}

pub(crate) const USAGE: Variant = variant(
    "usage",
    |p, _| {
        Button::new(p.id)
            .icon(IconName::RefreshCw)
            .tooltip(tr("refresh"))
            .into_any_element()
    },
    |_| {
        localized(
            r#"use treen::{Button, IconName};

Button::new("refresh").icon(IconName::RefreshCw).tooltip("Refresh")"#,
            r#"use treen::{Button, IconName};

Button::new("refresh").icon(IconName::RefreshCw).tooltip("刷新")"#,
        )
    },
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
            localized(
                r#"treen::Button::new("hint").outline()
    .label("Hover me")
    .tooltip("You can also focus with Tab")"#,
                r#"treen::Button::new("hint").outline()
    .label("悬停查看")
    .tooltip("也可以用 Tab 键聚焦")"#,
            )
        },
    ),
    standalone(
        "examples.tooltip_delay",
        |_, _| example::row().into_any_element(),
        |_| include_str!("tooltip/example.rs"),
    ),
    content::BUTTONS,
    forms::CHECKBOX,
    forms::RADIO,
    forms::SWITCH,
    forms::SHORTCUT,
    content::WRAPPED,
    content::STORAGE,
    content::POSITIONS,
    variant(
        "examples.hover_group",
        |_, _| {
            let actions = [
                ("left", IconName::TextAlignStart, "alignment.left"),
                ("center", IconName::TextAlignCenter, "alignment.center"),
                ("right", IconName::TextAlignEnd, "alignment.right"),
            ];
            ButtonGroup::new()
                .outline()
                .accessibility_label(tr("alignment.label"))
                .children(actions.into_iter().map(|(id, icon, key)| {
                    Button::new(id)
                        .icon(icon)
                        .tooltip(tr(key))
                        .tooltip_show_delay(Duration::ZERO)
                }))
                .into_any_element()
        },
        |_| {
            localized(
                r#"use std::time::Duration;
use treen::{Button, ButtonGroup, IconName, gpui::StatefulInteractiveElement};

let actions = [
    ("left", IconName::TextAlignStart, "Align left"),
    ("center", IconName::TextAlignCenter, "Align center"),
    ("right", IconName::TextAlignEnd, "Align right"),
];
ButtonGroup::new().outline().accessibility_label("Text alignment")
    .children(actions.into_iter().map(|(id, icon, hint)| {
        Button::new(id).icon(icon).tooltip(hint)
            .tooltip_show_delay(Duration::ZERO)
    }))"#,
                r#"use std::time::Duration;
use treen::{Button, ButtonGroup, IconName, gpui::StatefulInteractiveElement};

let actions = [
    ("left", IconName::TextAlignStart, "左对齐"),
    ("center", IconName::TextAlignCenter, "居中对齐"),
    ("right", IconName::TextAlignEnd, "右对齐"),
];
ButtonGroup::new().outline().accessibility_label("文本对齐")
    .children(actions.into_iter().map(|(id, icon, hint)| {
        Button::new(id).icon(icon).tooltip(hint)
            .tooltip_show_delay(Duration::ZERO)
    }))"#,
            )
        },
    ),
    content::LINK,
    variant(
        "examples.with_action",
        |preview, _| {
            Button::new(preview.id)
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
            localized(
                r#"use treen::gpui::ClipboardItem;
use treen::{Button, IconName, Notification, push_notification};

Button::new("copy").icon(IconName::Copy).label("Copy")
    .tooltip("Copy the filename dawn.png")
    .on_click(|_, w, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string("dawn.png".into()));
        push_notification(w, Notification::success("Filename copied"), cx);
    })"#,
                r#"use treen::gpui::ClipboardItem;
use treen::{Button, IconName, Notification, push_notification};

Button::new("copy").icon(IconName::Copy).label("复制")
    .tooltip("复制 dawn.png 的文件名")
    .on_click(|_, w, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string("dawn.png".into()));
        push_notification(w, Notification::success("已复制文件名"), cx);
    })"#,
            )
        },
    ),
];
