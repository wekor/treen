//! Independent actions, shared edges and a menu trigger.

use treen::gpui::*;
use treen::{Button, ButtonGroup, DropdownMenu as _, DropdownMenuItem, IconName, Sizable as _, Size, rust_i18n};

use super::{Preview, Variant, inline, note, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant(
    "usage",
    |_, _| {
        ButtonGroup::new()
            .outline()
            .children(["palette.cut", "copy", "paste"].map(|key| {
                Button::new(key)
                    .label(tr(key))
                    .on_click(move |_, w, cx| note(tr(key), w, cx))
            }))
            .into_any_element()
    },
    |_| {
        if &*rust_i18n::locale() == "en" {
            r#"use treen::{Button, ButtonGroup};

ButtonGroup::new().outline()
    .children(["Cut", "Copy", "Paste"].map(|s| Button::new(s).label(s)))"#
        } else {
            r#"use treen::{Button, ButtonGroup};

ButtonGroup::new().outline()
    .children(["剪切", "复制", "粘贴"].map(|s| Button::new(s).label(s)))"#
        }
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant(
        "examples.demo",
        |_, _| {
            ButtonGroup::new()
                .outline()
                .accessibility_label(tr("button_group.history"))
                .child(
                    Button::new("undo")
                        .icon(IconName::Undo2)
                        .label(tr("undo"))
                        .on_click(|_, w, cx| note(tr("undo"), w, cx)),
                )
                .child(
                    Button::new("redo")
                        .icon(IconName::Redo2)
                        .label(tr("button_group.redo"))
                        .on_click(|_, w, cx| note(tr("button_group.redo"), w, cx)),
                )
                .into_any_element()
        },
        |_| {
            if &*rust_i18n::locale() == "en" {
                r#"use treen::{Button, ButtonGroup, IconName};

ButtonGroup::new().outline()
    .accessibility_label("Edit history")
    .child(Button::new("undo").icon(IconName::Undo2).label("Undo"))
    .child(Button::new("redo").icon(IconName::Redo2).label("Redo"))"#
            } else {
                r#"use treen::{Button, ButtonGroup, IconName};

ButtonGroup::new().outline()
    .accessibility_label("编辑历史")
    .child(Button::new("undo").icon(IconName::Undo2).label("撤销"))
    .child(Button::new("redo").icon(IconName::Redo2).label("重做"))"#
            }
        },
    ),
    variant(
        "examples.sizes",
        |_, cx| {
            let sizes = [Size::Small, Size::Medium, Size::Large];
            inline(cx)
                .flex_wrap()
                .children(sizes.into_iter().enumerate().map(|(id, size)| {
                    ButtonGroup::new()
                        .id(id)
                        .outline()
                        .with_size(size)
                        .child(
                            Button::new("prev")
                                .icon(IconName::ChevronLeft)
                                .tooltip(tr("button_group.previous")),
                        )
                        .child(
                            Button::new("next")
                                .icon(IconName::ChevronRight)
                                .tooltip(tr("button_group.next")),
                        )
                }))
                .into_any_element()
        },
        |_| {
            r#"use treen::{Button, ButtonGroup, IconName, Size, h_flex, prelude::*};

let sizes = [Size::Small, Size::Medium, Size::Large];
h_flex().gap_2().children(sizes.into_iter().enumerate().map(|(id, size)| {
    ButtonGroup::new().id(id).outline().with_size(size)
        .child(Button::new("prev").icon(IconName::ChevronLeft).tooltip("Previous"))
        .child(Button::new("next").icon(IconName::ChevronRight).tooltip("Next"))
}))"#
        },
    ),
    variant("examples.vertical_group", zoom, |_| {
        r#"use treen::{Button, ButtonGroup, IconName, gpui::Axis, prelude::*};

let zoom = self.zoom_percent;
let set = |value| cx.listener(move |this, _, _, cx| {
    this.zoom_percent = value;
    cx.notify();
});
ButtonGroup::new().axis(Axis::Vertical).outline().w(px(64.))
    .accessibility_label("Zoom")
    .child(Button::new("in").icon(IconName::Plus).tooltip("Zoom in")
        .disabled(zoom >= 200).on_click(set(zoom + 25)))
    .child(Button::new("reset").label(format!("{zoom}%")).tooltip("Reset zoom")
        .on_click(set(100)))
    .child(Button::new("out").icon(IconName::Minus).tooltip("Zoom out")
        .disabled(zoom <= 25).on_click(set(zoom - 25)))"#
    }),
    variant("examples.split_button", split, |_| {
        r#"use treen::{Button, ButtonGroup, DropdownMenu as _, DropdownMenuItem, IconName};
use treen::gpui::{App, ClipboardItem, rems};

fn copy(text: &str, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
}
let url = "https://github.com/wekor/treen";
ButtonGroup::new()
    .child(Button::new("copy").icon(IconName::Link).label("Copy link")
        .on_click(move |_, _, cx| copy(url, cx)))
    .child(Button::new("formats").icon(IconName::ChevronDown).tooltip("Copy options")
        .dropdown_menu(move |menu, w, _| {
            menu.min_width(rems(11.).to_pixels(w.rem_size()))
                .item(DropdownMenuItem::new("Copy as Markdown")
                    .on_click(move |_, _, cx| copy(&format!("[Treen]({url})"), cx)))
                .item(DropdownMenuItem::new("Copy as HTML")
                    .on_click(move |_, _, cx| copy(&format!("<a href=\"{url}\">Treen</a>"), cx)))
        }))"#
    }),
];

fn zoom(p: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let zoom = p.examples.zoom_percent;
    let set = |value| {
        cx.listener(move |this, _, _, cx| {
            this.examples.zoom_percent = value;
            cx.notify();
        })
    };
    ButtonGroup::new()
        .axis(Axis::Vertical)
        .outline()
        .w(px(64.))
        .accessibility_label(tr("zoom"))
        .child(
            Button::new("in")
                .icon(IconName::Plus)
                .tooltip(tr("palette.zoom_in"))
                .disabled(zoom >= 200)
                .on_click(set(zoom + 25)),
        )
        .child(
            Button::new("reset")
                .label(format!("{zoom}%"))
                .tooltip(tr("button_group.reset"))
                .on_click(set(100)),
        )
        .child(
            Button::new("out")
                .icon(IconName::Minus)
                .tooltip(tr("palette.zoom_out"))
                .disabled(zoom <= 25)
                .on_click(set(zoom - 25)),
        )
        .into_any_element()
}

fn split(_: Preview, _: &mut Context<Gallery>) -> AnyElement {
    const URL: &str = "https://github.com/wekor/treen";
    let copy = |text: String, w: &mut Window, cx: &mut App| {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        note(tr("button_group.copied"), w, cx);
    };
    ButtonGroup::new()
        .child(
            Button::new("copy")
                .icon(IconName::Link)
                .label(tr("copy_link"))
                .on_click(move |_, w, cx| copy(URL.to_owned(), w, cx)),
        )
        .child(
            Button::new("formats")
                .icon(IconName::ChevronDown)
                .tooltip(tr("button_group.formats"))
                .dropdown_menu(move |menu, w, _| {
                    menu.min_width(rems(11.).to_pixels(w.rem_size()))
                        .item(
                            DropdownMenuItem::new(tr("button_group.markdown"))
                                .on_click(move |_, w, cx| copy(format!("[Treen]({URL})"), w, cx)),
                        )
                        .item(
                            DropdownMenuItem::new(tr("button_group.html"))
                                .on_click(move |_, w, cx| copy(format!("<a href=\"{URL}\">Treen</a>"), w, cx)),
                        )
                }),
        )
        .into_any_element()
}
