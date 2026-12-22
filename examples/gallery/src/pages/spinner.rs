use treen::gpui::*;
use treen::theme::ActiveTheme as _;

use super::{Variant, variant};

pub(crate) const USAGE: Variant = example!("usage", treen::Spinner::new().id("download"));

pub(crate) const VARIANTS: &[Variant] = &[
    example!("examples.default", treen::Spinner::new()),
    example!("examples.small", {
        use treen::Sizable;

        treen::Spinner::new().small()
    }),
    example!("examples.large", {
        use treen::Sizable;

        treen::Spinner::new().large()
    }),
    variant(
        "examples.color",
        |_, cx| treen::Spinner::new().color(cx.theme().success).into_any_element(),
        |_| {
            r#"use treen::theme::ActiveTheme as _;

treen::Spinner::new().color(cx.theme().success)"#
        },
    ),
];
