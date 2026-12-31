use treen::gpui::prelude::FluentBuilder as _;
use treen::gpui::*;
use treen::theme::ActiveTheme as _;

use super::{Preview, Variant, variant};
use crate::Gallery;

pub(crate) const USAGE: Variant = variant(
    "usage",
    |_, _| {
        treen::Progress::new("progress")
            .accessibility_label(crate::tr("upload"))
            .fraction(0.5)
            .into_any_element()
    },
    |_| {
        r#"treen::Progress::new("progress")
    .accessibility_label("上传")
    .fraction(0.5)"#
    },
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.linear", render, |_| {
        r#"treen::Progress::new("progress")
    .accessibility_label("进度条")
    .fraction(0.65)"#
    }),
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
    variant(
        "examples.file_upload",
        |_, _| {
            {
                use treen::{Icon, IconName, Progress, Sizable, Typography, h_flex, prelude::*, v_flex};

                v_flex()
                    .w_full()
                    .max_w(px(336.))
                    .gap_3()
                    .child(
                        h_flex()
                            .gap_2()
                            .child(Icon::new(IconName::FileText).small())
                            .child(div().flex_1().child("studio-assets.zip"))
                            .child(Typography::muted("65%")),
                    )
                    .child(
                        Progress::new("upload")
                            .accessibility_label("studio-assets.zip")
                            .fraction(0.65),
                    )
            }
            .into_any_element()
        },
        |_| {
            r#"use treen::{Icon, IconName, Progress, Sizable, Typography, h_flex, prelude::*, v_flex};

let file = "studio-assets.zip";
let header = h_flex().gap_2()
    .child(Icon::new(IconName::FileText).small())
    .child(div().flex_1().child(file))
    .child(Typography::muted("65%"));

v_flex().w_full().max_w(px(336.)).gap_3()
    .child(header)
    .child(Progress::new("upload").accessibility_label(file).fraction(0.65))"#
        },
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
