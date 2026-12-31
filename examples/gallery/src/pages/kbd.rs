use treen::gpui::*;

use super::{Variant, inline, variant};

pub(crate) const USAGE: Variant = example!("usage", treen::Kbd::new(Keystroke::parse("enter").unwrap()));

pub(crate) const VARIANTS: &[Variant] = &[
    variant(
        "examples.shortcut",
        |_, cx| {
            treen::Kbd::new(Keystroke::parse_with_os("secondary-k", cx.platform_info().os).unwrap()).into_any_element()
        },
        |_| {
            r#"let key = Keystroke::parse_with_os("secondary-k", cx.platform_info().os).unwrap();
treen::Kbd::new(key)"#
        },
    ),
    variant(
        "examples.navigation",
        |_, cx| {
            inline(cx)
                .children(["left", "right", "enter"].map(|key| treen::Kbd::new(Keystroke::parse(key).unwrap()).id(key)))
                .into_any_element()
        },
        |_| {
            r#"use treen::gpui::{Keystroke, ParentElement, Styled, div};

div().flex().gap_2().children(
    ["left", "right", "enter"].map(|key| treen::Kbd::new(Keystroke::parse(key).unwrap()).id(key)),
)"#
        },
    ),
    variant(
        "examples.with_label",
        |_, cx| {
            let keys = [
                ("copy", "secondary-c"),
                ("paste", "secondary-v"),
                ("undo", "secondary-z"),
            ];
            treen::v_flex()
                .w_full()
                .max_w(px(224.))
                .gap_2()
                .children(keys.into_iter().map(|(label, key)| {
                    let stroke = Keystroke::parse_with_os(key, cx.platform_info().os).unwrap();
                    treen::h_flex()
                        .justify_between()
                        .child(crate::tr(label))
                        .child(treen::Kbd::new(stroke).id(key))
                }))
                .into_any_element()
        },
        |_| {
            r#"use treen::{Kbd, gpui::Keystroke, h_flex, prelude::*, v_flex};

let keys = [("复制", "secondary-c"), ("粘贴", "secondary-v"), ("撤销", "secondary-z")];
v_flex().w_full().max_w(px(224.)).gap_2()
    .children(keys.map(|(label, key)| {
        let stroke = Keystroke::parse_with_os(key, cx.platform_info().os).unwrap();
        h_flex().justify_between().child(label).child(Kbd::new(stroke).id(key))
    }))"#
        },
    ),
];
