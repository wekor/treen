//! A picture, an initial and a custom fallback at the same size.

use super::Variant;

pub(crate) const USAGE: Variant = example!("usage", treen::Avatar::new().src("dawn.png").fallback("AL"));

pub(crate) const VARIANTS: &[Variant] = &[
    example!("examples.image", {
        use treen::Avatar;
        use treen::gpui::{ParentElement, Styled, div};

        div()
            .flex()
            .items_center()
            .gap_3()
            .child(Avatar::new().src("dawn.png").name("Ada"))
            .child(Avatar::new().name("Mira"))
            .child(Avatar::new().name("Alex Lee").fallback("AL"))
    }),
    example!("examples.initial", treen::Avatar::new().name("Mira")),
    example!(
        "examples.fallback",
        treen::Avatar::new().name("Alex Lee").fallback("AL")
    ),
    example!("examples.sizes", {
        use treen::{Avatar, Sizable, gpui::*};

        div()
            .flex()
            .items_center()
            .gap_3()
            .child(Avatar::new().small().name("Ada"))
            .child(Avatar::new().name("Mira"))
            .child(Avatar::new().large().name("Alex"))
    }),
    example!("examples.custom_size", {
        use treen::gpui::{Styled, px};

        treen::Avatar::new().src("dawn.png").size(px(56.))
    }),
];
