use treen::gpui::*;
use treen::theme::{ActiveTheme as _, ColorName};
use treen::{IconName, Sizable as _};

use super::{Variant, variant};
use crate::tr;

pub(crate) const USAGE: Variant = example!("usage", treen::Badge::secondary().label("Beta"));

pub(crate) const VARIANTS: &[Variant] = &[
    variant(
        "examples.variants",
        |_, cx| {
            super::inline(cx)
                .flex_wrap()
                .child(treen::Badge::primary().label(tr("examples.primary")))
                .child(treen::Badge::secondary().label(tr("examples.secondary")))
                .child(treen::Badge::primary().outline().label(tr("examples.outline")))
                .child(treen::Badge::ghost().label(tr("examples.ghost")))
                .into_any_element()
        },
        |_| {
            r#"use treen::{Badge, h_flex, prelude::*};

h_flex().flex_wrap().gap_2()
    .child(Badge::primary().label("主要样式"))
    .child(Badge::secondary().label("次要样式"))
    .child(Badge::primary().outline().label("描边"))
    .child(Badge::ghost().label("幽灵样式"))"#
        },
    ),
    variant(
        "examples.with_icon",
        |_, _| sample(treen::Badge::secondary().prefix(treen::Icon::new(IconName::Check).xsmall())),
        |_| {
            r#"use treen::{Badge, Icon, IconName, Sizable};

Badge::secondary().prefix(Icon::new(IconName::Check).xsmall()).label("已完成")"#
        },
    ),
    variant(
        "examples.with_status",
        |_, cx| {
            super::inline(cx)
                .flex_wrap()
                .child(treen::Badge::secondary().label(tr("draft")))
                .child(treen::Badge::warning().label(tr("awaiting_review")))
                .child(treen::Badge::info().label(tr("publishing")))
                .child(treen::Badge::success().label(tr("published")))
                .child(treen::Badge::destructive().label(tr("failed")))
                .into_any_element()
        },
        |_| {
            r#"use treen::{Badge, h_flex, prelude::*};

h_flex().flex_wrap().gap_2()
    .child(Badge::secondary().label("草稿"))
    .child(Badge::warning().label("待审核"))
    .child(Badge::info().label("发布中"))
    .child(Badge::success().label("已发布"))
    .child(Badge::destructive().label("发布失败"))"#
        },
    ),
    variant(
        "examples.color",
        |_, _| sample(treen::Badge::color(ColorName::Violet)),
        |_| r#"treen::Badge::color(treen::theme::ColorName::Violet).label("已完成")"#,
    ),
    variant(
        "examples.custom",
        |_, cx| {
            let t = cx.theme();
            let brand = t.color("brand").unwrap_or(t.primary);
            sample(treen::Badge::custom(brand.opacity(0.1), brand, brand.opacity(0.4)))
        },
        |_| {
            r#"use treen::theme::ActiveTheme as _;

let t = cx.theme();
let brand = t.color("brand").unwrap_or(t.primary);
treen::Badge::custom(brand.opacity(0.1), brand, brand.opacity(0.4)).label("已完成")"#
        },
    ),
];

#[track_caller]
fn sample(badge: treen::Badge) -> AnyElement {
    badge.label(tr("done")).into_any_element()
}
