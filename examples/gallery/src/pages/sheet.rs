use treen::gpui::prelude::FluentBuilder as _;
use treen::gpui::*;
use treen::{IconName, SheetSide};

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
    sheet.title("详情").child("3 个批次待审核。")
});"#
    }),
    variant("examples.wide", render, |_| {
        r#"treen::open_sheet(window, cx, |sheet, _, _| {
    sheet.title("详情").w(px(520.)).child("3 个批次待审核。")
});"#
    }),
    variant("examples.from_left", render, |_| {
        r#"treen::open_sheet(window, cx, |sheet, _, _| {
    sheet.side(treen::SheetSide::Left).title("详情").child("3 个批次待审核。")
});"#
    }),
    variant("examples.from_top", render, |_| {
        r#"treen::open_sheet(window, cx, |sheet, _, _| {
    sheet.side(treen::SheetSide::Top).title("详情").child("3 个批次待审核。")
});"#
    }),
    variant("examples.from_bottom", render, |_| {
        r#"treen::open_sheet(window, cx, |sheet, _, _| {
    sheet.side(treen::SheetSide::Bottom).title("详情").child("3 个批次待审核。")
});"#
    }),
    variant("examples.custom_padding", render, |_| {
        r#"treen::open_sheet(window, cx, |sheet, _, _| {
    sheet.title("详情").p(px(32.)).child("3 个批次待审核。")
});"#
    }),
];

fn render(preview: Preview, _: &mut Context<Gallery>) -> AnyElement {
    let i = preview.index;
    let (side, icon) = match i {
        2 => (SheetSide::Left, IconName::PanelLeft),
        3 => (SheetSide::Top, IconName::PanelTop),
        4 => (SheetSide::Bottom, IconName::PanelBottom),
        _ => (SheetSide::Right, IconName::PanelRight),
    };
    preview
        .trigger("open")
        .icon(icon)
        .on_click(move |_, w, cx| {
            treen::open_sheet(w, cx, move |s, _, _| {
                s.side(side)
                    .title(tr("details"))
                    .when(i == 1, |sheet| sheet.w(px(520.)))
                    .when(i == 5, |sheet| sheet.p(px(32.)))
                    .child(tr("report_detail"))
            });
        })
        .into_any_element()
}
