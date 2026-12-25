use treen::gpui::*;

use super::{Variant, variant};
use crate::tr;

pub(crate) const USAGE: Variant = example!("usage", treen::Separator::horizontal().label("OR"));

pub(crate) const VARIANTS: &[Variant] = &[
    variant(
        "examples.default",
        |_, _| treen::Separator::horizontal().into_any_element(),
        |_| r#"treen::Separator::horizontal()"#,
    ),
    example!("examples.vertical_separator", {
        use treen::gpui::*;

        div()
            .flex()
            .h_5()
            .gap_3()
            .child("A")
            .child(treen::Separator::vertical())
            .child("B")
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
];
