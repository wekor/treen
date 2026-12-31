use treen::gpui::*;
use treen::theme::ActiveTheme as _;

use super::{Variant, variant};

pub(crate) const USAGE: Variant = example!("usage", treen::Spinner::new().id("download"));

pub(crate) const VARIANTS: &[Variant] = &[
    example!("examples.default", treen::Spinner::new()),
    variant(
        "examples.sizes",
        |_, _| {
            {
                use treen::{Sizable, Spinner, h_flex, prelude::*};

                h_flex()
                    .gap_4()
                    .child(Spinner::new().id("small").small())
                    .child(Spinner::new().id("default"))
                    .child(Spinner::new().id("large").large())
            }
            .into_any_element()
        },
        |_| {
            r#"use treen::{Spinner, h_flex, prelude::*};

h_flex().gap_4()
    .child(Spinner::new().id("small").small())
    .child(Spinner::new().id("default"))
    .child(Spinner::new().id("large").large())"#
        },
    ),
    variant(
        "examples.color",
        |_, cx| treen::Spinner::new().color(cx.theme().success).into_any_element(),
        |_| {
            r#"use treen::theme::ActiveTheme as _;

treen::Spinner::new().color(cx.theme().success)"#
        },
    ),
    variant(
        "examples.with_label",
        |_, _| {
            treen::h_flex()
                .gap_2()
                .child(treen::Spinner::new().id("sync"))
                .child(crate::tr("syncing"))
                .into_any_element()
        },
        |_| {
            r#"use treen::{Spinner, h_flex, prelude::*};

h_flex().gap_2()
    .child(Spinner::new().id("sync"))
    .child("正在同步文件…")"#
        },
    ),
];
