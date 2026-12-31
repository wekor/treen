use treen::gpui::*;

use super::{Variant, variant};
use crate::tr;

pub(crate) const USAGE: Variant = example!("usage", treen::Separator::horizontal().label("OR"));

pub(crate) const VARIANTS: &[Variant] = &[
    example!("examples.default", treen::Separator::horizontal()),
    example!("examples.vertical_separator", {
        use treen::gpui::*;

        div()
            .flex()
            .h_5()
            .gap_3()
            .child("PNG")
            .child(treen::Separator::vertical())
            .child("480 × 270")
    }),
    variant(
        "examples.with_label",
        |preview, _| {
            treen::Separator::horizontal()
                .label_with_id(preview.id, tr("or"))
                .into_any_element()
        },
        |_| r#"treen::Separator::horizontal().label_with_id("options", "或")"#,
    ),
    variant(
        "examples.section_break",
        |_, _| {
            treen::v_flex()
                .gap_2()
                .child(treen::Typography::h4(tr("workspace_guide")))
                .child(treen::Typography::muted(tr("workspace_summary")))
                .child(treen::Separator::horizontal())
                .child(treen::Typography::small(tr("workspace_stats")))
                .into_any_element()
        },
        |_| {
            r#"use treen::{Separator, Typography, prelude::*, v_flex};

v_flex().gap_2()
    .child(Typography::h4("团队工作区"))
    .child(Typography::muted("共享文件与项目进度"))
    .child(Separator::horizontal())
    .child(Typography::small("12 位成员 · 3 个项目"))"#
        },
    ),
];
