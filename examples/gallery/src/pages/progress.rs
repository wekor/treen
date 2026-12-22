use treen::gpui::prelude::FluentBuilder as _;
use treen::gpui::*;
use treen::theme::ActiveTheme as _;

use super::{Preview, Variant, variant};
use crate::Gallery;

pub(crate) const USAGE: Variant = example!(
    "usage",
    treen::Progress::new("progress")
        .accessibility_label("Upload")
        .fraction(0.5)
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant(
        "examples.linear",
        render,
        |_| r#"treen::Progress::new("progress").fraction(0.65)"#,
    ),
    variant("examples.success", render, |_| {
        r#"use treen::theme::ActiveTheme as _;

treen::Progress::new("done").fraction(1.).color(cx.theme().success)"#
    }),
    variant(
        "examples.circular",
        render,
        |_| r#"treen::ProgressCircle::new("progress").fraction(0.65)"#,
    ),
    variant(
        "examples.loading",
        render,
        |_| r#"treen::Progress::new("progress").loading(true)"#,
    ),
];

fn render(preview: Preview, cx: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    let t = cx.theme();
    if i == 2 {
        treen::ProgressCircle::new(preview.id)
            .accessibility_label(crate::tr("names.progress"))
            .fraction(0.65)
            .into_any_element()
    } else {
        div()
            .w_full()
            .max_w(px(300.))
            .child(
                treen::Progress::new(preview.id)
                    .accessibility_label(crate::tr("names.progress"))
                    .fraction(if i == 1 { 1. } else { 0.65 })
                    .when(i == 1, |p| p.color(t.success))
                    .loading(i == 3),
            )
            .into_any_element()
    }
}
