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
    example!("examples.pressable_avatar", |cx| {
        use treen::{Avatar, Notification, Pressable, prelude::*, push_notification};

        let name = "Ada Lovelace";
        Pressable::new("profile")
            .accessibility_label(name)
            .rounded_full()
            .cursor_pointer()
            .focus_visible(|s| s.shadow(treen::halo(cx)))
            .child(Avatar::new().src("dawn.png").name(name))
            .on_click(move |_, window, cx| push_notification(window, Notification::info(name), cx))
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
