//! GPUI draws full-color images, including multicolor SVGs.

use treen::gpui::{IntoElement, ObjectFit, ParentElement, Styled, StyledImage, div, img, px};

use super::{Variant, variant};

pub(crate) const USAGE: Variant = variant(
    "usage",
    |_, _| img("bloom.svg").size(px(32.)).into_any_element(),
    |_| {
        r#"use treen::gpui::{Styled, img, px};

img("bloom.svg").size(px(32.))"#
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant(
        "examples.demo",
        |_, _| {
            div()
                .flex()
                .items_center()
                .gap_8()
                .child(img("bloom.svg").size(px(64.)))
                .child(img("dawn.png").w(px(160.)).rounded_lg())
                .into_any_element()
        },
        |_| {
            r#"use treen::gpui::{ParentElement, Styled, div, img, px};

div().flex().items_center().gap_8()
    .child(img("bloom.svg").size(px(64.)))
    .child(img("dawn.png").w(px(160.)).rounded_lg())"#
        },
    ),
    example!("examples.multicolor_svg", img("bloom.svg").size(px(64.))),
    example!("examples.png", img("dawn.png").w(px(160.)).rounded_lg()),
    example!(
        "examples.contain",
        img("dawn.png").size(px(96.)).object_fit(ObjectFit::Contain)
    ),
    example!(
        "examples.cover",
        img("dawn.png").size(px(96.)).object_fit(ObjectFit::Cover)
    ),
];
