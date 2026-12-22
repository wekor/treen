use treen::IconName;
use treen::gpui::*;

use super::{Preview, Variant, variant};
use crate::{Gallery, tr};

pub(crate) const USAGE: Variant = variant(
    "usage",
    render,
    |_| r#"treen::open_sheet(window, cx, |sheet, _, _| sheet.title("详情"));"#,
);

pub(crate) const VARIANTS: &[Variant] = &[
    variant("examples.default", render, |_| {
        r#"treen::open_sheet(window, cx, |sheet, _, _| {
    sheet.title("详情").size(px(320.)).child("3 个批次待审核。")
});"#
    }),
    variant("examples.wide", render, |_| {
        r#"treen::open_sheet(window, cx, |sheet, _, _| {
    sheet.title("详情").size(px(520.)).child("3 个批次待审核。")
});"#
    }),
];

fn render(preview: Preview, _: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    preview
        .trigger("open")
        .icon(IconName::PanelRight)
        .on_click(move |_, w, cx| {
            treen::open_sheet(w, cx, move |s, _, _| {
                s.title(tr("details"))
                    .size(px(if i == 0 { 320. } else { 520. }))
                    .child(tr("report_detail"))
            });
        })
        .into_any_element()
}
