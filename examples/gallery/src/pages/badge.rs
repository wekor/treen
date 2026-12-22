use treen::gpui::*;
use treen::theme::{ActiveTheme as _, ColorName};
use treen::{IconName, Sizable as _};

use super::{Variant, variant};
use crate::tr;

pub(crate) const USAGE: Variant = example!("usage", treen::Badge::secondary().label("Beta"));

pub(crate) const VARIANTS: &[Variant] = &[
    variant(
        "examples.secondary",
        |_, _| sample(treen::Badge::secondary()),
        |_| r#"treen::Badge::secondary().label("已完成")"#,
    ),
    variant(
        "examples.primary",
        |_, _| sample(treen::Badge::primary()),
        |_| r#"treen::Badge::primary().label("已完成")"#,
    ),
    variant(
        "examples.outline",
        |_, _| sample(treen::Badge::primary().outline()),
        |_| r#"treen::Badge::primary().outline().label("已完成")"#,
    ),
    variant(
        "examples.success",
        |_, _| sample(treen::Badge::success()),
        |_| r#"treen::Badge::success().label("已完成")"#,
    ),
    variant(
        "examples.destructive",
        |_, _| treen::Badge::destructive().label(tr("error")).into_any_element(),
        |_| r#"treen::Badge::destructive().label("上传失败")"#,
    ),
    variant(
        "examples.warning",
        |_, _| treen::Badge::warning().label(tr("warning")).into_any_element(),
        |_| r#"treen::Badge::warning().label("存储空间不足")"#,
    ),
    variant(
        "examples.info",
        |_, _| treen::Badge::info().label(tr("info")).into_any_element(),
        |_| r#"treen::Badge::info().label("有新版本可用")"#,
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
        "examples.ghost",
        |_, _| sample(treen::Badge::ghost()),
        |_| r#"treen::Badge::ghost().label("已完成")"#,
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

fn sample(badge: treen::Badge) -> AnyElement {
    badge.label(tr("done")).into_any_element()
}
