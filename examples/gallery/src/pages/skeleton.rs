use treen::prelude::*;

use super::{Variant, variant};

pub(crate) const USAGE: Variant = example!("usage", treen::skeleton_bar(px(120.), px(12.)));

pub(crate) const VARIANTS: &[Variant] = &[
    variant(
        "examples.with_avatar",
        |_, _| {
            {
                use treen::{h_flex, prelude::*, skeleton_bar, v_flex};

                h_flex()
                    .gap_3()
                    .child(skeleton_bar(px(40.), px(40.)).rounded_full())
                    .child(
                        v_flex()
                            .gap_2()
                            .child(skeleton_bar(px(100.), px(14.)))
                            .child(skeleton_bar(px(156.), px(12.))),
                    )
            }
            .into_any_element()
        },
        |_| {
            r#"use treen::{h_flex, prelude::*, skeleton_bar, v_flex};

h_flex().gap_3()
    .child(skeleton_bar(px(40.), px(40.)).rounded_full())
    .child(v_flex().gap_2()
        .child(skeleton_bar(px(100.), px(14.)))
        .child(skeleton_bar(px(156.), px(12.))))"#
        },
    ),
    variant(
        "examples.text",
        |_, _| {
            {
                use treen::{prelude::*, skeleton_bar, v_flex};

                v_flex()
                    .w_full()
                    .max_w(px(320.))
                    .gap_2()
                    .child(skeleton_bar(relative(1.), px(12.)))
                    .child(skeleton_bar(relative(1.), px(12.)))
                    .child(skeleton_bar(relative(0.65), px(12.)))
            }
            .into_any_element()
        },
        |_| {
            r#"use treen::{prelude::*, skeleton_bar, v_flex};

v_flex().w_full().max_w(px(320.)).gap_2()
    .child(skeleton_bar(relative(1.), px(12.)))
    .child(skeleton_bar(relative(1.), px(12.)))
    .child(skeleton_bar(relative(0.65), px(12.)))"#
        },
    ),
];
