use treen::prelude::*;

use super::{Preview, Variant, inline, variant};
use crate::Gallery;

pub(crate) const USAGE: Variant = example!("usage", treen::skeleton_bar(px(120.), px(12.)));

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.text", render, |_| {
        r#"use treen::gpui::{ParentElement, Styled, div, px};

div().flex().items_center().gap_2()
    .child(div().flex().flex_col().gap_2()
        .child(treen::skeleton_bar(px(124.), px(16.)))
        .child(treen::skeleton_bar(px(78.), px(12.))))"#
    }),
    variant("examples.with_avatar", render, |_| {
        r#"use treen::gpui::{ParentElement, Styled, div, px};

div().flex().items_center().gap_2()
    .child(treen::skeleton_bar(px(34.), px(34.)).rounded_full())
    .child(div().flex().flex_col().gap_2()
        .child(treen::skeleton_bar(px(124.), px(16.)))
        .child(treen::skeleton_bar(px(78.), px(12.))))"#
    }),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    inline(cx)
        .when(i == 1, |d| {
            d.child(treen::skeleton_bar(px(34.), px(34.)).rounded_full())
        })
        .child(
            div()
                .flex()
                .flex_col()
                .gap(cx.theme().space().s8)
                .child(treen::skeleton_bar(px(124.), px(16.)))
                .child(treen::skeleton_bar(px(78.), px(12.))),
        )
        .into_any_element()
}
