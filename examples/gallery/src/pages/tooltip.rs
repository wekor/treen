use treen::IconName;
use treen::gpui::*;

use super::{Variant, variant};
use crate::tr;

pub(crate) const USAGE: Variant = example!(
    "usage",
    treen::Button::new("refresh")
        .tooltip("Refresh")
        .icon(IconName::RefreshCw)
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant(
        "examples.text_trigger",
        |preview, _| {
            treen::Button::new(preview.id)
                .tooltip(tr("refresh"))
                .label(tr("refresh"))
                .into_any_element()
        },
        |_| r#"treen::Button::new("refresh").label("刷新").tooltip("刷新")"#,
    ),
    variant(
        "examples.icon_trigger",
        |preview, _| {
            treen::Button::new(preview.id)
                .tooltip(tr("refresh"))
                .icon(IconName::RefreshCw)
                .into_any_element()
        },
        |_| {
            r#"treen::Button::new("refresh")
    .icon(IconName::RefreshCw)
    .tooltip("刷新")"#
        },
    ),
];
