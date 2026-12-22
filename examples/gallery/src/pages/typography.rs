use treen::gpui::*;

use super::{Variant, variant};
use crate::tr;

pub(crate) const USAGE: Variant = example!("usage", treen::Typography::body(text!("Treen")));

pub(crate) const VARIANTS: &[Variant] = &[
    variant(
        "examples.heading_1",
        |_, _| treen::Typography::h1(text!("Aa")).into_any_element(),
        |_| r#"treen::Typography::h1(text!("Aa"))"#,
    ),
    variant(
        "examples.heading_2",
        |_, _| treen::Typography::h2(text!(tr("title_sample"))).into_any_element(),
        |_| r#"treen::Typography::h2(text!("工作区"))"#,
    ),
    variant(
        "examples.heading_3",
        |_, _| treen::Typography::h3(text!(tr("title_sample"))).into_any_element(),
        |_| r#"treen::Typography::h3(text!("工作区"))"#,
    ),
    variant(
        "examples.body",
        |_, _| treen::Typography::body(text!(tr("report_detail"))).into_any_element(),
        |_| r#"treen::Typography::body(text!("3 个批次待审核。"))"#,
    ),
    variant(
        "examples.small",
        |_, _| treen::Typography::small(text!(tr("report_detail"))).into_any_element(),
        |_| r#"treen::Typography::small(text!("3 个批次待审核。"))"#,
    ),
    variant(
        "examples.muted",
        |_, _| treen::Typography::muted(text!(tr("report_detail"))).into_any_element(),
        |_| r#"treen::Typography::muted(text!("3 个批次待审核。"))"#,
    ),
];
