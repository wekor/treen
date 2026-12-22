use treen::gpui::*;

use super::{Variant, inline, variant};

pub(crate) const USAGE: Variant = example!("usage", treen::Kbd::new(Keystroke::parse("enter").unwrap()));

pub(crate) const VARIANTS: &[Variant] = &[
    variant(
        "examples.shortcut",
        |_, cx| {
            let key = Keystroke::parse_with_os("secondary-k", cx.platform_info().os).unwrap();
            treen::Kbd::new(key).into_any_element()
        },
        |_| {
            r#"use treen::gpui::Keystroke;

let key = Keystroke::parse_with_os("secondary-k", cx.platform_info().os).unwrap();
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
];
